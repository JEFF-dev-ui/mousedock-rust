use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use mousedock_protocol::dpi::{self, LOGI_FEATURE_ADJUSTABLE_DPI};
use mousedock_protocol::logitech::{self, FEATURE_DEVICE_NAME};

use crate::hid_enum::{enumerate_hid_collections, HidCollection};
use crate::hid_io::HidHandle;
use crate::readers::{drain_input, wait_report};
use crate::readers_expansion::{feature_exchange, output_exchange};

#[derive(Debug, Clone)]
pub struct DpiSnapshot {
    pub device_name: String,
    pub vid: u16,
    pub pid: u16,
    pub protocol: &'static str,
    pub current_dpi: u16,
    pub min_dpi: u16,
    pub max_dpi: u16,
    pub step: u16,
    pub stages: Vec<u16>,
    pub active_stage: Option<usize>,
    pub writable: bool,
}

/// 扫描当前在线且支持 DPI 读写的无线/有线鼠标。
pub fn scan_dpi_devices() -> Vec<DpiSnapshot> {
    let cols = enumerate_hid_collections();
    let mut grouped: BTreeMap<(u16, u16), Vec<HidCollection>> = BTreeMap::new();
    for c in cols {
        grouped.entry((c.vid, c.pid)).or_default().push(c);
    }

    let mut out = Vec::new();
    for ((vid, pid), list) in grouped {
        let product = list
            .iter()
            .find(|c| !c.product.is_empty())
            .map(|c| c.product.clone())
            .unwrap_or_else(|| format!("{vid:04X}:{pid:04X}"));
        let snap = match vid {
            0x046D => read_logi_dpi(vid, pid, &product, &list),
            0x1532 => read_razer_dpi(vid, pid, &product, &list),
            0x3554 | 0x373B | 0x391D | 0x3710 => read_compx_dpi(vid, pid, &product, &list),
            _ => None,
        };
        if let Some(s) = snap {
            out.push(s);
        }
    }
    out
}

/// 设置指定鼠标（或首个支持 DPI 写入的鼠标）的目标 DPI，返回写入后回读确认的实际 DPI 值。
pub fn set_mouse_dpi(
    target_vid: Option<u16>,
    target_pid: Option<u16>,
    dpi: u16,
) -> Result<(String, u16), String> {
    if !(100..=35000).contains(&dpi) {
        return Err(format!("目标 DPI {dpi} 超出安全范围 (100–35000)"));
    }
    let cols = enumerate_hid_collections();
    let mut grouped: BTreeMap<(u16, u16), Vec<HidCollection>> = BTreeMap::new();
    for c in cols {
        if let Some(tv) = target_vid {
            if c.vid != tv {
                continue;
            }
        }
        if let Some(tp) = target_pid {
            if c.pid != tp {
                continue;
            }
        }
        grouped.entry((c.vid, c.pid)).or_default().push(c);
    }

    for ((vid, pid), list) in grouped {
        let product = list
            .iter()
            .find(|c| !c.product.is_empty())
            .map(|c| c.product.clone())
            .unwrap_or_else(|| format!("{vid:04X}:{pid:04X}"));
        match vid {
            0x046D => {
                if let Some((name, actual)) = write_logi_dpi(&product, &list, dpi) {
                    return Ok((name, actual));
                }
            }
            0x1532 => {
                if let Some(actual) = write_razer_dpi(&list, dpi) {
                    return Ok((product, actual));
                }
            }
            0x3554 | 0x373B | 0x391D | 0x3710 => {
                if let Some(actual) = switch_compx_stage_by_dpi(&list, dpi) {
                    return Ok((product, actual));
                }
            }
            _ => {}
        }
    }
    Err("未发现支持当前 DPI 设置的在线鼠标（请先唤醒鼠标或关闭厂商驱动后重试）".into())
}

// ── Logitech HID++ 0x2201 Adjustable DPI ─────────────────────────────────────

fn logi_send_recv(
    handle: &HidHandle,
    use_feature: bool,
    report_len: usize,
    req: &[u8],
    dev_idx: u8,
    fi: u8,
    func: u8,
) -> Option<Vec<u8>> {
    if use_feature {
        if !handle.set_feature(req) {
            return None;
        }
        let mut resp = vec![0u8; report_len];
        resp[0] = req[0];
        if !handle.get_feature(&mut resp) {
            return None;
        }
        return logitech::match_response(&resp, dev_idx, fi, func).map(|_| resp);
    }
    drain_input(handle, report_len);
    if !handle.write_timeout(req, 250) {
        return None;
    }
    wait_report(handle, report_len, 350, |r| {
        logitech::match_response(r, dev_idx, fi, func).is_some()
    })
}

fn logi_find_dpi_channel(
    collections: &[HidCollection],
) -> Option<(HidHandle, bool, usize, u8, u8, Option<String>)> {
    let deadline = Instant::now() + Duration::from_millis(1600);
    for col in collections {
        if Instant::now() >= deadline || col.caps.usage_page != 0xFF00 {
            continue;
        }
        let (use_feature, report_len) = if col.caps.feature_len >= 20 {
            (true, col.caps.feature_len as usize)
        } else if col.caps.output_len >= 20 {
            (false, col.caps.input_len.max(col.caps.output_len) as usize)
        } else {
            continue;
        };
        let Some(handle) = (if use_feature {
            HidHandle::open_rw_sync(&col.path)
        } else {
            HidHandle::open_rw_overlapped(&col.path)
        }) else {
            continue;
        };
        for &dev_idx in &[0x01u8, 0x02, 0xFF] {
            let req = logitech::build_get_feature_req(
                report_len,
                dev_idx,
                LOGI_FEATURE_ADJUSTABLE_DPI,
            );
            let Some(resp) = logi_send_recv(&handle, use_feature, report_len, &req, dev_idx, 0, 0)
            else {
                continue;
            };
            let Some(fi) = logitech::parse_feature_index(&resp) else {
                continue;
            };
            // 顺带尝试读设备真名
            let name_req = logitech::build_get_feature_req(report_len, dev_idx, FEATURE_DEVICE_NAME);
            let mut dev_name = None;
            if let Some(nr) =
                logi_send_recv(&handle, use_feature, report_len, &name_req, dev_idx, 0, 0)
            {
                if let Some(nfi) = logitech::parse_feature_index(&nr) {
                    let hreq = logitech::build_call_req(report_len, dev_idx, nfi, 0, None);
                    if let Some(hresp) =
                        logi_send_recv(&handle, use_feature, report_len, &hreq, dev_idx, nfi, 0)
                    {
                        let total = (*hresp.get(4).unwrap_or(&0) as usize).min(48);
                        if total > 0 {
                            let mut bytes = Vec::with_capacity(total);
                            let mut off = 0usize;
                            while off < total {
                                let creq = logitech::build_call_req(
                                    report_len,
                                    dev_idx,
                                    nfi,
                                    1,
                                    Some(off as u8),
                                );
                                let Some(ch) = logi_send_recv(
                                    &handle,
                                    use_feature,
                                    report_len,
                                    &creq,
                                    dev_idx,
                                    nfi,
                                    1,
                                ) else {
                                    break;
                                };
                                let avail = ch.len().saturating_sub(4).min(16).min(total - off);
                                if avail == 0 {
                                    break;
                                }
                                bytes.extend_from_slice(&ch[4..4 + avail]);
                                off += avail;
                            }
                            while bytes.last() == Some(&0) {
                                bytes.pop();
                            }
                            let s = String::from_utf8_lossy(&bytes).trim().to_string();
                            if !s.is_empty() {
                                dev_name = Some(s);
                            }
                        }
                    }
                }
            }
            return Some((handle, use_feature, report_len, dev_idx, fi, dev_name));
        }
    }
    None
}

fn read_logi_dpi(
    vid: u16,
    pid: u16,
    product: &str,
    collections: &[HidCollection],
) -> Option<DpiSnapshot> {
    let (handle, use_feature, report_len, dev_idx, fi, dev_name) =
        logi_find_dpi_channel(collections)?;
    let list_req = logitech::build_call_req(report_len, dev_idx, fi, 1, Some(0));
    let range = logi_send_recv(&handle, use_feature, report_len, &list_req, dev_idx, fi, 1)
        .and_then(|r| dpi::parse_logi_dpi_list(&r));

    let cur_req = logitech::build_call_req(report_len, dev_idx, fi, 2, Some(0));
    let (current_dpi, _) =
        logi_send_recv(&handle, use_feature, report_len, &cur_req, dev_idx, fi, 2)
            .and_then(|r| dpi::parse_logi_current_dpi(&r))?;

    let (min_dpi, max_dpi, step, stages) = if let Some(r) = range {
        let presets = if r.discrete.len() >= 3 {
            r.discrete
        } else {
            vec![400, 800, 1200, 1600, 3200]
                .into_iter()
                .filter(|&v| v >= r.min_dpi && v <= r.max_dpi)
                .collect()
        };
        (r.min_dpi, r.max_dpi, r.step, presets)
    } else {
        (200, 12000, 50, vec![400, 800, 1200, 1600, 3200])
    };
    let active_stage = stages.iter().position(|&v| v == current_dpi);
    Some(DpiSnapshot {
        device_name: dev_name.unwrap_or_else(|| product.to_string()),
        vid,
        pid,
        protocol: "Logitech HID++ 0x2201",
        current_dpi,
        min_dpi,
        max_dpi,
        step,
        stages,
        active_stage,
        writable: true,
    })
}

fn write_logi_dpi(product: &str, collections: &[HidCollection], dpi: u16) -> Option<(String, u16)> {
    let (handle, use_feature, report_len, dev_idx, fi, dev_name) =
        logi_find_dpi_channel(collections)?;
    let set_req = dpi::build_logi_set_dpi_req(report_len, dev_idx, fi, dpi);
    let _ = logi_send_recv(&handle, use_feature, report_len, &set_req, dev_idx, fi, 3)?;
    let cur_req = logitech::build_call_req(report_len, dev_idx, fi, 2, Some(0));
    let (actual, _) = logi_send_recv(&handle, use_feature, report_len, &cur_req, dev_idx, fi, 2)
        .and_then(|r| dpi::parse_logi_current_dpi(&r))?;
    Some((dev_name.unwrap_or_else(|| product.to_string()), actual))
}

// ── Razer 91B Feature DPI ────────────────────────────────────────────────────

fn read_razer_dpi(
    vid: u16,
    pid: u16,
    product: &str,
    collections: &[HidCollection],
) -> Option<DpiSnapshot> {
    for col in collections {
        if col.caps.feature_len != 91 {
            continue;
        }
        let Some(handle) = HidHandle::open_rw_sync(&col.path) else {
            continue;
        };
        for &tx in &[0x1Fu8, 0xFF, 0x3F] {
            let req = dpi::build_razer_get_dpi_req(tx);
            if let Some(resp) = feature_exchange(&handle, &req, 4, 40, |b| {
                dpi::parse_razer_dpi_reply(b, 0x85).is_some()
            }) {
                if let Some((x, _)) = dpi::parse_razer_dpi_reply(&resp, 0x85) {
                    let stages = vec![400, 800, 1200, 1600, 3200];
                    let active_stage = stages.iter().position(|&v| v == x);
                    return Some(DpiSnapshot {
                        device_name: product.to_string(),
                        vid,
                        pid,
                        protocol: "Razer Feature 0x85",
                        current_dpi: x,
                        min_dpi: 100,
                        max_dpi: 30000,
                        step: 50,
                        stages,
                        active_stage,
                        writable: true,
                    });
                }
            }
        }
    }
    None
}

fn write_razer_dpi(collections: &[HidCollection], dpi: u16) -> Option<u16> {
    for col in collections {
        if col.caps.feature_len != 91 {
            continue;
        }
        let Some(handle) = HidHandle::open_rw_sync(&col.path) else {
            continue;
        };
        for &tx in &[0x1Fu8, 0xFF, 0x3F] {
            let req = dpi::build_razer_set_dpi_req(tx, dpi, dpi);
            if let Some(resp) = feature_exchange(&handle, &req, 4, 40, |b| {
                dpi::parse_razer_dpi_reply(b, 0x05).is_some()
            }) {
                if let Some((x, _)) = dpi::parse_razer_dpi_reply(&resp, 0x05) {
                    return Some(x);
                }
            }
        }
    }
    None
}

// ── COMPX 17B DPI 读/切档 ───────────────────────────────────────────────────

fn compx_read_mem(handle: &HidHandle, addr: u16, count: u8) -> Option<Vec<u8>> {
    let req = dpi::build_compx_mem_read(addr, count);
    let resp = output_exchange(handle, &req, 17, 600, |b| {
        b.len() == 17
            && b[0] == 8
            && b[1] == 8
            && b[2] == 0
            && b[3] == req[3]
            && b[4] == req[4]
            && b[5] == count
            && b.iter().fold(0u8, |a, &x| a.wrapping_add(x)) == 85
    })?;
    Some(resp[6..6 + count as usize].to_vec())
}

fn read_compx_dpi(
    vid: u16,
    pid: u16,
    product: &str,
    collections: &[HidCollection],
) -> Option<DpiSnapshot> {
    for col in collections {
        if col.caps.usage_page != 0xFF02
            || col.caps.usage != 2
            || col.caps.input_len != 17
            || col.caps.output_len != 17
        {
            continue;
        }
        let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
            continue;
        };
        let meta = compx_read_mem(&handle, 2, 4)?;
        let count = meta[0] as usize;
        let active = meta[2] as usize;
        if !(1..=8).contains(&count) || active >= count {
            continue;
        }
        let mut stages = Vec::with_capacity(count);
        for idx in 0..count {
            let slot = compx_read_mem(&handle, 12 + (idx as u16) * 4, 4)?;
            let val = dpi::parse_compx_step50_stage(&slot)?;
            stages.push(val);
        }
        let current_dpi = stages[active];
        return Some(DpiSnapshot {
            device_name: product.to_string(),
            vid,
            pid,
            protocol: "COMPX 17B",
            current_dpi,
            min_dpi: 100,
            max_dpi: 30000,
            step: 50,
            stages,
            active_stage: Some(active),
            writable: true,
        });
    }
    None
}

fn switch_compx_stage_by_dpi(collections: &[HidCollection], target_dpi: u16) -> Option<u16> {
    let snap = read_compx_dpi(0, 0, "", collections)?;
    let (best_idx, &best_dpi) = snap
        .stages
        .iter()
        .enumerate()
        .min_by_key(|(_, &v)| v.abs_diff(target_dpi))?;
    for col in collections {
        if col.caps.usage_page != 0xFF02
            || col.caps.usage != 2
            || col.caps.input_len != 17
            || col.caps.output_len != 17
        {
            continue;
        }
        let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
            continue;
        };
        let pair = [best_idx as u8, 85u8.wrapping_sub(best_idx as u8)];
        let req = dpi::build_compx_mem_write(4, &pair)?;
        let _ = output_exchange(&handle, &req, 17, 600, |b| {
            b.len() == 17 && b[0] == 8 && b[1] == 7 && b[2] == 0 && b[6..8] == pair
        })?;
        return Some(best_dpi);
    }
    None
}
