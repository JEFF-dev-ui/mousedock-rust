use std::time::{Duration, Instant};

use mousedock_core::{BatteryReading, DeviceKind};
use mousedock_protocol::compx;
use mousedock_protocol::f75;
use mousedock_protocol::finalmouse;
use mousedock_protocol::logitech::{
    self, FEATURE_BATTERY_STATUS, FEATURE_DEVICE_NAME, FEATURE_UNIFIED_BATTERY,
};
use mousedock_protocol::razer::{self, RazerReply};
use mousedock_protocol::realtek;
use mousedock_protocol::receiver33;
use mousedock_protocol::rk;
use mousedock_protocol::rog;
use mousedock_protocol::routes::HandledBy;
use mousedock_protocol::standard_hid;
use mousedock_protocol::status_ffff;
use mousedock_protocol::steelseries;
use windows::Win32::Devices::HumanInterfaceDevice::{
    HidD_FreePreparsedData, HidD_GetPreparsedData, HidP_GetUsageValue, HidP_GetValueCaps,
    HidP_Feature, HIDP_VALUE_CAPS, PHIDP_PREPARSED_DATA,
};

use crate::hid_enum::HidCollection;
use crate::hid_io::HidHandle;

pub struct VendorQueryOutput {
    pub reading: Option<BatteryReading>,
    pub device_name: Option<String>,
    pub kind_override: Option<DeviceKind>,
    pub transport_override: Option<&'static str>,
    pub handled_by: HandledBy,
    pub note: String,
    pub diagnostic: String,
}

/// 标准 HID Generic Device Controls (UsagePage 0x06) -> Battery Strength (Usage 0x20) Feature 只读查询。
pub fn try_read_standard_hid(collections: &[HidCollection]) -> Option<BatteryReading> {
    for col in collections {
        if col.caps.feature_len == 0 || col.caps.feature_len > 1024 {
            continue;
        }
        let Some(handle) = HidHandle::open_rw_sync(&col.path) else {
            continue;
        };
        let mut prep = PHIDP_PREPARSED_DATA::default();
        if !unsafe { HidD_GetPreparsedData(handle.raw(), &mut prep).as_bool() } {
            continue;
        }
        let mut count = 64u16;
        let mut vcaps = vec![HIDP_VALUE_CAPS::default(); count as usize];
        let ok = unsafe {
            HidP_GetValueCaps(HidP_Feature, vcaps.as_mut_ptr(), &mut count, prep).is_ok()
        };
        if ok {
            for vc in &vcaps[..count as usize] {
                let usage = unsafe { vc.Anonymous.NotRange.Usage };
                if vc.UsagePage == 0x06 && usage == 0x20 {
                    let mut buf = vec![0u8; col.caps.feature_len as usize];
                    buf[0] = vc.ReportID;
                    if handle.get_feature(&mut buf) {
                        let mut val = 0u32;
                        let got = unsafe {
                            HidP_GetUsageValue(
                                HidP_Feature,
                                0x06,
                                vc.LinkCollection,
                                0x20,
                                &mut val,
                                prep,
                                &buf,
                            )
                            .is_ok()
                        };
                        if got {
                            if let Some(r) = standard_hid::parse_standard_hid_battery(
                                val,
                                vc.LogicalMin,
                                vc.LogicalMax,
                            ) {
                                unsafe {
                                    let _ = HidD_FreePreparsedData(prep);
                                }
                                return Some(r);
                            }
                        }
                    }
                }
            }
        }
        unsafe {
            let _ = HidD_FreePreparsedData(prep);
        }
    }
    None
}

/// 按 VID/PID 分发主流厂商只读电量查询器（优先精确路由再走通用协议）。
pub fn query_vendor(
    vid: u16,
    pid: u16,
    product: &str,
    collections: &[HidCollection],
) -> Option<VendorQueryOutput> {
    if compx::is_vgn_f1_candidate(vid, pid, product) {
        if let Some(out) = query_vgn_f1(collections) {
            return Some(out);
        }
    }
    if f75::is_candidate(vid, pid, product) {
        if let Some(out) = query_f75(collections) {
            return Some(out);
        }
    }
    if rk::is_candidate(vid, pid) {
        if let Some(out) = query_rk_r98(pid, collections) {
            return Some(out);
        }
    }
    if vid == 0x391D && pid == 0x2A05 {
        if let Some(out) = query_status_ffff(collections) {
            return Some(out);
        }
    }
    match vid {
        0x046D => query_logitech_hidpp(collections),
        0x1532 => query_razer(collections),
        0x0B05 => query_rog(collections),
        0x1038 => query_steelseries(collections),
        0x361D => query_finalmouse(collections),
        0x373B | 0x3554 | 0x33E4 => query_compx(collections),
        0x5253 | 0x3837 => query_realtek(vid, collections),
        0x248A | 0x249A => query_receiver33(collections),
        _ => {
            if pid != 0 {
                query_receiver33(collections)
            } else {
                None
            }
        }
    }
}

fn query_logitech_hidpp(collections: &[HidCollection]) -> Option<VendorQueryOutput> {
    let deadline = Instant::now() + Duration::from_millis(2500);
    for col in collections {
        if Instant::now() >= deadline {
            break;
        }
        if col.caps.usage_page != 0xFF00 {
            continue;
        }
        let (use_feature, report_len) = if col.caps.feature_len >= 20 {
            (true, col.caps.feature_len as usize)
        } else if col.caps.output_len >= 20 {
            (
                false,
                col.caps.input_len.max(col.caps.output_len) as usize,
            )
        } else if col.caps.output_len >= 7 {
            (false, col.caps.output_len as usize)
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
            if Instant::now() >= deadline {
                break;
            }
            let dev_name = logi_read_name(&handle, use_feature, report_len, dev_idx);
            for &feat in &[FEATURE_UNIFIED_BATTERY, FEATURE_BATTERY_STATUS] {
                let Some(fi) = logi_get_feature_index(&handle, use_feature, report_len, dev_idx, feat)
                else {
                    continue;
                };
                let func = if feat == FEATURE_UNIFIED_BATTERY { 1 } else { 0 };
                let Some(resp) = logi_call(&handle, use_feature, report_len, dev_idx, fi, func, None)
                else {
                    continue;
                };
                if let Some(reading) = logitech::parse_battery(feat, &resp) {
                    return Some(VendorQueryOutput {
                        reading: Some(reading),
                        device_name: dev_name,
                        kind_override: None,
                        transport_override: None,
                        handled_by: HandledBy::LogitechHidpp,
                        note: "Logitech HID++ 设备电量".into(),
                        diagnostic: format!(
                            "slot=0x{dev_idx:02X} feat=0x{feat:04X} len={report_len} feature={use_feature}"
                        ),
                    });
                }
            }
        }
    }
    None
}

fn logi_send_recv(
    handle: &HidHandle,
    use_feature: bool,
    report_len: usize,
    req: &[u8],
    dev_idx: u8,
    feature_index: u8,
    function: u8,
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
        if logitech::match_response(&resp, dev_idx, feature_index, function).is_some() {
            return Some(resp);
        }
        return None;
    }

    if !handle.write_timeout(req, 250) {
        return None;
    }
    let end = Instant::now() + Duration::from_millis(260);
    let mut loose = None;
    while Instant::now() < end {
        let rem = end.saturating_duration_since(Instant::now()).as_millis() as u32;
        if rem == 0 {
            break;
        }
        let Some(resp) = handle.read_timeout(report_len, rem.min(120)) else {
            continue;
        };
        if let Some(exact) = logitech::match_response(&resp, dev_idx, feature_index, function) {
            if exact {
                return Some(resp);
            }
            if loose.is_none() {
                loose = Some(resp);
            }
        }
    }
    loose
}

fn logi_get_feature_index(
    handle: &HidHandle,
    use_feature: bool,
    report_len: usize,
    dev_idx: u8,
    feature_id: u16,
) -> Option<u8> {
    let req = logitech::build_get_feature_req(report_len, dev_idx, feature_id);
    let resp = logi_send_recv(handle, use_feature, report_len, &req, dev_idx, 0x00, 0x00)?;
    logitech::parse_feature_index(&resp)
}

fn logi_call(
    handle: &HidHandle,
    use_feature: bool,
    report_len: usize,
    dev_idx: u8,
    feature_index: u8,
    function: u8,
    param0: Option<u8>,
) -> Option<Vec<u8>> {
    let req = logitech::build_call_req(report_len, dev_idx, feature_index, function, param0);
    logi_send_recv(
        handle,
        use_feature,
        report_len,
        &req,
        dev_idx,
        feature_index,
        function,
    )
}

fn logi_read_name(
    handle: &HidHandle,
    use_feature: bool,
    report_len: usize,
    dev_idx: u8,
) -> Option<String> {
    let fi = logi_get_feature_index(handle, use_feature, report_len, dev_idx, FEATURE_DEVICE_NAME)?;
    let head = logi_call(handle, use_feature, report_len, dev_idx, fi, 0x00, None)?;
    let total = (*head.get(4)? as usize).min(64);
    if total == 0 {
        return None;
    }
    let mut out = Vec::with_capacity(total);
    let mut offset = 0usize;
    while offset < total {
        let Some(chunk) = logi_call(
            handle,
            use_feature,
            report_len,
            dev_idx,
            fi,
            0x01,
            Some(offset as u8),
        ) else {
            break;
        };
        let avail = chunk.len().saturating_sub(4).min(16).min(total - offset);
        if avail == 0 {
            break;
        }
        out.extend_from_slice(&chunk[4..4 + avail]);
        offset += avail;
    }
    while out.last() == Some(&0) {
        out.pop();
    }
    let s = String::from_utf8_lossy(&out).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn query_razer(collections: &[HidCollection]) -> Option<VendorQueryOutput> {
    for col in collections {
        if col.caps.feature_len as usize != razer::RAZER_FEATURE_LEN {
            continue;
        }
        let Some(handle) = HidHandle::open_rw_sync(&col.path) else {
            continue;
        };
        for tx in 0u8..=30 {
            let req = razer::build_battery_req(tx);
            if !handle.set_feature(&req) {
                break;
            }
            let mut resp = [0u8; razer::RAZER_FEATURE_LEN];
            if !handle.get_feature(&mut resp) {
                continue;
            }
            match razer::parse_battery_resp(&resp) {
                RazerReply::Ready(reading) => {
                    return Some(VendorQueryOutput {
                        reading: Some(reading),
                        device_name: None,
                        kind_override: None,
                        transport_override: None,
                        handled_by: HandledBy::Razer,
                        note: "Razer Feature 0x5B".into(),
                        diagnostic: format!("tx={tx}"),
                    });
                }
                RazerReply::Busy => continue,
                RazerReply::Invalid => break,
            }
        }
    }
    None
}

fn query_rog(collections: &[HidCollection]) -> Option<VendorQueryOutput> {
    for col in collections {
        if col.caps.output_len as usize != rog::ROG_REPORT_LEN {
            continue;
        }
        let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
            continue;
        };
        let in_len = (col.caps.input_len as usize).max(rog::ROG_REPORT_LEN);
        for &head in rog::ROG_HEADS {
            let req = rog::build_query(head);
            if !handle.write_timeout(&req, 300) {
                continue;
            }
            if let Some(resp) = handle.read_timeout(in_len, 600) {
                if let Some(reading) = rog::parse_reply(head, &resp) {
                    return Some(VendorQueryOutput {
                        reading: Some(reading),
                        device_name: None,
                        kind_override: None,
                        transport_override: None,
                        handled_by: HandledBy::Rog,
                        note: "ROG 64B".into(),
                        diagnostic: format!("head_len={}", head.len()),
                    });
                }
            }
        }
    }
    None
}

fn query_steelseries(collections: &[HidCollection]) -> Option<VendorQueryOutput> {
    for col in collections {
        if col.caps.output_len as usize != steelseries::STEELSERIES_REPORT_LEN {
            continue;
        }
        let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
            continue;
        };
        let req = steelseries::build_query();
        if !handle.write_timeout(&req, 300) {
            continue;
        }
        let in_len = (col.caps.input_len as usize).max(steelseries::STEELSERIES_REPORT_LEN);
        if let Some(resp) = handle.read_timeout(in_len, 600) {
            if let Some(reading) = steelseries::parse_reply(&resp) {
                return Some(VendorQueryOutput {
                    reading: Some(reading),
                    device_name: None,
                    kind_override: None,
                    transport_override: None,
                    handled_by: HandledBy::SteelSeries,
                    note: "SteelSeries 0xD2".into(),
                    diagnostic: "ok".into(),
                });
            }
        }
    }
    None
}

fn query_receiver33(collections: &[HidCollection]) -> Option<VendorQueryOutput> {
    for col in collections {
        if col.caps.output_len as usize != receiver33::RECEIVER33_LEN {
            continue;
        }
        let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
            continue;
        };
        let in_len = (col.caps.input_len as usize).max(receiver33::RECEIVER33_LEN);
        let req = receiver33::build_cmd(0x30, 0x00);
        if handle.write_timeout(&req, 400) {
            if let Some(resp) = handle.read_timeout(in_len, 400) {
                if let Some(id) = receiver33::parse_identify(&resp) {
                    return Some(VendorQueryOutput {
                        reading: Some(id.reading),
                        device_name: None,
                        kind_override: None,
                        transport_override: Some("2.4G"),
                        handled_by: HandledBy::Receiver33,
                        note: format!("Receiver33 model={}", id.model),
                        diagnostic: format!("online={}", id.online),
                    });
                }
            }
        }
        // 握手后短时监听主动推送 0xD1
        let _ = handle.write_timeout(&receiver33::build_cmd(0x12, 0x00), 250);
        let _ = handle.write_timeout(&receiver33::build_cmd(0x13, 0x00), 250);
        let end = Instant::now() + Duration::from_millis(350);
        while Instant::now() < end {
            if let Some(push) = handle.read_timeout(in_len, 150) {
                if let Some(reading) = receiver33::parse_push_d1(&push) {
                    return Some(VendorQueryOutput {
                        reading: Some(reading),
                        device_name: None,
                        kind_override: None,
                        transport_override: Some("2.4G"),
                        handled_by: HandledBy::Receiver33,
                        note: "Receiver33 D1 push".into(),
                        diagnostic: "push".into(),
                    });
                }
            }
        }
    }
    None
}

fn query_finalmouse(collections: &[HidCollection]) -> Option<VendorQueryOutput> {
    for col in collections {
        if col.caps.output_len as usize != finalmouse::FINALMOUSE_LEN {
            continue;
        }
        let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
            continue;
        };
        let in_len = (col.caps.input_len as usize).max(finalmouse::FINALMOUSE_LEN);
        for &(tx, rx) in finalmouse::CHANNELS {
            for &cmd in &[38u8, 5u8] {
                let req = finalmouse::build_query(tx, cmd);
                if !handle.write_timeout(&req, 300) {
                    continue;
                }
                if let Some(resp) = handle.read_timeout(in_len, 600) {
                    if let Some(reading) = finalmouse::parse_reply(rx, cmd, &resp) {
                        return Some(VendorQueryOutput {
                            reading: Some(reading),
                            device_name: None,
                            kind_override: Some(DeviceKind::Mouse),
                            transport_override: Some("2.4G"),
                            handled_by: HandledBy::Finalmouse,
                            note: if cmd == 5 {
                                "Finalmouse 电压估算".into()
                            } else {
                                "Finalmouse 百分比".into()
                            },
                            diagnostic: format!("tx=0x{tx:02X} cmd={cmd}"),
                        });
                    }
                }
            }
        }
    }
    None
}

fn query_compx(collections: &[HidCollection]) -> Option<VendorQueryOutput> {
    for col in collections {
        if col.caps.output_len as usize != compx::COMPX_LEN {
            continue;
        }
        let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
            continue;
        };
        let in_len = (col.caps.input_len as usize).max(compx::COMPX_LEN);
        let req = compx::build_battery_req();
        if !handle.write_timeout(&req, 300) {
            continue;
        }
        if let Some(resp) = handle.read_timeout(in_len, 600) {
            if let Some(reading) = compx::parse_battery_resp(&resp) {
                return Some(VendorQueryOutput {
                    reading: Some(reading),
                    device_name: None,
                    kind_override: None,
                    transport_override: Some("2.4G"),
                    handled_by: HandledBy::Compx,
                    note: "COMPX 17B".into(),
                    diagnostic: "ok".into(),
                });
            }
        }
    }
    None
}

fn query_vgn_f1(collections: &[HidCollection]) -> Option<VendorQueryOutput> {
    for col in collections {
        if col.caps.usage_page != 0xFF02
            || col.caps.usage != 2
            || col.caps.input_len as usize != compx::COMPX_LEN
            || col.caps.output_len as usize != compx::COMPX_LEN
            || col.caps.feature_len != 0
        {
            continue;
        }
        let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
            continue;
        };
        let mut model: Option<String> = None;
        let id_req = compx::build_vgn_f1_identity_req([0x4D, 0x44, 0x20, 0x01]);
        if handle.write_timeout(&id_req, 300) {
            if let Some(id_resp) = handle.read_timeout(compx::COMPX_LEN, 400) {
                if let Some(m) = compx::vgn_f1_model_from_identity(&id_resp) {
                    model = Some(m.to_string());
                }
            }
        }
        let bat_req = compx::build_battery_req();
        if handle.write_timeout(&bat_req, 300) {
            if let Some(resp) = handle.read_timeout(compx::COMPX_LEN, 600) {
                if let Some(reading) = compx::parse_battery_resp(&resp) {
                    return Some(VendorQueryOutput {
                        reading: Some(reading),
                        device_name: model,
                        kind_override: Some(DeviceKind::Mouse),
                        transport_override: Some("2.4G"),
                        handled_by: HandledBy::VgnF1,
                        note: "VGN F1 17B".into(),
                        diagnostic: "ok".into(),
                    });
                }
            }
        }
    }
    None
}

fn query_f75(collections: &[HidCollection]) -> Option<VendorQueryOutput> {
    let deadline = Instant::now() + Duration::from_millis(2500);
    for col in collections {
        if col.caps.usage_page != 0xFF02
            || col.caps.usage != 2
            || col.caps.input_len as usize != f75::F75_LEN
            || col.caps.output_len as usize != f75::F75_LEN
            || col.caps.feature_len != 0
        {
            continue;
        }
        let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
            continue;
        };
        // 身份确认（键盘唤醒初期可能需要多次重试）
        let id_req = f75::build_req(5);
        let mut confirmed = false;
        for _ in 0..6 {
            if Instant::now() >= deadline {
                break;
            }
            if !handle.write_timeout(&id_req, 200) {
                break;
            }
            if let Some(reply) = handle.read_timeout(f75::F75_LEN, 220) {
                if f75::is_valid_identity(&reply) {
                    confirmed = true;
                    break;
                }
            }
        }
        if !confirmed {
            continue;
        }
        let bat_req = f75::build_req(74);
        for _ in 0..4 {
            if Instant::now() >= deadline {
                break;
            }
            if !handle.write_timeout(&bat_req, 200) {
                break;
            }
            if let Some(reply) = handle.read_timeout(f75::F75_LEN, 400) {
                if let Some(reading) = f75::parse_battery(&reply) {
                    return Some(VendorQueryOutput {
                        reading: Some(reading),
                        device_name: Some("AULA F75".into()),
                        kind_override: Some(DeviceKind::Keyboard),
                        transport_override: Some("2.4G"),
                        handled_by: HandledBy::AulaF75,
                        note: "AULA F75 Report13".into(),
                        diagnostic: "identity=0300000000CD".into(),
                    });
                }
            }
        }
    }
    None
}

fn query_realtek(vid: u16, collections: &[HidCollection]) -> Option<VendorQueryOutput> {
    for col in collections {
        if col.caps.usage_page != 0xFF01 && col.caps.usage_page != 0xFF00 {
            continue;
        }
        let flen = col.caps.feature_len as usize;
        if !(21..=1024).contains(&flen) {
            continue;
        }
        let Some(handle) = HidHandle::open_rw_sync(&col.path) else {
            continue;
        };
        for req_base in [realtek::build_read_06_req(), realtek::build_mchose_legacy_req()] {
            let mut req = vec![0u8; flen];
            req[..realtek::REALTEK_REQ_LEN].copy_from_slice(&req_base);
            if !handle.set_feature(&req) {
                continue;
            }
            for _ in 0..3 {
                std::thread::sleep(Duration::from_millis(70));
                let mut resp = vec![0u8; flen];
                resp[0] = req[0];
                if !handle.get_feature(&mut resp) {
                    continue;
                }
                if let Some(reading) = realtek::parse_battery(&resp, vid) {
                    return Some(VendorQueryOutput {
                        reading: Some(reading),
                        device_name: None,
                        kind_override: None,
                        transport_override: Some("2.4G"),
                        handled_by: HandledBy::RealTek,
                        note: "RealTek / MCHOSE Feature".into(),
                        diagnostic: format!("cmd=0x{:02X} stale={}", req[1], reading.stale),
                    });
                }
            }
        }
    }
    None
}

fn rk_exchange(handle: &HidHandle, cmd: u8, deadline: Instant) -> Option<Vec<u8>> {
    let req = rk::build_query(cmd);
    if !handle.write_timeout(&req, 220) {
        return None;
    }
    for _ in 0..8 {
        if Instant::now() >= deadline {
            break;
        }
        let reply = handle.read_timeout(rk::REPORT_LEN, 280)?;
        if reply.len() == rk::REPORT_LEN && reply[0] == rk::REPORT_ID && reply[1] == cmd {
            return Some(reply);
        }
    }
    None
}

fn query_rk_r98(pid: u16, collections: &[HidCollection]) -> Option<VendorQueryOutput> {
    let deadline = Instant::now() + Duration::from_millis(2400);
    for col in collections {
        if !rk::is_supported_interface(
            col.caps.usage_page,
            col.caps.usage,
            col.caps.input_len,
            col.caps.output_len,
        ) {
            continue;
        }
        let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
            continue;
        };

        // 1) 查连接状态（接收器离线时直接响应 0，不误报）
        let mut connected = None;
        for _ in 0..3 {
            if Instant::now() >= deadline {
                break;
            }
            if let Some(reply) = rk_exchange(&handle, rk::CMD_CONNECTION, deadline) {
                if let Some(c) = rk::parse_connection(&reply) {
                    connected = Some(c);
                    break;
                }
            }
        }
        if connected != Some(true) {
            continue;
        }

        // 2) 严格校验 RK R98Pro V2 身份（避免共用 258A:01BB PID 误判别家键盘）
        let mut id_ok = false;
        for _ in 0..3 {
            if Instant::now() >= deadline {
                break;
            }
            if let Some(reply) = rk_exchange(&handle, rk::CMD_IDENTITY, deadline) {
                if rk::is_r98_identity(&reply) {
                    id_ok = true;
                    break;
                }
            }
        }
        if !id_ok {
            continue;
        }

        // 3) 读电量与充电状态
        for _ in 0..3 {
            if Instant::now() >= deadline {
                break;
            }
            if let Some(reply) = rk_exchange(&handle, rk::CMD_BATTERY, deadline) {
                if let Some(reading) = rk::parse_battery(&reply) {
                    return Some(VendorQueryOutput {
                        reading: Some(reading),
                        device_name: Some("RK R98Pro V2".into()),
                        kind_override: Some(DeviceKind::Keyboard),
                        transport_override: Some(if pid == 0x0233 { "有线" } else { "2.4G" }),
                        handled_by: HandledBy::RkKeyboard,
                        note: "RK 官方协议电量".into(),
                        diagnostic: format!(
                            "identity=0A0000000046 level={} charging={}",
                            reading.level, reading.charging
                        ),
                    });
                }
            }
        }
    }
    None
}

fn query_status_ffff(collections: &[HidCollection]) -> Option<VendorQueryOutput> {
    for col in collections {
        if col.caps.usage_page != 0xFFFF || col.caps.usage != 0x0002 {
            continue;
        }
        let flen = col.caps.feature_len as usize;
        if !(8..=1024).contains(&flen) {
            continue;
        }
        let Some(handle) = HidHandle::open_rw_sync(&col.path) else {
            continue;
        };
        for attempt in 0..3 {
            let mut buf = vec![0u8; flen];
            if handle.get_feature(&mut buf) {
                if let Some(reading) = status_ffff::parse_status_ffff(&buf) {
                    return Some(VendorQueryOutput {
                        reading: Some(reading),
                        device_name: None,
                        kind_override: None,
                        transport_override: Some("2.4G"),
                        handled_by: HandledBy::StatusFfff,
                        note: "0xFFFF 只读状态".into(),
                        diagnostic: "ok".into(),
                    });
                }
            }
            if attempt < 2 {
                std::thread::sleep(Duration::from_millis(60));
            }
        }
    }
    None
}
