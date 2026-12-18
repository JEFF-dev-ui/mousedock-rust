use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

use mousedock_core::{BatteryReading, DeviceKind};
use mousedock_protocol::additional::{self, AddFamily, AdditionalProfile};
use mousedock_protocol::headset_expansion::{
    self, ArctisProfile, ExtraHeadsetFamily, HeadsetDecodeResult,
};
use mousedock_protocol::inphic;
use mousedock_protocol::keyboard_expansion::{self, KeyboardFamily};
use mousedock_protocol::mchose_kb;
use mousedock_protocol::mouse_expansion::{self, MouseDecodeResult, MouseFamily};
use mousedock_protocol::routes::HandledBy;

use crate::hid_enum::HidCollection;
use crate::hid_io::HidHandle;
use crate::readers::{drain_input, wait_report, VendorQueryOutput};

pub(crate) fn path_has_mi(path: &str, mi: i32) -> bool {
    if mi < 0 {
        return true;
    }
    let needle = format!("mi_{mi:02x}");
    path.to_ascii_lowercase().contains(&needle)
}

pub(crate) fn feature_exchange(
    handle: &HidHandle,
    req: &[u8],
    attempts: usize,
    delay_ms: u64,
    mut pred: impl FnMut(&[u8]) -> bool,
) -> Option<Vec<u8>> {
    if !handle.set_feature(req) {
        return None;
    }
    let mut resp = vec![0u8; req.len()];
    for _ in 0..attempts.max(1) {
        if delay_ms > 0 {
            std::thread::sleep(Duration::from_millis(delay_ms));
        }
        resp.fill(0);
        resp[0] = req[0];
        if !handle.get_feature(&mut resp) {
            continue;
        }
        if resp.as_slice() == req {
            continue;
        }
        if pred(&resp) {
            return Some(resp);
        }
    }
    None
}

pub(crate) fn output_exchange(
    handle: &HidHandle,
    req: &[u8],
    in_len: usize,
    timeout_ms: u64,
    pred: impl FnMut(&[u8]) -> bool,
) -> Option<Vec<u8>> {
    drain_input(handle, in_len);
    if !handle.write_timeout(req, 300) {
        return None;
    }
    wait_report(handle, in_len, timeout_ms, pred)
}

// ── 英菲克 Inphic 全系 ────────────────────────────────────────────────────────

pub(crate) fn query_inphic(
    vid: u16,
    pid: u16,
    collections: &[HidCollection],
) -> Option<VendorQueryOutput> {
    // 1) Split Receiver (0x1D57:FA60 / FA65)
    if inphic::is_split_receiver(vid, pid) {
        if let Some(feat_col) = collections.iter().find(|c| {
            inphic::is_split_feature(c.caps.usage_page, c.caps.usage, c.caps.feature_len)
        }) {
            if let Some(fh) = HidHandle::open_rw_sync(&feat_col.path) {
                let wake = inphic::build_wake_request(feat_col.caps.feature_len as usize);
                let _ = fh.set_feature(&wake);
            }
        }
        for col in collections {
            if !inphic::is_split_input(col.caps.usage_page, col.caps.usage, col.caps.input_len) {
                continue;
            }
            let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                continue;
            };
            let mut found = None;
            let _ = wait_report(&handle, col.caps.input_len as usize, 1400, |b| {
                if let Some((r, m)) = inphic::parse_status(b) {
                    found = Some((r, m));
                    true
                } else {
                    false
                }
            });
            if let Some((reading, model_id)) = found {
                let mut out = VendorQueryOutput::from_reading(
                    reading,
                    HandledBy::Inphic,
                    "Inphic Split Receiver 主动状态",
                    format!("model_id={model_id}"),
                );
                out.kind_override = Some(DeviceKind::Mouse);
                out.transport_override = Some("2.4G");
                return Some(out);
            }
        }
        return None;
    }

    // 2) Legacy 33B 0x10 (mi_02)
    for col in collections {
        if !path_has_mi(&col.path, 2) || col.caps.output_len != 33 {
            continue;
        }
        let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
            continue;
        };
        let mut req = [0u8; 33];
        req[1] = 0x10;
        let in_len = (col.caps.input_len as usize).max(33);
        if let Some(reply) = output_exchange(&handle, &req, in_len, 600, |b| {
            inphic::parse_legacy(b).is_some()
        }) {
            if let Some(leg) = inphic::parse_legacy(&reply) {
                let mut out = VendorQueryOutput::from_reading(
                    leg.reading,
                    HandledBy::Inphic,
                    format!("Inphic Legacy 0x10 ({})", leg.model_code),
                    format!("model={}", leg.model_code),
                );
                out.kind_override = Some(DeviceKind::Mouse);
                out.transport_override = Some(if pid == inphic::PID_RECEIVER {
                    "2.4G"
                } else {
                    "有线"
                });
                return Some(out);
            }
        }
    }

    // 3) 接收器主动状态推送 0x40 / 0x41（5C2F 撞号仅短窗 500ms，拿不到立刻让位给 AJAZZ）
    let contested = pid == inphic::PID_RECEIVER;
    let window_ms = if contested { 500 } else { 1300 };
    for col in collections {
        if col.caps.input_len < 4 || col.caps.usage_page < 0xFF00 {
            continue;
        }
        let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
            continue;
        };
        let mut found = None;
        let _ = wait_report(&handle, col.caps.input_len as usize, window_ms, |b| {
            if let Some((r, m)) = inphic::parse_status(b) {
                found = Some((r, m));
                true
            } else {
                false
            }
        });
        if let Some((reading, model_id)) = found {
            let mut out = VendorQueryOutput::from_reading(
                reading,
                HandledBy::Inphic,
                "Inphic 主动推送 0x40/0x41",
                format!("model_id={model_id}"),
            );
            out.kind_override = Some(DeviceKind::Mouse);
            out.transport_override = Some(if contested { "2.4G" } else { "有线" });
            return Some(out);
        }
    }
    if contested {
        return None;
    }

    // 4) SC525 0x0E 0x20 兜底
    for col in collections {
        if col.caps.usage_page < 0xFF00 || col.caps.output_len < 16 || col.caps.input_len < 10 {
            continue;
        }
        let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
            continue;
        };
        let mut req = vec![0u8; col.caps.output_len as usize];
        req[0] = 0x0E;
        req[1] = 0x20;
        if let Some(resp) = output_exchange(&handle, &req, col.caps.input_len as usize, 600, |b| {
            inphic::parse_sc525(b).is_some()
        }) {
            if let Some(reading) = inphic::parse_sc525(&resp) {
                let mut out = VendorQueryOutput::from_reading(
                    reading,
                    HandledBy::Inphic,
                    "Inphic SC525 0x0E/0x20",
                    "ok",
                );
                out.kind_override = Some(DeviceKind::Mouse);
                return Some(out);
            }
        }
    }
    None
}

// ── 鼠标扩展大族（35+ 品牌）──────────────────────────────────────────────────

fn matches_mouse_channel(family: MouseFamily, pid: u16, c: &HidCollection) -> bool {
    use MouseFamily::*;
    let at = |mi: i32, page: u16, usage: u16| {
        path_has_mi(&c.path, mi) && c.caps.usage_page == page && c.caps.usage == usage
    };
    match family {
        Hechi => at(-1, 0xFFA0, 2) && c.caps.input_len == 64 && c.caps.output_len == 64,
        Ausdom => at(1, 0xFFA0, 2) && c.caps.input_len == 64 && c.caps.output_len == 64,
        Sc525 => at(2, 0xFF0F, 1) && c.caps.input_len == 32 && c.caps.output_len == 16,
        Scyrox => at(2, 0xFF00, 2) && c.caps.input_len == 64 && c.caps.output_len == 64,
        Zynoo => at(-1, 0xFF80, 1) && c.caps.input_len == 17 && c.caps.output_len == 17,
        Waizowl => at(3, 0xFF0A, 1) && c.caps.input_len == 65 && c.caps.output_len == 65,
        SoraV3 => {
            c.caps.usage == 1
                && matches!(c.caps.usage_page, 0xFF00 | 0xFF01 | 0xFF02)
                && c.caps.feature_len == 16
        }
        SoraV2 => {
            at(if pid == 0xAE8C { 1 } else { -1 }, 0xFFA0, 1) && c.caps.feature_len == 32
        }
        Incott => at(-1, 0xFF05, 1) && matches!(c.caps.input_len, 8 | 33),
        Wl83 | Feature83 | Luna83 | Ko83 => c.caps.usage_page >= 0xFF00 && c.caps.feature_len == 65,
        Lamzu83 => {
            c.caps.feature_len == 65
                && (at(1, 0xFFA0, 1) || at(1, 0xFFFF, 1) || at(2, 0xFFFF, 0))
        }
        Cube | Akko => at(-1, 0xFF1C, 0x92) && c.caps.input_len == 64 && c.caps.output_len == 64,
        Ipi => c.caps.usage_page >= 0xFF00 && c.caps.feature_len == 64,
        GwolvesOld => at(2, 0xFFFF, 0) && c.caps.feature_len == 65,
        Gwolves => c.caps.usage_page >= 0xFF00 && c.caps.feature_len == 65,
        Nk => {
            path_has_mi(&c.path, 1)
                && c.caps.usage == 2
                && matches!(c.caps.usage_page, 0xFF02 | 0xFF04)
                && c.caps.input_len == 17
                && c.caps.output_len == 17
        }
        Nordic54 => at(-1, 0xFF05, 1) && c.caps.input_len == 64 && c.caps.output_len == 64,
        VxeR1SePlus => {
            at(-1, 0xFF02, 2)
                && c.caps.input_len == 17
                && c.caps.output_len == 17
                && c.caps.feature_len == 0
        }
        Compx | Hts | Hitscan | Pulsar => {
            at(
                if matches!(family, Pulsar | Hitscan) {
                    1
                } else {
                    -1
                },
                0xFF02,
                2,
            ) && c.caps.input_len == 17
                && c.caps.output_len == 17
        }
        VgnMaster => at(1, 0xFF02, 2) && c.caps.input_len == 17 && c.caps.output_len == 17,
        VgnLd => {
            at(-1, 0xFFA0, 2)
                && matches!(c.caps.output_len, 33 | 64)
                && (4..=65).contains(&c.caps.input_len)
        }
        VgnSe => at(2, 0xFF01, 0x10) && c.caps.input_len == 65 && c.caps.output_len == 65,
        Rog8k => {
            at(2, 0xFF01, 1)
                && (21..=65).contains(&c.caps.input_len)
                && (21..=65).contains(&c.caps.output_len)
        }
        RogStandard => {
            path_has_mi(&c.path, 0)
                && c.caps.usage_page >= 0xFF00
                && c.caps.input_len == 65
                && c.caps.output_len == 65
        }
        MchoseA7V2 => {
            at(-1, 0xFF01, 1)
                && c.caps.feature_len == 65
                && c.caps.input_len == 65
                && c.caps.output_len == 65
        }
        Mchose4d => {
            (at(-1, 0xFF01, 1) || at(-1, 0xFF0B, 0xC4))
                && c.caps.input_len == 64
                && c.caps.output_len == 64
        }
        MchoseOld => at(2, 0xFF01, 1) && c.caps.feature_len == 21,
        MchoseL7 => at(-1, 0xFF01, 1) && matches!(c.caps.input_len, 16 | 64),
        RapooShort => {
            path_has_mi(&c.path, 1)
                && c.caps.usage_page == 0xFF00
                && matches!(c.caps.usage, 2 | 0x14)
                && c.caps.input_len == 13
        }
        Keychron => path_has_mi(&c.path, 4) && c.caps.input_len == 64 && c.caps.feature_len == 64,
        Nzxt => at(-1, 0xFFCA, 1) && c.caps.input_len == 64 && c.caps.output_len == 64,
        Hecate | Delux => at(1, 0xFF1C, 0x92) && c.caps.input_len == 64 && c.caps.output_len == 64,
        AulaV9 => at(1, 0xFF60, 0x61) && c.caps.input_len == 64 && c.caps.output_len == 64,
        DeluxPro => at(2, 0x000A, 0) && (5..=64).contains(&c.caps.input_len),
        X7 => at(3, 0xFF0A, 1) && c.caps.input_len == 65 && c.caps.output_len == 65,
        Bragi => at(1, 0xFF42, 1) && c.caps.input_len == 65 && c.caps.output_len == 65,
        RoyuanMouse => at(-1, 0xFFFF, 2) && c.caps.feature_len == 65,
        Aj159Pro => at(2, 0xFFFF, 2) && c.caps.feature_len == 65,
        X23Pro => at(1, 0x000A, 0) && c.caps.input_len == 32,
    }
}

pub(crate) fn query_mouse_expansion(
    family: MouseFamily,
    vid: u16,
    pid: u16,
    product: &str,
    collections: &[HidCollection],
) -> Option<VendorQueryOutput> {
    use MouseFamily::*;
    for col in collections {
        if !matches_mouse_channel(family, pid, col) {
            continue;
        }
        let result = match family {
            // ── MCHOSE A7 V2 (11/F9 Feature) ──
            MchoseA7V2 => {
                let expected = mouse_expansion::mchose_a7_v2_model(pid);
                if !product.is_empty() && !product.trim().eq_ignore_ascii_case(expected) {
                    continue;
                }
                let Some(handle) = HidHandle::open_rw_sync(&col.path) else {
                    continue;
                };
                let req = mouse_expansion::build_mchose_a7_v2_req();
                let mut found = None;
                for _ in 0..5 {
                    if !handle.set_feature(&req) {
                        std::thread::sleep(Duration::from_millis(70));
                        continue;
                    }
                    std::thread::sleep(Duration::from_millis(90));
                    let mut resp = vec![0u8; (col.caps.feature_len as usize).max(21)];
                    resp[0] = 0x11;
                    if handle.get_feature(&mut resp) {
                        if let Some(r) = mouse_expansion::parse_mchose_a7_v2(&resp[..21], pid) {
                            found = Some(r);
                            break;
                        }
                    }
                }
                found.map(|r| {
                    let mut out = VendorQueryOutput::from_reading(
                        r,
                        HandledBy::MouseExpansion,
                        format!("{expected} Feature 11/F9"),
                        format!("vid=0x{vid:04X} pid=0x{pid:04X}"),
                    );
                    out.device_name = Some(expected.into());
                    out.kind_override = Some(DeviceKind::Mouse);
                    out.transport_override = Some(if pid == 0x4021 { "有线" } else { "2.4G" });
                    out
                })
            }

            // ── MCHOSE Old (A5 V2 11/F9 Feature) ──
            MchoseOld => {
                let Some(handle) = HidHandle::open_rw_sync(&col.path) else {
                    continue;
                };
                let req = mouse_expansion::build_mchose_a7_v2_req();
                let mut parsed = None;
                for _ in 0..2 {
                    let raw = feature_exchange(&handle, &req, 4, 90, |b| {
                        mouse_expansion::parse_mchose_old(b).is_some()
                    })?;
                    match mouse_expansion::parse_mchose_old(&raw)? {
                        MouseDecodeResult::Offline => return None,
                        MouseDecodeResult::Reading(r) => parsed = Some(r),
                    }
                }
                parsed.map(|r| make_mouse_out(r, family, None))
            }

            // ── 被动输入监听族（要求 2 帧确认，绝不发写帧）──
            MchoseL7 | Incott | RapooShort | DeluxPro | X23Pro => {
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let in_len = col.caps.input_len as usize;
                drain_input(&handle, in_len);
                let deadline = Instant::now() + Duration::from_millis(2200);
                let mut hits = 0u8;
                let mut last: Option<BatteryReading> = None;
                while Instant::now() < deadline {
                    let Some(raw) = handle.read_timeout(in_len, 180) else {
                        continue;
                    };
                    if family == DeluxPro && raw.len() > 1 {
                        let allowed: &[u8] = if pid == 0xFA65 {
                            &[0x21, 0x30, 0x32, 0x34, 0x37, 0x38, 0x39, 0x3A]
                        } else {
                            &[0x10, 0x91, 0x29, 0x2A, 0x2B]
                        };
                        if !allowed.contains(&raw[1]) {
                            continue;
                        }
                    }
                    let decoded = if family == MchoseL7 {
                        mouse_expansion::parse_mchose_l7(&raw).map(MouseDecodeResult::Reading)
                    } else {
                        mouse_expansion::decode(family, &raw)
                    };
                    match decoded {
                        Some(MouseDecodeResult::Offline) => return None,
                        Some(MouseDecodeResult::Reading(r)) => {
                            hits += 1;
                            last = Some(r);
                            if hits >= 2 {
                                break;
                            }
                        }
                        None => hits = 0,
                    }
                }
                if hits >= 2 {
                    last.map(|r| make_mouse_out(r, family, None))
                } else {
                    None
                }
            }

            // ── Feature 交换族 ──
            SoraV2 => {
                let Some(handle) = HidHandle::open_rw_sync(&col.path) else {
                    continue;
                };
                let mut req = [0u8; 32];
                req[0] = 5;
                req[1] = 0x15;
                req[4] = 1;
                if pid == 0xAE8C {
                    req[7] = 4;
                }
                let mut reading = None;
                for _ in 0..2 {
                    let raw = feature_exchange(&handle, &req, 4, 60, |b| {
                        b.len() == 32 && b[0] == 5 && b[1] == 0x15 && b[9] <= 100
                    })?;
                    if raw[12] == 0 {
                        return None;
                    }
                    reading = BatteryReading::verified(raw[9], false);
                }
                reading.map(|r| make_mouse_out(r, family, None))
            }
            SoraV3 => {
                let Some(handle) = HidHandle::open_rw_sync(&col.path) else {
                    continue;
                };
                let cmd = |c: u8| {
                    let mut req = [0u8; 16];
                    req[0] = 6;
                    req[1] = c;
                    req[4] = 1;
                    feature_exchange(&handle, &req, 4, 50, |b| {
                        b.len() == 16 && b[0] == 6 && b[1] == c
                    })
                };
                if pid == 0xEB02 && cmd(0x13).map(|b| b[8]) != Some(1) {
                    return None;
                }
                let charging = cmd(0x11)
                    .and_then(|b| (b[8] <= 1).then_some(b[8] == 1))
                    .unwrap_or(false);
                let first = cmd(0x12)?;
                let second = cmd(0x12)?;
                if first[8] > 100 || second[8] > 100 {
                    continue;
                }
                if pid == 0xEB02 && cmd(0x13).map(|b| b[8]) != Some(1) {
                    return None;
                }
                BatteryReading::verified(second[8], charging)
                    .map(|r| make_mouse_out(r, family, None))
            }
            Ipi => {
                let Some(handle) = HidHandle::open_rw_sync(&col.path) else {
                    continue;
                };
                let mut req = [0u8; 64];
                req[0] = 3;
                req[2] = 0x50;
                req[4] = 2;
                req[5] = 0x4F;
                req[6] = 0x81;
                req[1] = mouse_expansion::byte_sum(&req[2..]);
                let _first = feature_exchange(&handle, &req, 3, 90, |b| {
                    mouse_expansion::decode(Ipi, b).is_some()
                })?;
                let second = feature_exchange(&handle, &req, 3, 90, |b| {
                    mouse_expansion::decode(Ipi, b).is_some()
                })?;
                match mouse_expansion::decode(Ipi, &second)? {
                    MouseDecodeResult::Reading(r) => Some(make_mouse_out(r, family, None)),
                    MouseDecodeResult::Offline => return None,
                }
            }
            Feature83 | Wl83 | Lamzu83 | Luna83 | Ko83 => {
                let Some(handle) = HidHandle::open_rw_sync(&col.path) else {
                    continue;
                };
                let target = if (family == Ko83 && pid == 0x6A)
                    || (family == Luna83 && matches!(pid, 0x32 | 0x54))
                {
                    0
                } else {
                    2
                };
                let mut req = [0u8; 65];
                req[3] = target;
                req[4] = 2;
                req[6] = 0x83;
                let mut reading = None;
                for _ in 0..2 {
                    let raw = feature_exchange(&handle, &req, 3, 90, |b| {
                        mouse_expansion::decode(family, b).is_some()
                    })?;
                    match mouse_expansion::decode(family, &raw)? {
                        MouseDecodeResult::Offline => return None,
                        MouseDecodeResult::Reading(r) => reading = Some(r),
                    }
                }
                reading.map(|r| make_mouse_out(r, family, None))
            }
            Gwolves | GwolvesOld => {
                let Some(handle) = HidHandle::open_rw_sync(&col.path) else {
                    continue;
                };
                let mut req = [0u8; 65];
                if family == GwolvesOld {
                    req[2] = 2;
                    req[3] = 0x8F;
                    req[4] = 1;
                } else {
                    req[3] = 2;
                    req[4] = 2;
                    req[6] = 0x83;
                }
                let raw = feature_exchange(&handle, &req, 6, 50, |b| {
                    b.len() == 65
                        && b[0] == 0
                        && b[1] == 0xA1
                        && if family == GwolvesOld {
                            b[2] == 2 && b[3] == 0x8F && b[5] <= 1 && b[6] <= 100
                        } else {
                            b[3] == 2 && b[4] == 2 && b[6] == 0x83 && b[7] <= 1 && b[8] <= 100
                        }
                })?;
                let (lvl, chg) = if family == GwolvesOld {
                    (raw[6], raw[5] == 1)
                } else {
                    (raw[8], raw[7] == 1)
                };
                BatteryReading::verified(lvl, chg).map(|r| make_mouse_out(r, family, None))
            }
            RoyuanMouse => {
                let Some(handle) = HidHandle::open_rw_sync(&col.path) else {
                    continue;
                };
                let mut req = [0u8; 65];
                req[1] = 0xF7;
                let mut lvl = None;
                for _ in 0..2 {
                    let raw = feature_exchange(&handle, &req, 2, 15, |b| {
                        b.len() == 65
                            && b[0] == 0
                            && b[1] <= 1
                            && b[4] <= 1
                            && b[5] == 0
                            && b[6] <= 1
                            && b[3] <= 100
                            && b[1..].iter().any(|&v| v != 0)
                    })?;
                    lvl = Some(raw[3]);
                }
                lvl.and_then(|l| BatteryReading::verified(l, false))
                    .map(|r| make_mouse_out(r, family, None))
            }
            Aj159Pro => {
                let Some(handle) = HidHandle::open_rw_sync(&col.path) else {
                    continue;
                };
                let build_pkt = |cmd: u8| {
                    let mut p = [0u8; 65];
                    p[1] = cmd;
                    if cmd == 0xF6 {
                        p[2] = 5;
                    } else if cmd == 0x8F {
                        p[8] = 0x70;
                    }
                    p
                };
                let read_status = || -> Option<Vec<u8>> {
                    let raw = feature_exchange(&handle, &build_pkt(0xF7), 2, 15, |b| {
                        b.len() == 65 && b[0] == 0
                    })?;
                    let body = &raw[1..];
                    if body[0] > 1
                        || body[3] > 1
                        || body[4] != 0
                        || body[5] > 1
                        || body[2] > 100
                        || body[..6].iter().all(|&x| x == 0)
                    {
                        return None;
                    }
                    Some(body.to_vec())
                };
                let wait_ready = |idx: usize| -> bool {
                    for _ in 0..5 {
                        std::thread::sleep(Duration::from_millis(100));
                        if read_status().map(|b| b[idx] == 1).unwrap_or(false) {
                            return true;
                        }
                    }
                    false
                };
                read_status()?;
                if !handle.set_feature(&build_pkt(0xF6)) || !wait_ready(5) {
                    continue;
                }
                if !handle.set_feature(&build_pkt(0x8F)) || !wait_ready(0) {
                    continue;
                }
                let id_raw = feature_exchange(&handle, &build_pkt(0xFC), 2, 15, |b| {
                    b.len() == 65 && b[0] == 0 && b[1] == 0x8F
                })?;
                let model_id =
                    u32::from_le_bytes([id_raw[2], id_raw[3], id_raw[4], id_raw[5]]);
                if model_id != 1754 {
                    continue;
                }
                let final_st = read_status()?;
                BatteryReading::verified(final_st[2], false)
                    .map(|r| make_mouse_out(r, family, Some("AJAZZ AJ159 PRO")))
            }
            Keychron => {
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let mut req = [0u8; 64];
                req[0] = 0xB3;
                req[1] = 6;
                let mut reading = None;
                for _ in 0..2 {
                    drain_input(&handle, 64);
                    if !handle.set_feature(&req) {
                        reading = None;
                        break;
                    }
                    let resp = wait_report(&handle, 64, 700, |b| {
                        mouse_expansion::decode(Keychron, b).is_some()
                    });
                    match resp.and_then(|r| mouse_expansion::decode(Keychron, &r)) {
                        Some(MouseDecodeResult::Reading(r)) => reading = Some(r),
                        _ => {
                            reading = None;
                            break;
                        }
                    }
                }
                reading.map(|r| make_mouse_out(r, family, None))
            }

            // ── 专用多步 Output/Input 交换族 ──
            Hechi | Ausdom => {
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let online_req = {
                    let mut p = [0u8; 64];
                    p[0] = 11;
                    p[1] = 20;
                    p
                };
                let bat_req = {
                    let mut p = [0u8; 64];
                    p[0] = 11;
                    p[1] = 19;
                    p
                };
                let budget = if family == Hechi { 1800 } else { 500 };
                let is_online = || {
                    output_exchange(&handle, &online_req, 64, budget, |b| {
                        b.len() == 64
                            && (b[0] == 10 || b[0] == 11)
                            && b[1] == 20
                            && b[3] == 0
                            && b[4] != 0
                    })
                    .is_some()
                };
                if !is_online() {
                    return None;
                }
                let raw = output_exchange(&handle, &bat_req, 64, budget, |b| {
                    mouse_expansion::decode(family, b).is_some()
                })?;
                if !is_online() {
                    return None;
                }
                match mouse_expansion::decode(family, &raw)? {
                    MouseDecodeResult::Reading(r) => Some(make_mouse_out(r, family, None)),
                    MouseDecodeResult::Offline => return None,
                }
            }
            Hecate => {
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let online_req = mouse_expansion::build_report4_cmd(0xAA);
                let bat_req = mouse_expansion::build_report4_cmd(0x1A);
                let is_online = || {
                    output_exchange(&handle, &online_req, 64, 900, |b| {
                        b.len() == 64
                            && b[0] == 4
                            && b[3] == 0xAA
                            && !matches!(b[7], 0xFE | 0xFF)
                            && b[8] == 255
                    })
                    .is_some()
                };
                let mut reading = None;
                for _ in 0..2 {
                    if !is_online() {
                        return None;
                    }
                    let raw = output_exchange(&handle, &bat_req, 64, 900, |b| {
                        mouse_expansion::decode(Hecate, b).is_some()
                    })?;
                    if let MouseDecodeResult::Reading(r) = mouse_expansion::decode(Hecate, &raw)? {
                        reading = Some(r);
                    }
                }
                if !is_online() {
                    return None;
                }
                reading.map(|r| make_mouse_out(r, family, None))
            }
            VgnMaster => {
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let online_req = mouse_expansion::build_compx_cmd(3);
                let bat_req = mouse_expansion::build_compx_cmd(4);
                let is_online = || {
                    output_exchange(&handle, &online_req, 17, 900, |b| {
                        b.len() == 17 && b[0] == 8 && b[1] == 3 && b[2] == 0 && b[6] == 1
                    })
                    .is_some()
                };
                if !is_online() {
                    return None;
                }
                let mut reading = None;
                for _ in 0..2 {
                    let raw = output_exchange(&handle, &bat_req, 17, 900, |b| {
                        mouse_expansion::decode(Compx, b).is_some()
                    })?;
                    if let MouseDecodeResult::Reading(r) = mouse_expansion::decode(Compx, &raw)? {
                        reading = Some(r);
                    }
                }
                if !is_online() {
                    return None;
                }
                reading.map(|r| make_mouse_out(r, family, None))
            }
            VgnLd => {
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let mut req = vec![0u8; col.caps.output_len as usize];
                req[0] = 0xA0;
                req[1] = 2;
                req[2] = 0x25;
                let in_len = col.caps.input_len as usize;
                let mut reading = None;
                for _ in 0..2 {
                    let raw = output_exchange(&handle, &req, in_len, 600, |b| {
                        b.len() >= 4 && b[0] != 0 && b[1] == 2 && b[2] == 0x25 && b[3] <= 100
                    })?;
                    reading = BatteryReading::verified(raw[3], false);
                }
                reading.map(|r| make_mouse_out(r, family, None))
            }
            VgnSe => {
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let mut on_req = [0u8; 65];
                on_req[1] = 0x55;
                on_req[2] = 0xED;
                let mut bat_req = [0u8; 65];
                bat_req[1] = 0x55;
                bat_req[2] = 0x30;
                let is_online = || {
                    output_exchange(&handle, &on_req, 65, 900, |b| {
                        let s = if b.len() == 65 && b[0] == 0 { &b[1..] } else { b };
                        s.len() == 64 && s[1] == 0xED && !matches!(s[8], 0 | 1 | 255)
                    })
                    .is_some()
                };
                if !is_online() {
                    return None;
                }
                let mut reading = None;
                for _ in 0..2 {
                    let raw = output_exchange(&handle, &bat_req, 65, 900, |b| {
                        let s = if b.len() == 65 && b[0] == 0 { &b[1..] } else { b };
                        s.len() == 64 && s[1] == 0x30 && s[8] <= 100 && s[9] == 0
                    })?;
                    let s = if raw.len() == 65 && raw[0] == 0 {
                        &raw[1..]
                    } else {
                        &raw
                    };
                    reading = BatteryReading::verified(s[8], false);
                }
                if !is_online() {
                    return None;
                }
                reading.map(|r| make_mouse_out(r, family, None))
            }
            Waizowl => {
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let st_raw =
                    output_exchange(&handle, &mouse_expansion::build_waizowl_cmd(1), 65, 900, |b| {
                        let s = if b.len() == 65 && b[0] == 0 { &b[1..] } else { b };
                        s.len() == 64 && s[0] == 1 && s[3] == 1 && (s[4] & 8) != 0
                    })?;
                let st = if st_raw.len() == 65 && st_raw[0] == 0 {
                    &st_raw[1..]
                } else {
                    &st_raw
                };
                let allowed_ids: &[[u8; 4]] = &[
                    [0xF2, 0x07, 0, 0],
                    [0xF4, 0x07, 0, 0],
                    [0xF6, 0x07, 0, 0],
                    [0xF3, 0x07, 0, 0],
                    [0xF5, 0x07, 0, 0],
                    [0xB0, 0x07, 0, 0],
                ];
                if st.len() < 15 || !allowed_ids.iter().any(|id| id == &st[11..15]) {
                    continue;
                }
                std::thread::sleep(Duration::from_millis(100));
                let raw = output_exchange(
                    &handle,
                    &mouse_expansion::build_waizowl_cmd(0x41),
                    65,
                    900,
                    |b| {
                        let s = if b.len() == 65 && b[0] == 0 { &b[1..] } else { b };
                        s.len() == 64 && s[0] == 0x41 && (s[3] == 1 || s[3] == 3) && s[6] <= 100
                    },
                )?;
                let s = if raw.len() == 65 && raw[0] == 0 {
                    &raw[1..]
                } else {
                    &raw
                };
                BatteryReading::verified(s[6], false).map(|r| make_mouse_out(r, family, None))
            }
            Bragi => {
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let get_prop = |child: u8, prop: u8| -> Option<u32> {
                    let mut req = [0u8; 65];
                    req[1] = 8 | child;
                    req[2] = 2;
                    req[3] = prop;
                    let raw = output_exchange(&handle, &req, 65, 1200, |b| {
                        let s = if b.len() == 65 && b[0] == 0 { &b[1..] } else { b };
                        s.len() == 64 && s[0] == child && s[1] == 2
                    })?;
                    let s = if raw.len() == 65 && raw[0] == 0 {
                        &raw[1..]
                    } else {
                        &raw
                    };
                    if s[2] != 0 {
                        return None;
                    }
                    Some(
                        (s[3] as u32) | ((s[4] as u32) << 8) | ((s[5] as u32) << 16),
                    )
                };
                let present = get_prop(0, 0x36)?;
                if present > 255 {
                    continue;
                }
                let mask = present & 0xFE;
                let mut selected = 0u8;
                for child in 1u8..=7 {
                    if (mask & (1 << child)) == 0 {
                        continue;
                    }
                    if get_prop(child, 0x11) == Some(0x1B1C)
                        && get_prop(child, 0x12) == Some(0x1B4C)
                    {
                        if selected != 0 {
                            selected = 0;
                            break;
                        }
                        selected = child;
                    }
                }
                if selected == 0 {
                    continue;
                }
                let first = get_prop(selected, 0x0F)?;
                let second = get_prop(selected, 0x0F)?;
                if first != second || second > 1000 {
                    continue;
                }
                BatteryReading::verified((second / 10) as u8, false).map(|r| {
                    make_mouse_out(r, family, Some("Corsair IRONCLAW RGB WIRELESS"))
                })
            }

            // ── 标准双读 Output/Input 交换族 ──
            Sc525 | Scyrox | Zynoo | Nordic54 | Compx | Hts | Nk | Hitscan | Pulsar
            | VxeR1SePlus | Akko | Cube | Delux | AulaV9 | RogStandard | Rog8k | Nzxt | X7
            | Mchose4d => {
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let req: Vec<u8> = match family {
                    Sc525 => {
                        let mut p = vec![0u8; 16];
                        p[0] = 14;
                        p[1] = 32;
                        p
                    }
                    Scyrox => mouse_expansion::build_scyrox_req(0x01).to_vec(),
                    Zynoo => {
                        let mut p = vec![0u8; 17];
                        p[1] = 0x9A;
                        p[4] = 8;
                        p
                    }
                    Nordic54 => {
                        let mut p = vec![0u8; 64];
                        p[0] = 8;
                        p[1] = 0x7D;
                        p[2] = 0x72;
                        p[3] = 2;
                        p[5] = if pid == 0x1154 { 0 } else { 1 };
                        p[6] = 7;
                        p[7] = 1;
                        p
                    }
                    Compx | Hts | Nk | Hitscan | Pulsar | VxeR1SePlus => {
                        mouse_expansion::build_compx_cmd(4).to_vec()
                    }
                    Akko => {
                        let mut p = vec![0u8; 64];
                        p[0] = 4;
                        p[3] = 0x1A;
                        p[4] = 6;
                        p
                    }
                    Cube => mouse_expansion::build_cube_req().to_vec(),
                    AulaV9 | Delux => mouse_expansion::build_report4_cmd(0x1A).to_vec(),
                    RogStandard => {
                        let mut p = vec![0u8; 65];
                        p[1] = 0x12;
                        p[2] = 7;
                        p
                    }
                    Rog8k => {
                        let mut p = vec![0u8; col.caps.output_len as usize];
                        p[0] = 3;
                        p[1] = 0x12;
                        p[2] = 7;
                        p
                    }
                    Nzxt => {
                        let mut p = vec![0u8; 64];
                        p[0] = 0x4E;
                        p[1] = 2;
                        p[2] = 0x81;
                        p[4] = 0xB0;
                        p
                    }
                    X7 => {
                        let mut p = vec![0u8; 65];
                        p[1] = 0xAA;
                        p[2] = 0x12;
                        p
                    }
                    Mchose4d => mouse_expansion::build_mchose4d_req().to_vec(),
                    _ => continue,
                };
                let in_len = col.caps.input_len as usize;
                let mut reading = None;
                for _ in 0..2 {
                    let raw = output_exchange(&handle, &req, in_len, 1000, |b| {
                        mouse_expansion::decode(family, b).is_some()
                    })?;
                    match mouse_expansion::decode(family, &raw)? {
                        MouseDecodeResult::Offline => return None,
                        MouseDecodeResult::Reading(r) => reading = Some(r),
                    }
                }
                reading.map(|r| {
                    make_mouse_out(
                        r,
                        family,
                        if family == VxeR1SePlus {
                            Some("VXE R1 SE+")
                        } else {
                            None
                        },
                    )
                })
            }
        };

        if let Some(out) = result {
            return Some(out);
        }
    }
    None
}

fn make_mouse_out(
    reading: BatteryReading,
    family: MouseFamily,
    model_override: Option<&'static str>,
) -> VendorQueryOutput {
    let mut out = VendorQueryOutput::from_reading(
        reading,
        HandledBy::MouseExpansion,
        format!("鼠标扩展协议 ({family:?})"),
        format!("family={family:?}"),
    );
    out.device_name = model_override.map(String::from);
    out.kind_override = Some(DeviceKind::Mouse);
    out.transport_override = Some("2.4G");
    out
}

// ── SteelSeries Arctis / Nova 耳机大族（24 款）───────────────────────────────

pub(crate) fn query_arctis_headset(
    profile: ArctisProfile,
    collections: &[HidCollection],
) -> Option<VendorQueryOutput> {
    for col in collections {
        if !path_has_mi(&col.path, profile.interface_mi())
            || col.caps.usage_page != 0xFFC0
            || col.caps.usage != 1
        {
            continue;
        }
        let len_ok = if profile.report_id() == 0 {
            matches!(col.caps.input_len, 64 | 65) && matches!(col.caps.output_len, 64 | 65)
        } else {
            col.caps.input_len == 64 && col.caps.output_len == 64
        };
        if !len_ok {
            continue;
        }
        let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
            continue;
        };
        let req = headset_expansion::build_arctis_status_req(profile, col.caps.output_len as usize);
        let in_len = col.caps.input_len as usize;
        let mut parsed = None;
        drain_input(&handle, in_len);
        if !handle.write_timeout(&req, 300) {
            continue;
        }
        let _ = wait_report(&handle, in_len, 900, |b| {
            if b == req.as_slice() {
                return false;
            }
            if let Some(res) = headset_expansion::decode_arctis(profile, b) {
                parsed = Some(res);
                true
            } else {
                false
            }
        });
        match parsed {
            Some(HeadsetDecodeResult::Reading(reading)) => {
                let mut out = VendorQueryOutput::from_reading(
                    reading,
                    HandledBy::SteelSeriesHeadset,
                    format!("SteelSeries Arctis ({:?})", profile.layout),
                    format!("mi={}", profile.interface_mi()),
                );
                out.device_name = Some(profile.model.into());
                out.kind_override = Some(DeviceKind::Headset);
                out.transport_override = Some("2.4G");
                return Some(out);
            }
            Some(HeadsetDecodeResult::Offline) => return None,
            None => continue,
        }
    }
    None
}

// ── 其它无线耳机扩展协议（Razer / ROG / Bolutek / MHUB / V9Pro）─────────────

pub(crate) fn query_extra_headset(
    family: ExtraHeadsetFamily,
    model: &'static str,
    pid: u16,
    collections: &[HidCollection],
) -> Option<VendorQueryOutput> {
    use ExtraHeadsetFamily::*;
    for col in collections {
        let io64 = col.caps.input_len == 64 && col.caps.output_len == 64;
        let ch_ok = match family {
            BlacksharkPa => matches!(col.caps.usage_page, 0xFF00 | 0xFF14) && io64,
            BarracudaPa => {
                col.caps.usage_page == 0xFF00 && io64 && (pid != 0x053C || col.caps.usage == 1)
            }
            RazerV3Pro => {
                col.caps.usage_page == 0xFF14
                    && col.caps.usage == 1
                    && io64
                    && col.caps.feature_len == 0
                    && (pid != 0x101B || path_has_mi(&col.path, 5))
            }
            RazerV3Passive => {
                path_has_mi(&col.path, 5)
                    && col.caps.usage_page == 0xFF14
                    && col.caps.usage == 1
                    && io64
            }
            RogHeadset => {
                col.caps.usage_page == 0xFF00
                    && col.caps.output_len == 64
                    && (9..=64).contains(&col.caps.input_len)
                    && (pid != 0x1AFA || (path_has_mi(&col.path, 3) && col.caps.usage == 1 && io64))
            }
            AtkN9V2 => {
                path_has_mi(&col.path, 0)
                    && matches!(col.caps.usage_page, 0xFF90 | 0xFF82)
                    && col.caps.usage == 1
                    && io64
            }
            Bolutek => {
                path_has_mi(&col.path, 0)
                    && matches!(col.caps.usage_page, 0xFF21 | 0xFF22 | 0xFF82 | 0xFF90)
                    && col.caps.usage == 1
                    && io64
            }
            V9Pro => {
                path_has_mi(&col.path, 0)
                    && col.caps.usage_page == 0xFF90
                    && col.caps.usage == 1
                    && col.caps.input_len == 64
            }
            Mhub => col.caps.usage_page >= 0xFF00 && io64,
            Zhou => path_has_mi(&col.path, 3) && io64,
            RogStrixGo => {
                path_has_mi(&col.path, 3)
                    && col.caps.usage_page == 0xFF00
                    && col.caps.usage == 1
                    && col.caps.feature_len == 64
            }
            LogiCenturion | LogiG325 => {
                let mi = if pid == 0x0B35 { 5 } else { 3 };
                path_has_mi(&col.path, mi)
                    && col.caps.usage_page == 0xFFA0
                    && col.caps.usage == 1
                    && io64
            }
            AstroGen3 | AstroGen4 => {
                matches!(col.caps.usage_page, 0xFF32 | 0xFF31)
                    && col.caps.usage == 0x74
                    && io64
            }
            RazerNariStatus => {
                col.caps.usage_page == 0xFF00
                    && col.caps.usage == 1
                    && col.caps.feature_len == 64
                    && (pid != 0x051C || path_has_mi(&col.path, 5))
            }
            RazerKrakenV4 => col.caps.usage_page == 0xFF14 && col.caps.usage == 1 && io64,
            RazerBlackSharkV3X => path_has_mi(&col.path, 0) && col.caps.feature_len == 64,
            FractalScape => col.caps.usage_page == 0xFF00 && col.caps.usage == 1 && io64,
            AulaA7Pro => {
                path_has_mi(&col.path, 0)
                    && col.caps.usage_page == 0xFF90
                    && col.caps.usage == 1
                    && io64
            }
        };
        if !ch_ok {
            continue;
        }
        let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
            continue;
        };

        let reading: Option<BatteryReading> = match family {
            BlacksharkPa | BarracudaPa => {
                let bs = family == BlacksharkPa;
                let en = headset_expansion::build_razer_pa_req(bs, Some(true));
                let dis = headset_expansion::build_razer_pa_req(bs, Some(false));
                let q = headset_expansion::build_razer_pa_req(bs, None);
                let mut found = None;
                for _ in 0..2 {
                    drain_input(&handle, 64);
                    let mut got = None;
                    if handle.write_timeout(&en, 250) {
                        std::thread::sleep(Duration::from_millis(if bs { 35 } else { 50 }));
                        for _ in 0..(if bs { 3 } else { 4 }) {
                            if bs {
                                let _ = handle.write_timeout(&en, 200);
                                std::thread::sleep(Duration::from_millis(35));
                            }
                            if let Some(resp) = output_exchange(
                                &handle,
                                &q,
                                64,
                                if bs { 200 } else { 800 },
                                |b| headset_expansion::decode_razer_pa(b, bs).is_some(),
                            ) {
                                got = headset_expansion::decode_razer_pa(&resp, bs);
                                break;
                            }
                        }
                        let _ = handle.write_timeout(&dis, 200);
                    }
                    if got.is_none() {
                        found = None;
                        break;
                    }
                    found = got;
                }
                found
            }
            RazerV3Pro => {
                let get_cmd = |cmd: u8| -> Option<u8> {
                    let req = headset_expansion::build_razer_v3_req(cmd);
                    let resp = output_exchange(&handle, &req, 64, 900, |b| {
                        b.len() == 64 && b[0] == 2 && b[10] == cmd
                    })?;
                    headset_expansion::decode_razer_v3_pro(&resp, cmd)
                };
                let ps = pid == 0x101B;
                let mut lvl = None;
                for _ in 0..2 {
                    if ps && get_cmd(0x20) != Some(1) {
                        return None;
                    }
                    lvl = get_cmd(0x21);
                    if lvl.is_none() {
                        break;
                    }
                }
                if ps && get_cmd(0x20) != Some(1) {
                    return None;
                }
                lvl.and_then(|l| BatteryReading::verified(l, false))
            }
            RazerV3Passive => {
                drain_input(&handle, 64);
                let resp = wait_report(&handle, 64, 1800, |b| {
                    b.len() == 64
                        && b[0] == 2
                        && b[10] == 0x21
                        && (b[11] == 1 || b[11] == 2)
                        && b[12] == 1
                        && b[13] <= 100
                });
                resp.and_then(|r| BatteryReading::verified(r[13], false))
            }
            RogHeadset => {
                let in_len = col.caps.input_len as usize;
                let mut q = [0u8; 64];
                q[0] = 0xCC;
                q[1] = 0x12;
                q[2] = 7;
                let mut found = None;
                for _ in 0..2 {
                    let resp = output_exchange(&handle, &q, in_len, 1200, |b| {
                        headset_expansion::decode_rog_headset(b).is_some()
                    });
                    found = resp.and_then(|r| headset_expansion::decode_rog_headset(&r));
                    if found.is_none() {
                        break;
                    }
                }
                if let Some(mut r) = found {
                    q[2] = 8;
                    if let Some(chg) = output_exchange(&handle, &q, in_len, 900, |b| {
                        b.len() >= 9
                            && b[0] == 0xCC
                            && b[1] == 0x12
                            && b[2] == 8
                            && b[5] <= 1
                            && !(b[5] == 255 && b[6] == 170)
                    }) {
                        r.charging = chg[5] == 1;
                    }
                    Some(r)
                } else {
                    None
                }
            }
            AtkN9V2 | Bolutek | Mhub | V9Pro | Zhou => {
                if family == V9Pro && col.caps.output_len == 0 {
                    // 纯被动输入监听
                    drain_input(&handle, 64);
                    let resp = wait_report(&handle, 64, 1600, |b| {
                        headset_expansion::decode_bolutek(b, true, false).is_some()
                    });
                    resp.and_then(|r| headset_expansion::decode_bolutek(&r, true, false))
                } else {
                    let mut req = [0u8; 64];
                    if family == Mhub {
                        req[0..9].copy_from_slice(&[0x55, 0xAA, 1, 0, 1, 0, 1, 11, 0]);
                    } else {
                        req[0..3].copy_from_slice(&[0x55, 0x65, 1]);
                    }
                    let mut found = None;
                    for _ in 0..2 {
                        let resp = output_exchange(&handle, &req, 64, 1200, |b| {
                            if family == Mhub {
                                headset_expansion::decode_mhub_headset(b).is_some()
                            } else {
                                headset_expansion::decode_bolutek(
                                    b,
                                    family == V9Pro,
                                    family == Zhou,
                                )
                                .is_some()
                            }
                        });
                        found = resp.and_then(|r| {
                            if family == Mhub {
                                headset_expansion::decode_mhub_headset(&r)
                            } else {
                                headset_expansion::decode_bolutek(
                                    &r,
                                    family == V9Pro,
                                    family == Zhou,
                                )
                            }
                        });
                        if found.is_none() {
                            break;
                        }
                    }
                    found
                }
            }
            RogStrixGo => {
                let mut req = [0u8; 64];
                req[..9].copy_from_slice(&[0xFF, 0x0A, 0x00, 0xFD, 0x04, 0x12, 0xF1, 0x02, 0x05]);
                let mut found = None;
                for _ in 0..3 {
                    if let Some(raw) = feature_exchange(&handle, &req, 2, 45, |b| {
                        b.len() >= 13 && b[1] != 1 && headset_expansion::decode_rog_strix_go(b).is_some()
                    }) {
                        found = headset_expansion::decode_rog_strix_go(&raw);
                        if found.is_some() {
                            break;
                        }
                    }
                }
                found
            }
            LogiCenturion => {
                let rid = if pid == 0x0AF7 { 0x51u8 } else { 0x50u8 };
                const SW_ID: u8 = 0x0B;
                let root_req = headset_expansion::build_centurion_frame(rid, &[0, SW_ID, 0, 3]);
                let root = output_exchange(&handle, &root_req, 64, 800, |b| {
                    headset_expansion::centurion_payload(rid, b)
                        .map(|p| p.len() >= 3 && p[0] == 0 && p[1] == SW_ID && p[2] > 0 && p[2] < 0xFF)
                        .unwrap_or(false)
                });
                let Some(bridge) = root
                    .as_deref()
                    .and_then(|r| headset_expansion::centurion_payload(rid, r))
                    .map(|p| p[2])
                else {
                    continue;
                };
                let read_bridge = |idx: u8, args: &[u8]| -> Option<Vec<u8>> {
                    let mut pay = vec![bridge, 0x11, 0, (args.len() + 3) as u8, 0, idx, SW_ID];
                    pay.extend_from_slice(args);
                    let req = headset_expansion::build_centurion_frame(rid, &pay);
                    let resp = output_exchange(&handle, &req, 64, 800, |b| {
                        headset_expansion::centurion_payload(rid, b)
                            .map(|p| {
                                p.len() >= 8
                                    && p[0] == bridge
                                    && p[1] == 0x10
                                    && p[4] == 0
                                    && p[5] == idx
                                    && p[6] == SW_ID
                            })
                            .unwrap_or(false)
                    })?;
                    headset_expansion::centurion_payload(rid, &resp).map(|p| p.to_vec())
                };
                let lookup = read_bridge(0, &[1, 4]);
                let Some(bat_idx) = lookup.and_then(|p| (p[7] > 0 && p[7] < 0xFF).then_some(p[7]))
                else {
                    continue;
                };
                read_bridge(bat_idx, &[]).and_then(|p| {
                    if p[7] <= 100 {
                        let chg = p.get(9).copied().map(|c| c == 1 || c == 2).unwrap_or(false);
                        BatteryReading::verified(p[7], chg)
                    } else {
                        None
                    }
                })
            }
            LogiG325 => {
                let mut req = [0u8; 64];
                req[..11].copy_from_slice(&[0x50, 0x23, 0x0B, 0, 3, 0x1A, 0, 3, 0, 7, 0x0A]);
                output_exchange(&handle, &req, 64, 1000, |b| {
                    headset_expansion::decode_logi_g325(b).is_some()
                })
                .and_then(|r| headset_expansion::decode_logi_g325(&r))
            }
            AstroGen3 | AstroGen4 => {
                let poll_astro = |cmd: u8, check: fn(&[u8]) -> bool| {
                    let req = headset_expansion::build_astro_req(cmd);
                    output_exchange(&handle, &req, 64, 800, |b| {
                        b.len() == 64 && b[0] == 2 && b[1] == 2 && check(b)
                    })
                };
                let linked = || {
                    poll_astro(0x54, |r| (r[2] & 0x3F) != 0)
                        .map(|r| (r[3] & 2) != 0)
                        .unwrap_or(false)
                };
                if !linked() {
                    return None;
                }
                let gen3 = family == AstroGen3;
                let off = if gen3 { 17 } else { 3 };
                let bat = if gen3 {
                    poll_astro(0x72, |r| {
                        (r[17] & 0x7F) <= 100 && (r[2] & 0x3F) >= 16 && r[15] == 2 && r[16] == 4
                    })
                } else {
                    poll_astro(0x7C, |r| (r[3] & 0x7F) <= 100)
                };
                if !linked() {
                    return None;
                }
                bat.and_then(|b| BatteryReading::verified(b[off] & 0x7F, (b[off] & 0x80) != 0))
            }
            RazerNariStatus => {
                let mut req = [0u8; 64];
                req[..9].copy_from_slice(&[0xFF, 0x0A, 0x00, 0xFD, 0x04, 0x12, 0xF1, 0x02, 0x05]);
                feature_exchange(&handle, &req, 5, 95, |b| {
                    headset_expansion::decode_razer_nari_status(b).is_some()
                })
                .and_then(|r| headset_expansion::decode_razer_nari_status(&r))
            }
            RazerKrakenV4 => {
                let seq = KB_SEQ.fetch_add(1, Ordering::Relaxed);
                let query = |s: u8, chg: bool| -> Option<u8> {
                    let mut f = [0u8; 64];
                    f[0] = 2;
                    f[2] = 0x60 | (s & 0x1F);
                    f[6] = 4;
                    f[9] = 0x80;
                    f[10] = if chg { 0x2A } else { 0x21 };
                    f[62] = f[..62].iter().fold(0u8, |a, &x| a ^ x);
                    let resp = output_exchange(&handle, &f, 64, 800, |r| {
                        r.len() == 64
                            && r[0] == f[0]
                            && r[2] == f[2]
                            && r[8] == 0x80
                            && r[9] == 0x80
                            && r[10] == f[10]
                            && r[11] == 1
                            && (1..=48).contains(&r[12])
                    })?;
                    Some(resp[13])
                };
                let lvl = query(seq, false).filter(|&v| v <= 100);
                lvl.and_then(|l| {
                    let chg = query(seq.wrapping_add(1), true) == Some(1);
                    BatteryReading::verified(l, chg)
                })
            }
            RazerBlackSharkV3X => {
                let seq = KB_SEQ.fetch_add(1, Ordering::Relaxed);
                let mut f = [0u8; 64];
                f[0] = 7;
                f[2] = seq;
                f[6] = 2;
                f[7] = 7;
                f[8] = 0x80;
                f[62] = f[3..61].iter().fold(0u8, |a, &x| a ^ x);
                let raw = feature_exchange(&handle, &f, 3, 60, |r| {
                    r.len() == 64 && r[0] == 7 && r[1] == 2 && r[2] == seq && r[7] == 7 && r[8] == 0x80
                });
                raw.and_then(|r| {
                    let lvl = r[10];
                    if lvl <= 100 && !(pid == 0x057C && lvl == 0) {
                        BatteryReading::verified(lvl, false)
                    } else {
                        None
                    }
                })
            }
            FractalScape => {
                let mut req = [0u8; 64];
                req[..3].copy_from_slice(&[2, 0xF1, 0x21]);
                output_exchange(&handle, &req, 64, 900, |r| {
                    r.len() >= 16 && r[..4] == [2, 0xF1, 0x21, 0] && r[15] <= 100
                })
                .and_then(|r| BatteryReading::verified(r[15], false))
            }
            AulaA7Pro => {
                let mut req = [0u8; 64];
                req[..3].copy_from_slice(&[0x55, 0x65, 1]);
                output_exchange(&handle, &req, 64, 900, |r| {
                    r.len() >= 4 && r[0] == 0x55 && r[1] == 0x65 && r[2] <= 100 && (r[3] == 0 || r[3] == 2)
                })
                .and_then(|r| BatteryReading::verified(r[2], false))
            }
        };

        if let Some(r) = reading {
            let mut out = VendorQueryOutput::from_reading(
                r,
                HandledBy::HeadsetExpansion,
                format!("耳机扩展协议 ({family:?})"),
                format!("family={family:?}"),
            );
            out.device_name = Some(model.into());
            out.kind_override = Some(DeviceKind::Headset);
            out.transport_override = Some("2.4G");
            return Some(out);
        }
    }
    None
}

// ── 键盘扩展大族（15+ 品牌）──────────────────────────────────────────────────

static KB_SEQ: AtomicU8 = AtomicU8::new(1);

fn matches_kb_channel(family: KeyboardFamily, pid: u16, c: &HidCollection) -> bool {
    use KeyboardFamily::*;
    let page = |p: u16, u: u16| c.caps.usage_page == p && c.caps.usage == u;
    let io = |lo: u16, hi: u16| {
        (lo..=hi).contains(&c.caps.input_len) && (lo..=hi).contains(&c.caps.output_len)
    };
    match family {
        AtkHfd => {
            page(0xFF60, 0x61)
                && c.caps.input_len == 33
                && c.caps.output_len == 33
                && c.caps.feature_len == 0
        }
        SonixRf32 => {
            path_has_mi(&c.path, 3)
                && page(0xFF60, 0x61)
                && c.caps.input_len == 33
                && c.caps.output_len == 33
        }
        Nova => path_has_mi(&c.path, 3) && page(0xFF60, 0x61) && io(33, 65),
        Cherry => path_has_mi(&c.path, 1) && page(0xFF1C, 0x92) && io(11, 65),
        Lofree => page(0xFF1C, 0x92) && c.caps.input_len == 32 && c.caps.output_len == 32,
        MchoseBy => {
            path_has_mi(&c.path, 1)
                && matches!(c.caps.usage_page, 0xFF02 | 0xFF04)
                && c.caps.usage == 2
                && (20..=65).contains(&c.caps.input_len)
                && (20..=65).contains(&c.caps.output_len)
        }
        Glw => page(1, 0) && c.caps.input_len == 65 && c.caps.output_len == 65,
        Qhw => {
            path_has_mi(&c.path, 2)
                && page(0xFF80, 1)
                && matches!(c.caps.input_len, 32 | 64)
                && c.caps.output_len == c.caps.input_len
        }
        Vgn => {
            path_has_mi(&c.path, 1)
                && page(0xFF1C, 0x92)
                && (14..=65).contains(&c.caps.input_len)
                && (8..=65).contains(&c.caps.output_len)
        }
        AtkV75 => {
            path_has_mi(&c.path, 1)
                && page(0xFF1C, 0x92)
                && matches!(c.caps.input_len, 64 | 65)
                && matches!(c.caps.output_len, 64 | 65)
        }
        VgnV3 => path_has_mi(&c.path, 1) && c.caps.usage_page >= 0xFF00 && io(20, 65),
        VgnV4 => {
            path_has_mi(&c.path, if pid == 0x2A04 { 1 } else { 3 })
                && page(0xFF60, 0x61)
                && io(64, 65)
        }
        Exx => page(0xFF60, 0x61) && io(64, 65),
        RogDirect => {
            (pid == 0x196B || path_has_mi(&c.path, 1))
                && page(0xFF00, 1)
                && c.caps.input_len == 65
                && c.caps.output_len == 65
        }
        Relay => path_has_mi(&c.path, 2) && page(0xFFFF, 2) && (10..=65).contains(&c.caps.feature_len),
        Irok => {
            (pid == 0x502B || path_has_mi(&c.path, 2))
                && page(0xFFFF, 2)
                && c.caps.feature_len == 65
        }
        Neon => c.caps.usage_page >= 0xFF00 && c.caps.feature_len == 65,
        RoyuanLegacy => path_has_mi(&c.path, 2) && page(0xFFFF, 2) && c.caps.feature_len == 65,
        Langtu => page(0xFF01, 0xFF01) && c.caps.input_len == 65 && c.caps.output_len == 65,
        Pmo | PmoCable => {
            path_has_mi(&c.path, 1)
                && page(0xFF60, 0x61)
                && matches!(c.caps.input_len, 33 | 65)
                && c.caps.output_len == c.caps.input_len
        }
    }
}

pub(crate) fn query_keyboard_expansion(
    family: KeyboardFamily,
    vid: u16,
    pid: u16,
    collections: &[HidCollection],
) -> Option<VendorQueryOutput> {
    use KeyboardFamily::*;
    for col in collections {
        if !matches_kb_channel(family, pid, col) {
            continue;
        }
        let in_len = col.caps.input_len as usize;
        let out_len = col.caps.output_len as usize;

        let reading_and_model: Option<(BatteryReading, Option<&'static str>)> = match family {
            AtkHfd => {
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let wired = matches!(pid, 0x111E | 0x114D | 0x1151 | 0x1231);
                let is_online = || {
                    let mut q = [0u8; 33];
                    q[1] = 0xAA;
                    q[2] = 0xFD;
                    output_exchange(&handle, &q, 33, 800, |b| {
                        let s = if b.len() == 33 && b[0] == 0 { &b[1..] } else { b };
                        s.len() == 32 && s[0] == 0x55 && s[1] == 0xFD && s[2] == 1
                    })
                    .is_some()
                };
                let mut bat_q = [0u8; 33];
                bat_q[1] = 2;
                bat_q[2] = 0x96;
                bat_q[3] = 0x24;
                let mut found = None;
                for _ in 0..2 {
                    if !wired && !is_online() {
                        return None;
                    }
                    let resp = output_exchange(&handle, &bat_q, 33, 800, |b| {
                        keyboard_expansion::decode_atk_hfd(b).is_some()
                    })?;
                    found = keyboard_expansion::decode_atk_hfd(&resp);
                }
                if !wired && !is_online() {
                    return None;
                }
                found.map(|r| (r, None))
            }
            SonixRf32 | Nova => {
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let check_sum = family == SonixRf32 && pid == 0x024F;
                let mut req = vec![0u8; out_len];
                req[1] = 0x20;
                req[2] = 1;
                if req.len() > 32 {
                    req[32] = 0x21;
                }
                let mut found = None;
                for _ in 0..2 {
                    let resp = output_exchange(&handle, &req, in_len, 600, |b| {
                        keyboard_expansion::decode_nova(b, check_sum).is_some()
                    })?;
                    found = keyboard_expansion::decode_nova(&resp, check_sum);
                }
                found.map(|r| (r, None))
            }
            Cherry => {
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let mut req = vec![0u8; out_len];
                req[0] = 4;
                req[3] = 0x1A;
                req[4] = 3;
                req[7] = 0x55;
                let mut found = None;
                for _ in 0..2 {
                    let resp = output_exchange(&handle, &req, in_len, 900, |b| {
                        keyboard_expansion::decode_cherry(b).is_some()
                    })?;
                    found = keyboard_expansion::decode_cherry(&resp);
                }
                found.map(|r| (r, None))
            }
            Lofree => {
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let get_cmd = |cmd: u8| -> Option<u8> {
                    let mut start = [0u8; 32];
                    start[0] = 4;
                    start[3] = 1;
                    let mut stop = [0u8; 32];
                    stop[0] = 4;
                    stop[3] = 2;
                    let mut q = [0u8; 32];
                    q[0] = 4;
                    q[3] = cmd;
                    drain_input(&handle, 32);
                    if !handle.write_timeout(&start, 250) {
                        return None;
                    }
                    let _ = wait_report(&handle, 32, 900, |b| b.len() >= 4 && b[0] == 4 && b[3] == 1);
                    let got = if handle.write_timeout(&q, 250) {
                        wait_report(&handle, 32, 1100, |b| {
                            b.len() >= 9
                                && b[0] == 4
                                && (b[3] == cmd || b[3] == 0)
                                && b[5] == 0
                                && b[6] == 0
                                && b[1..].iter().any(|&x| x != 0)
                        })
                        .map(|b| b[8])
                    } else {
                        None
                    };
                    let _ = handle.write_timeout(&stop, 250);
                    got
                };
                let mut lvl = None;
                for _ in 0..2 {
                    if get_cmd(0xAA) != Some(1) {
                        return None;
                    }
                    let l = get_cmd(0x1A)?;
                    if l > 100 {
                        return None;
                    }
                    lvl = Some(l);
                }
                if get_cmd(0xAA) != Some(1) {
                    return None;
                }
                lvl.and_then(|l| BatteryReading::verified(l, false))
                    .map(|r| (r, None))
            }
            MchoseBy => {
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let req = keyboard_expansion::build_mchose_by_req(out_len);
                let mut found = None;
                for _ in 0..2 {
                    let resp = output_exchange(&handle, &req, in_len, 1200, |b| {
                        keyboard_expansion::decode_mchose_by(b).is_some()
                    })?;
                    found = keyboard_expansion::decode_mchose_by(&resp);
                }
                found.map(|r| (r, None))
            }
            Glw => {
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let read_block = |cmd: u8, off: u16, cnt: u8, drain: bool| -> Option<Vec<u8>> {
                    let req = keyboard_expansion::build_glw_req(cmd, off, cnt);
                    if drain {
                        drain_input(&handle, 65);
                    }
                    if !handle.write_timeout(&req, 250) {
                        return None;
                    }
                    let raw = wait_report(&handle, 65, 600, |b| {
                        let s = if b.len() == 65 && b[0] == 0 { &b[1..] } else { b };
                        s.len() == 64
                            && s[0] == 0xAA
                            && s[1] == cmd
                            && s[4] == cnt
                            && u16::from_le_bytes([s[5], s[6]]) == off
                    })?;
                    let s = if raw.len() == 65 && raw[0] == 0 {
                        &raw[1..]
                    } else {
                        &raw
                    };
                    Some(s[8..8 + cnt as usize].to_vec())
                };
                let mut found = None;
                for _ in 0..2 {
                    let basis = read_block(4, 0, 56, true)?;
                    let slot = keyboard_expansion::glw_active_slot(&basis)?;
                    let mut data = read_block(5, (slot * 64) as u16, 56, false)?;
                    let tail = read_block(5, (slot * 64 + 56) as u16, 8, false)?;
                    data.extend_from_slice(&tail);
                    let check = read_block(4, 0, 56, false)?;
                    if check[..6] != basis[..6] {
                        return None;
                    }
                    let lvl = data[32] & 0x7F;
                    let chg = (data[32] & 0x80) != 0;
                    found = BatteryReading::verified(lvl, chg);
                }
                found.map(|r| (r, None))
            }
            Qhw => {
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let seq = KB_SEQ.fetch_add(1, Ordering::Relaxed);
                let req = mchose_kb::build_battery_query(seq);
                let slice = &req[..out_len.min(64)];
                let resp = output_exchange(&handle, slice, in_len, 800, |b| {
                    mchose_kb::parse_battery_response(b, seq).is_some()
                })?;
                mchose_kb::parse_battery_response(&resp, seq).map(|r| (r, None))
            }
            Vgn | AtkV75 => {
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let mut found = None;
                for _ in 0..2 {
                    let seq = if family == AtkV75 {
                        KB_SEQ.fetch_add(1, Ordering::Relaxed) as u16
                    } else {
                        0
                    };
                    let mut req = vec![0u8; out_len];
                    req[0] = 4;
                    req[1] = (seq & 0xFF) as u8;
                    req[2] = (seq >> 8) as u8;
                    req[3] = 0x1A;
                    req[4] = if family == AtkV75 { 0 } else { 6 };
                    let resp = output_exchange(&handle, &req, in_len, 1200, |b| {
                        b.len() >= 14
                            && b[0] == 4
                            && b[1] == req[1]
                            && b[2] == req[2]
                            && b[3] == 0x1A
                            && b[8] <= 100
                            && b[8..14].iter().any(|&x| x != 0)
                    })?;
                    found = BatteryReading::verified(resp[8], false);
                }
                found.map(|r| (r, None))
            }
            VgnV3 => {
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let req = keyboard_expansion::build_mchose_by_req(out_len);
                let mut found = None;
                for _ in 0..2 {
                    let resp = output_exchange(&handle, &req, in_len, 1200, |b| {
                        b.len() >= 20
                            && b[0] == 19
                            && b[1] == 74
                            && b[2] == 1
                            && b[3] == 0
                            && b[5] <= 100
                    })?;
                    found = BatteryReading::verified(resp[5], false);
                }
                found.map(|r| (r, None))
            }
            VgnV4 | Exx => {
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let is_exx = family == Exx;
                let report_id = 1u8;
                let req = keyboard_expansion::build_vgn_v4_req(out_len, report_id);
                let mut found = None;
                for _ in 0..2 {
                    let resp = output_exchange(&handle, &req, in_len, 1200, |b| {
                        keyboard_expansion::decode_vgn_v4(b, report_id, is_exx).is_some()
                    })?;
                    found = keyboard_expansion::decode_vgn_v4(&resp, report_id, is_exx);
                }
                found.map(|r| (r, None))
            }
            RogDirect => {
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let charging_known = pid != 0x196B;
                let mut req = [0u8; 65];
                req[1] = 0x12;
                req[2] = 1;
                let mut found = None;
                for _ in 0..2 {
                    let resp = output_exchange(&handle, &req, 65, 1200, |b| {
                        keyboard_expansion::decode_rog_direct(b, charging_known).is_some()
                    })?;
                    found = keyboard_expansion::decode_rog_direct(&resp, charging_known);
                }
                found.map(|r| (r, None))
            }
            Irok | Neon | RoyuanLegacy => {
                let Some(handle) = HidHandle::open_rw_sync(&col.path) else {
                    continue;
                };
                if family == RoyuanLegacy {
                    let mut svc = [0u8; 65];
                    svc[1] = 0xFD;
                    let ok = feature_exchange(&handle, &svc, 2, 20, |b| {
                        b.len() == 65
                            && b[1] == 0xAA
                            && b[2] == 0x55
                            && b[3..].iter().all(|&x| x == 0)
                    });
                    if ok.is_none() {
                        continue;
                    }
                }
                let mut req = [0u8; 65];
                req[1] = if family == RoyuanLegacy { 0xFB } else { 0xF7 };
                if family != RoyuanLegacy {
                    req[8] = 8;
                }
                let mut found: Option<BatteryReading> = None;
                for _ in 0..2 {
                    let raw = feature_exchange(&handle, &req, 2, 20, |b| {
                        if family == RoyuanLegacy {
                            keyboard_expansion::decode_royuan_legacy(b).is_some()
                        } else {
                            keyboard_expansion::decode_royuan(b, family == Neon).is_some()
                        }
                    })?;
                    let next = if family == RoyuanLegacy {
                        keyboard_expansion::decode_royuan_legacy(&raw)?
                    } else {
                        keyboard_expansion::decode_royuan(&raw, family == Neon)?
                    };
                    if family == RoyuanLegacy && found.map(|f| f.level != next.level).unwrap_or(false)
                    {
                        return None;
                    }
                    found = Some(next);
                }
                found.map(|r| (r, None))
            }
            Relay => {
                let Some(handle) = HidHandle::open_rw_sync(&col.path) else {
                    continue;
                };
                let valkyrie = vid == 0x374A;
                let flen = col.caps.feature_len as usize;
                let read_status = || -> Option<(u8, bool, bool)> {
                    let mut req = vec![0u8; flen];
                    req[1] = 0xF7;
                    let raw = feature_exchange(&handle, &req, 2, 15, |b| b.len() == flen)?;
                    let b = &raw[1..];
                    if b.len() < 9
                        || b[0] > 1
                        || b[3] != 0
                        || b[4] > 1
                        || b[5] > 1
                        || !(b[6] == 1 || b[6] == 3)
                        || b[8] != 0
                        || b[1] > 100
                    {
                        return None;
                    }
                    Some((b[1], b[0] == 1, b[5] == 1))
                };
                let (lvl1, ready1, can1) = read_status()?;
                if ready1 || !can1 {
                    continue;
                }
                let mut f6 = vec![0u8; flen];
                f6[1] = 0xF6;
                f6[2] = 0x0A;
                if !handle.set_feature(&f6) {
                    continue;
                }
                std::thread::sleep(Duration::from_millis(10));
                let mut idq = vec![0u8; flen];
                idq[1] = 0x8F;
                if idq.len() > 8 {
                    idq[8] = 0x70;
                }
                if !handle.set_feature(&idq) {
                    continue;
                }
                let mut model_id = None;
                for _ in 0..5 {
                    std::thread::sleep(Duration::from_millis(100));
                    if read_status().map(|s| s.1).unwrap_or(false) {
                        let mut fc = vec![0u8; flen];
                        fc[1] = 0xFC;
                        if let Some(raw) =
                            feature_exchange(&handle, &fc, 2, 15, |b| b.len() == flen && b[1] == 0x8F)
                        {
                            let id = u32::from_le_bytes([raw[2], raw[3], raw[4], raw[5]]);
                            let valid = if valkyrie {
                                matches!(id, 3116 | 3165 | 3907 | 3997)
                            } else {
                                matches!(id, 1326 | 2382)
                            };
                            if valid {
                                model_id = Some(id);
                            }
                        }
                        break;
                    }
                }
                let id = model_id?;
                let (lvl2, ready2, can2) = read_status()?;
                if ready2 || !can2 || (!valkyrie && lvl1 != lvl2) {
                    continue;
                }
                let model = match id {
                    3116 => "Valkyrie VK99 MAX",
                    3165 => "Valkyrie VK99 Ultra",
                    3907 => "Valkyrie VK99 V2",
                    3997 => "Valkyrie VK99 MAX V2",
                    _ => "Keycool K19",
                };
                BatteryReading::verified(lvl2, false).map(|r| (r, Some(model)))
            }
            Langtu => {
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let mut req = [0u8; 65];
                req[1..6].copy_from_slice(&[0xAA, 0x55, 0xCC, 0x33, 0x0E]);
                let mut found = None;
                for _ in 0..2 {
                    let resp = output_exchange(&handle, &req, 65, 1000, |b| {
                        keyboard_expansion::decode_langtu(b).is_some()
                    })?;
                    found = keyboard_expansion::decode_langtu(&resp);
                }
                found.map(|r| (r, None))
            }
            Pmo | PmoCable => {
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let cable = family == PmoCable;
                let body_size = in_len.saturating_sub(1);
                if body_size != 32 && body_size != 64 {
                    continue;
                }
                let send_cmd = |cmd: u8| -> Option<Vec<u8>> {
                    let mut pkt = vec![0u8; out_len];
                    let len_field: u8 = if cable && cmd != 0x30 {
                        if body_size == 64 { 56 } else { 26 }
                    } else {
                        24
                    };
                    pkt[1] = 0xAA;
                    pkt[2] = cmd;
                    pkt[5] = len_field;
                    let raw = output_exchange(&handle, &pkt, in_len, 1200, |b| {
                        let d = if b.len() == body_size + 1 && b[0] == 0 {
                            &b[1..]
                        } else {
                            b
                        };
                        d.len() == body_size && d[0] == 0xAA && d[1] == cmd
                    })?;
                    let d = if raw.len() == body_size + 1 && raw[0] == 0 {
                        &raw[1..]
                    } else {
                        &raw
                    };
                    if cmd != 0xD0 && (d[2] != 0 || d[3] != 0 || d[7] != 0x55) {
                        return None;
                    }
                    Some(d.to_vec())
                };
                let target_pid = if cable {
                    pid
                } else {
                    let d0 = send_cmd(0xD0)?;
                    if d0[13] != 4 {
                        return None;
                    }
                    let dv = u16::from_le_bytes([d0[9], d0[10]]);
                    let dp = u16::from_le_bytes([d0[11], d0[12]]);
                    if dv != 0x36B0 || keyboard_expansion::pmo_model_name(dp).is_none() {
                        return None;
                    }
                    dp
                };
                // 开启 PMO 会话 0x10 -> 两次读 0x30 -> 结束会话 0x11
                if send_cmd(0x10).is_none() {
                    continue;
                }
                let mut lvl = None;
                for _ in 0..2 {
                    if let Some(b) = send_cmd(0x30) {
                        if b[8] <= 100 && b[9] <= 1 && (!cable || b[8] > 0) {
                            lvl = Some(b[8]);
                            continue;
                        }
                    }
                    lvl = None;
                    break;
                }
                let _ = send_cmd(0x11);
                lvl.and_then(|l| BatteryReading::verified(l, false))
                    .map(|r| (r, keyboard_expansion::pmo_model_name(target_pid)))
            }
        };

        if let Some((reading, model_name)) = reading_and_model {
            let mut out = VendorQueryOutput::from_reading(
                reading,
                HandledBy::KeyboardExpansion,
                format!("键盘扩展协议 ({family:?})"),
                format!("family={family:?}"),
            );
            out.device_name = model_name.map(String::from);
            out.kind_override = Some(DeviceKind::Keyboard);
            out.transport_override = Some(if family == PmoCable { "有线" } else { "2.4G" });
            return Some(out);
        }
    }
    None
}

// ── 数据驱动 180+ 机型扩展外设统一引擎 (AdditionalPeripheralPower) ────────────

static ADD_SEQ: AtomicU8 = AtomicU8::new(1);

fn matches_additional_channel(prof: &AdditionalProfile, c: &HidCollection) -> bool {
    use AddFamily::*;
    if !path_has_mi(&c.path, prof.iface as i32) {
        return false;
    }
    let page = c.caps.usage_page;
    let usage = c.caps.usage;
    let inp = c.caps.input_len as usize;
    let out = c.caps.output_len as usize;
    let feat = c.caps.feature_len as usize;
    let exp_out = if prof.report_len > 0 {
        prof.report_len as usize
    } else {
        prof.family.default_out_len()
    };

    let len_ok = if prof.family.is_feature_only() {
        feat == exp_out
    } else if prof.family == AlienwareBoard {
        inp == exp_out && feat == exp_out
    } else {
        match prof.family {
            CoolerMaster => inp == out && matches!(inp, 33 | 65),
            AeroxMouse => inp == out && matches!(inp, 64 | 65),
            ArctisLegacy => matches!(inp, 8 | 64) && matches!(out, 8 | 64),
            ArctisNine => matches!(inp, 13 | 65) && matches!(out, 13 | 65),
            HyperXFlightPs => inp == 20 && matches!(out, 20 | 52),
            HyperXFlightS => (8..=64).contains(&inp) && (16..=64).contains(&out),
            HechiMouse => matches!(inp, 64 | 128) && (out == inp || (inp == 64 && matches!(out, 128 | 256))),
            _ => inp == exp_out && out == exp_out,
        }
    };
    if !len_ok {
        return false;
    }
    match prof.family {
        Compx => page == 0xFF02 && usage == 2 && feat == 0,
        Cherry | Evision | CherryK63 => page == 0xFF1C && usage == 0x92,
        Sonix | Gsky | RainyV2 | Alumix | Ganss | Urx => page == 0xFF60 && usage == 0x61,
        Kc2 => page == 0xFFC1 && usage == 1 && feat == 0,
        NuPhyIo => page == 1 && usage == 0 && feat == 0,
        Semico | HecateWired => page == 0xFF02 && usage == 2,
        Aula55 | MchoseTurboHeadset | XiberiaActions => page == 0xFF90 && usage == 1,
        Xiberia55 => matches!(page, 0xFF90 | 0xFF82) && usage == 1,
        RazerMediaTek | RazerWiredHeadset => page == 0xFF14 && usage == 1,
        BragiHeadset => page == 0xFF42 && feat == 0,
        G533 | ArctisLegacy => page == 0xFF43 && usage == 0x0202,
        Sinowealth => {
            if prof.vid == 0x258A {
                matches!(page, 0xFFA0 | 0xFFFF)
            } else {
                page == 0xFFFF && usage == 0
            }
        }
        RkMg6 => page == if prof.wired { 0xFFF2 } else { 0xFF00 } && usage == 1,
        CherryM50 | HechiMouse => page == 0xFFA0 && usage == 2,
        CoolerMaster => page == 0xFF0A && feat == 0,
        RazerBoard => page >= 0xFF00 || (page == 1 && usage == 6),
        DareuBoard | DareuMouse => page == 0x000C && usage == 1,
        AlienwareBoard | RogBoard | RogHeadset | ArctisNine | HyperXMouse => {
            page == 0xFF00 && usage == 1
        }
        AjazzBoard | AulaHfdBoard => page == 0xFF68 && usage == 0x61,
        NordicMouse => page == 0xFF0A && usage == 1 && feat == 0,
        VgnHubMouse => page == 0xFF01 && usage == 0x10 && feat == 0,
        AeroxMouse => page == 0xFFC0 && usage == 1 && feat == 0,
        XiaomiGamingMouse => page == 0xFFEF && matches!(usage, 0 | 1),
        HfdDeviceInfo => {
            if prof.pid == 0xFEFC {
                page == 0xFF80 && usage == 1
            } else {
                page == 0xFF60 && usage == 0x61
            }
        }
        RongyuanBoard => page == 0xFFFF && usage == 2,
        CorsairK65 => page == 0xFF42 && usage == 1 && feat == 0,
        HyperXFlight | HyperXFlightPs => page == 0xFF90 && usage == 0x0303,
        HyperXFlightS => page == 0xFF13 && usage == 1,
        Endgame4k => page == 0xFF01 && usage == 2,
        SavageMouse => page == 0xFF02 && usage == 1 && feat == 0,
        VaxeePower => page == 0xFF05 && usage == 1,
    }
}

pub(crate) fn query_additional(
    prof: &'static AdditionalProfile,
    collections: &[HidCollection],
) -> Option<VendorQueryOutput> {
    use AddFamily::*;
    for col in collections {
        if !matches_additional_channel(prof, col) {
            continue;
        }
        let out_len = if prof.family.is_feature_only() {
            col.caps.feature_len as usize
        } else {
            col.caps.output_len as usize
        };
        let in_len = col.caps.input_len as usize;
        let wait_ms = match prof.family {
            Evision | RainyV2 => 1800,
            RogHeadset => 1200,
            _ => 800,
        };

        let mut model_override: Option<&'static str> = Some(prof.model);
        let reading: Option<BatteryReading> = if prof.family.is_feature_only() {
            let Some(handle) = HidHandle::open_rw_sync(&col.path) else {
                continue;
            };
            let delay = match prof.family {
                Endgame4k => 140,
                Sinowealth => 180,
                DareuBoard | DareuMouse => 35,
                _ => 90,
            };
            let attempts = if prof.family == VaxeePower { 6 } else { 3 };
            let poll_feat = |arg: u8| -> Option<Vec<u8>> {
                let req = additional::build_request(prof, out_len, arg);
                feature_exchange(&handle, &req, attempts, delay, |b| {
                    b.len() == out_len && additional::decode(prof, &req, b).is_some()
                })
            };
            match prof.family {
                Endgame4k => {
                    let req_id = additional::build_request(prof, out_len, 0x0E);
                    let id1 = feature_exchange(&handle, &req_id, 3, delay, |b| {
                        additional::endgame_paired_model(b).is_some()
                    })
                    .and_then(|b| additional::endgame_paired_model(&b))?;
                    let _r1 = poll_feat(0xB4)?;
                    let r2_raw = poll_feat(0xB4)?;
                    let id2 = feature_exchange(&handle, &req_id, 3, delay, |b| {
                        additional::endgame_paired_model(b).is_some()
                    })
                    .and_then(|b| additional::endgame_paired_model(&b))?;
                    if id1 != id2 {
                        return None;
                    }
                    model_override = Some(id1);
                    let req_b = additional::build_request(prof, out_len, 0xB4);
                    additional::decode(prof, &req_b, &r2_raw)
                }
                RazerBoard => {
                    let _first = poll_feat(0x80)?;
                    let chg_req = additional::build_request(prof, out_len, 0x84);
                    let chg = feature_exchange(&handle, &chg_req, 3, delay, |b| {
                        b.len() == 91 && b[1] == 2 && b[8] == 0x84 && b[10] <= 1
                    });
                    let second_raw = poll_feat(0x80)?;
                    let req_b = additional::build_request(prof, out_len, 0x80);
                    let mut r = additional::decode(prof, &req_b, &second_raw)?;
                    if let Some(c) = chg {
                        r.charging = c[10] == 1;
                    }
                    Some(r)
                }
                VaxeePower => {
                    let _first = poll_feat(0x0B)?;
                    let chg_req = additional::build_request(prof, out_len, 0x10);
                    let chg = feature_exchange(&handle, &chg_req, 4, delay, |b| {
                        b.len() >= 6 && b[0] == 0x0E && b[1] == 0xA5 && b[2] == 0x10 && b[5] <= 1
                    });
                    let second_raw = poll_feat(0x0B)?;
                    let req_b = additional::build_request(prof, out_len, 0x0B);
                    let mut r = additional::decode(prof, &req_b, &second_raw)?;
                    if let Some(c) = chg {
                        r.charging = c[5] == 1;
                    }
                    Some(r)
                }
                _ => {
                    let req = additional::build_request(prof, out_len, 0);
                    let _r1 = feature_exchange(&handle, &req, attempts, delay, |b| {
                        b.len() == out_len && additional::decode(prof, &req, b).is_some()
                    })?;
                    let r2 = feature_exchange(&handle, &req, attempts, delay, |b| {
                        b.len() == out_len && additional::decode(prof, &req, b).is_some()
                    })?;
                    additional::decode(prof, &req, &r2)
                }
            }
        } else {
            let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                continue;
            };
            let poll_io = |arg: u8| -> Option<BatteryReading> {
                let req = additional::build_request(prof, out_len, arg);
                if prof.family == AlienwareBoard {
                    if !handle.set_feature(&req) {
                        return None;
                    }
                    let resp = wait_report(&handle, in_len, wait_ms, |b| {
                        additional::decode(prof, &req, b).is_some()
                    })?;
                    return additional::decode(prof, &req, &resp);
                }
                let resp = output_exchange(&handle, &req, in_len, wait_ms, |b| {
                    b != req.as_slice() && additional::decode(prof, &req, b).is_some()
                })?;
                additional::decode(prof, &req, &resp)
            };

            match prof.family {
                CherryK63 => {
                    let gate_req = additional::build_request(prof, out_len, 0xAA);
                    let gate = output_exchange(&handle, &gate_req, in_len, wait_ms, |b| {
                        b.len() >= 9 && b[0] == 4 && b[3] == 0xAA && b[7] == 0 && (b[8] == 0 || b[8] == 0xFF)
                    })?;
                    if gate[8] != 0xFF {
                        return None;
                    }
                    let _r1 = poll_io(0x9A)?;
                    poll_io(0x9A)
                }
                Evision => {
                    let s1 = ADD_SEQ.fetch_add(2, Ordering::Relaxed) | 1;
                    let s2 = s1.wrapping_add(1);
                    let _r1 = poll_io(s1)?;
                    poll_io(s2)
                }
                HfdDeviceInfo if prof.vid == 0x05AC => {
                    if poll_io(0x20).is_some() {
                        poll_io(0x20)
                    } else {
                        let _r1 = poll_io(0)?;
                        poll_io(0)
                    }
                }
                ArctisLegacy if prof.variant == 2 => {
                    let conn_req = additional::build_request(prof, out_len, 0x14);
                    let _ok = output_exchange(&handle, &conn_req, in_len, wait_ms, |b| {
                        b.len() >= 3 && b[0] == 6 && b[1] == 0x14 && b[2] == 3
                    })?;
                    let _r1 = poll_io(0)?;
                    poll_io(0)
                }
                RogHeadset if prof.variant != 0x12 => {
                    let _r1 = poll_io(0)?;
                    let chg_req = additional::build_request(prof, out_len, 8);
                    let chg = output_exchange(&handle, &chg_req, in_len, wait_ms, |b| {
                        b.len() >= 7
                            && b[0] == 0xCC
                            && b[1] == 0x12
                            && b[2] == 8
                            && b[5] <= 1
                            && !(b[5] == 0xFF && b[6] == 0xAA)
                    });
                    let mut r2 = poll_io(0)?;
                    if let Some(c) = chg {
                        r2.charging = c[5] == 1;
                    }
                    Some(r2)
                }
                RazerMediaTek => {
                    let _r1 = poll_io(0x21)?;
                    let mut r2 = poll_io(0x21)?;
                    if prof.variant == 0 {
                        let chg_req = additional::build_request(prof, out_len, 0x2A);
                        if let Some(c) = output_exchange(&handle, &chg_req, in_len, wait_ms, |b| {
                            b.len() == 64 && b[0] == 2 && b[10] == 0x2A && b[13] <= 1
                        }) {
                            r2.charging = c[13] == 1;
                        }
                    }
                    Some(r2)
                }
                BragiHeadset => {
                    let _r1 = poll_io(0x0F)?;
                    poll_io(0x0F)
                }
                Ganss | AlienwareBoard | AjazzBoard | RazerWiredHeadset => poll_io(0),
                _ => {
                    let _r1 = poll_io(0)?;
                    poll_io(0)
                }
            }
        };

        if let Some(r) = reading {
            let mut out = VendorQueryOutput::from_reading(
                r,
                HandledBy::AdditionalPeripheral,
                format!("扩展外设表 ({:?})", prof.family),
                format!("vid=0x{:04X} pid=0x{:04X}", prof.vid, prof.pid),
            );
            out.device_name = model_override.map(String::from);
            out.kind_override = Some(prof.family.kind());
            out.transport_override = Some(if prof.wired { "有线" } else { "2.4G" });
            return Some(out);
        }
    }
    None
}
