use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

use mousedock_core::{BatteryReading, DeviceKind};
use mousedock_protocol::additional;
use mousedock_protocol::compx;
use mousedock_protocol::controllers::{self, ControllerFamily};
use mousedock_protocol::f75;
use mousedock_protocol::finalmouse;
use mousedock_protocol::gpw;
use mousedock_protocol::headset_expansion;
use mousedock_protocol::headsets::{self, CorsairDecodeResult, HyperXFamily};
use mousedock_protocol::inphic;
use mousedock_protocol::keyboard_expansion;
use mousedock_protocol::logitech::{
    self, FEATURE_BATTERY_STATUS, FEATURE_DEVICE_NAME, FEATURE_UNIFIED_BATTERY,
};
use mousedock_protocol::mchose_kb;
use mousedock_protocol::mouse_expansion;
use mousedock_protocol::rapoo;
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
use crate::readers_expansion;

pub struct VendorQueryOutput {
    pub reading: Option<BatteryReading>,
    pub battery_band: Option<&'static str>,
    pub charging_override: bool,
    pub device_name: Option<String>,
    pub kind_override: Option<DeviceKind>,
    pub transport_override: Option<&'static str>,
    pub handled_by: HandledBy,
    pub note: String,
    pub diagnostic: String,
}

impl VendorQueryOutput {
    pub(crate) fn from_reading(
        reading: BatteryReading,
        handled_by: HandledBy,
        note: impl Into<String>,
        diagnostic: impl Into<String>,
    ) -> Self {
        Self {
            reading: Some(reading),
            battery_band: None,
            charging_override: reading.charging,
            device_name: None,
            kind_override: None,
            transport_override: None,
            handled_by,
            note: note.into(),
            diagnostic: diagnostic.into(),
        }
    }
}

static K87_SEQ: AtomicU8 = AtomicU8::new(1);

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

/// 带协议命中提示的快速查询入口：
/// 若上次已记录该物理实例的成功读取器，先直达对应读取器加速启动与重连；
/// 若未命中（例如固件变更或换配对）再无缝回退完整路由链。
pub fn query_vendor_with_hint(
    vid: u16,
    pid: u16,
    product: &str,
    collections: &[HidCollection],
    hint_reader: Option<&str>,
) -> Option<VendorQueryOutput> {
    if let Some(hint) = hint_reader.and_then(HandledBy::from_hint) {
        let fast = match hint {
            HandledBy::LogitechHidpp => query_logitech_hidpp(collections),
            HandledBy::Razer => query_razer(collections),
            HandledBy::Rog => query_rog(collections),
            HandledBy::SteelSeries => query_steelseries(collections),
            HandledBy::Finalmouse => query_finalmouse(collections),
            HandledBy::VgnF1 => query_vgn_f1(collections),
            HandledBy::AulaF75 => query_f75(collections),
            HandledBy::RkKeyboard => query_rk_r98(pid, collections),
            HandledBy::MchoseK87 => query_mchose_k87(collections),
            HandledBy::RapooStatus => rapoo::find_profile(vid, pid)
                .and_then(|p| query_rapoo_status(p, product, collections)),
            HandledBy::HyperXHeadset => headsets::find_hyperx(vid, pid)
                .and_then(|(f, m)| query_hyperx_headset(f, m, collections)),
            HandledBy::CorsairHeadset => headsets::find_corsair(vid, pid)
                .and_then(|p| query_corsair_headset(p, collections)),
            HandledBy::SteelSeriesHeadset => headset_expansion::find_arctis(vid, pid)
                .and_then(|p| readers_expansion::query_arctis_headset(p, collections)),
            HandledBy::HeadsetExpansion => {
                headset_expansion::find_extra_headset(vid, pid, product)
                    .and_then(|(f, m)| readers_expansion::query_extra_headset(f, m, pid, collections))
            }
            HandledBy::KeyboardExpansion => keyboard_expansion::find_family(vid, pid, product)
                .and_then(|f| readers_expansion::query_keyboard_expansion(f, vid, pid, collections)),
            HandledBy::ControllerHid => controllers::find_family(vid, pid)
                .and_then(|(f, m)| query_controller_hid(f, m, pid, collections)),
            HandledBy::Inphic => readers_expansion::query_inphic(vid, pid, collections),
            HandledBy::MouseExpansion => mouse_expansion::find_family(vid, pid, product).and_then(
                |f| readers_expansion::query_mouse_expansion(f, vid, pid, product, collections),
            ),
            HandledBy::AdditionalPeripheral => additional::find_profile(vid, pid, product)
                .and_then(|p| readers_expansion::query_additional(p, collections)),
            HandledBy::Compx => query_compx(collections),
            HandledBy::RealTek => query_realtek(vid, collections),
            HandledBy::StatusFfff => query_status_ffff(collections),
            HandledBy::Receiver33 => query_receiver33(collections),
            _ => None,
        };
        if fast.is_some() {
            return fast;
        }
    }
    query_vendor(vid, pid, product, collections)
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
    if mchose_kb::is_supported_device(vid, pid, product) {
        if let Some(out) = query_mchose_k87(collections) {
            return Some(out);
        }
    }
    if let Some(profile) = rapoo::find_profile(vid, pid) {
        if let Some(out) = query_rapoo_status(profile, product, collections) {
            return Some(out);
        }
    }
    if let Some((fam, model)) = headsets::find_hyperx(vid, pid) {
        if let Some(out) = query_hyperx_headset(fam, model, collections) {
            return Some(out);
        }
    }
    if let Some(profile) = headsets::find_corsair(vid, pid) {
        if let Some(out) = query_corsair_headset(profile, collections) {
            return Some(out);
        }
    }
    if let Some(profile) = headset_expansion::find_arctis(vid, pid) {
        if let Some(out) = readers_expansion::query_arctis_headset(profile, collections) {
            return Some(out);
        }
    }
    if let Some((fam, model)) = headset_expansion::find_extra_headset(vid, pid, product) {
        if let Some(out) = readers_expansion::query_extra_headset(fam, model, pid, collections) {
            return Some(out);
        }
    }
    if let Some(kb_fam) = keyboard_expansion::find_family(vid, pid, product) {
        if let Some(out) = readers_expansion::query_keyboard_expansion(kb_fam, vid, pid, collections) {
            return Some(out);
        }
    }
    if let Some((fam, model)) = controllers::find_family(vid, pid) {
        if let Some(out) = query_controller_hid(fam, model, pid, collections) {
            return Some(out);
        }
    }
    if vid == 0x391D && pid == 0x2A05 {
        if let Some(out) = query_status_ffff(collections) {
            return Some(out);
        }
    }
    if let Some(fam) = mouse_expansion::find_family(vid, pid, product) {
        if let Some(out) =
            readers_expansion::query_mouse_expansion(fam, vid, pid, product, collections)
        {
            return Some(out);
        }
    }
    if inphic::is_device(vid, pid, product) {
        if let Some(out) = readers_expansion::query_inphic(vid, pid, collections) {
            return Some(out);
        }
    }
    if let Some(prof) = additional::find_profile(vid, pid, product) {
        if let Some(out) = readers_expansion::query_additional(prof, collections) {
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
                    let mut out = VendorQueryOutput::from_reading(
                        reading,
                        HandledBy::LogitechHidpp,
                        "Logitech HID++ 设备电量",
                        format!(
                            "slot=0x{dev_idx:02X} feat=0x{feat:04X} len={report_len} feature={use_feature}"
                        ),
                    );
                    out.device_name = dev_name;
                    return Some(out);
                }
            }

            // 仅当实时设备名确认为初代 GPW 时，才允许回退使用 0x1001 官方电池电压模型
            if dev_name
                .as_deref()
                .map(gpw::is_original_gpw_name)
                .unwrap_or(false)
            {
                if let Some(fi) = logi_get_feature_index(
                    &handle,
                    use_feature,
                    report_len,
                    dev_idx,
                    gpw::FEATURE_BATTERY_VOLTAGE,
                ) {
                    if let (Some(r1), Some(r2)) = (
                        logi_call(&handle, use_feature, report_len, dev_idx, fi, 0, None),
                        logi_call(&handle, use_feature, report_len, dev_idx, fi, 0, None),
                    ) {
                        if gpw::parse_gpw_voltage_frame(&r1).is_some() {
                            if let Some(reading) = gpw::parse_gpw_voltage_frame(&r2) {
                                let mut out = VendorQueryOutput::from_reading(
                                    reading,
                                    HandledBy::LogitechHidpp,
                                    "一代 GPW 官方电池模型估算",
                                    format!("slot=0x{dev_idx:02X} feat=0x1001"),
                                );
                                out.device_name = dev_name;
                                return Some(out);
                            }
                        }
                    }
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
                    return Some(VendorQueryOutput::from_reading(
                        reading,
                        HandledBy::Razer,
                        "Razer Feature 0x5B",
                        format!("tx={tx}"),
                    ));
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
                    return Some(VendorQueryOutput::from_reading(
                        reading,
                        HandledBy::Rog,
                        "ROG 64B",
                        format!("head_len={}", head.len()),
                    ));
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
                return Some(VendorQueryOutput::from_reading(
                    reading,
                    HandledBy::SteelSeries,
                    "SteelSeries 0xD2",
                    "ok",
                ));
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
                    let mut out = VendorQueryOutput::from_reading(
                        id.reading,
                        HandledBy::Receiver33,
                        format!("Receiver33 model={}", id.model),
                        format!("online={}", id.online),
                    );
                    out.transport_override = Some("2.4G");
                    return Some(out);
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
                    let mut out = VendorQueryOutput::from_reading(
                        reading,
                        HandledBy::Receiver33,
                        "Receiver33 D1 push",
                        "push",
                    );
                    out.transport_override = Some("2.4G");
                    return Some(out);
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
                        let mut out = VendorQueryOutput::from_reading(
                            reading,
                            HandledBy::Finalmouse,
                            if cmd == 5 {
                                "Finalmouse 电压估算"
                            } else {
                                "Finalmouse 百分比"
                            },
                            format!("tx=0x{tx:02X} cmd={cmd}"),
                        );
                        out.kind_override = Some(DeviceKind::Mouse);
                        out.transport_override = Some("2.4G");
                        return Some(out);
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
                let mut out = VendorQueryOutput::from_reading(
                    reading,
                    HandledBy::Compx,
                    "COMPX 17B",
                    "ok",
                );
                out.transport_override = Some("2.4G");
                return Some(out);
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
                    let mut out = VendorQueryOutput::from_reading(
                        reading,
                        HandledBy::VgnF1,
                        "VGN F1 17B",
                        "ok",
                    );
                    out.device_name = model;
                    out.kind_override = Some(DeviceKind::Mouse);
                    out.transport_override = Some("2.4G");
                    return Some(out);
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
                    let mut out = VendorQueryOutput::from_reading(
                        reading,
                        HandledBy::AulaF75,
                        "AULA F75 Report13",
                        "identity=0300000000CD",
                    );
                    out.device_name = Some("AULA F75".into());
                    out.kind_override = Some(DeviceKind::Keyboard);
                    out.transport_override = Some("2.4G");
                    return Some(out);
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
                    let mut out = VendorQueryOutput::from_reading(
                        reading,
                        HandledBy::RealTek,
                        "RealTek / MCHOSE Feature",
                        format!("cmd=0x{:02X} stale={}", req[1], reading.stale),
                    );
                    out.transport_override = Some("2.4G");
                    return Some(out);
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
                    let mut out = VendorQueryOutput::from_reading(
                        reading,
                        HandledBy::RkKeyboard,
                        "RK 官方协议电量",
                        format!(
                            "identity=0A0000000046 level={} charging={}",
                            reading.level, reading.charging
                        ),
                    );
                    out.device_name = Some("RK R98Pro V2".into());
                    out.kind_override = Some(DeviceKind::Keyboard);
                    out.transport_override = Some(if pid == 0x0233 { "有线" } else { "2.4G" });
                    return Some(out);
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
                    let mut out = VendorQueryOutput::from_reading(
                        reading,
                        HandledBy::StatusFfff,
                        "0xFFFF 只读状态",
                        "ok",
                    );
                    out.transport_override = Some("2.4G");
                    return Some(out);
                }
            }
            if attempt < 2 {
                std::thread::sleep(Duration::from_millis(60));
            }
        }
    }
    None
}

pub(crate) fn drain_input(handle: &HidHandle, len: usize) {
    for _ in 0..6 {
        if handle.read_timeout(len, 15).is_none() {
            break;
        }
    }
}

pub(crate) fn wait_report(
    handle: &HidHandle,
    len: usize,
    timeout_ms: u64,
    mut pred: impl FnMut(&[u8]) -> bool,
) -> Option<Vec<u8>> {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    while Instant::now() < deadline {
        let rem = deadline
            .saturating_duration_since(Instant::now())
            .as_millis() as u32;
        if rem == 0 {
            break;
        }
        let Some(buf) = handle.read_timeout(len, rem.min(180)) else {
            continue;
        };
        if pred(&buf) {
            return Some(buf);
        }
    }
    None
}

fn is_bt_hid_path(path: &str) -> bool {
    let up = path.to_ascii_uppercase();
    up.contains("BTHENUM") || up.contains("BTHLE") || up.contains("00001124")
}

fn query_mchose_k87(collections: &[HidCollection]) -> Option<VendorQueryOutput> {
    let deadline = Instant::now() + Duration::from_millis(2000);
    for col in collections {
        if !mchose_kb::is_supported_interface(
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
        for _ in 0..3 {
            if Instant::now() >= deadline {
                break;
            }
            drain_input(&handle, mchose_kb::REPORT_LEN);
            let seq = K87_SEQ.fetch_add(1, Ordering::Relaxed);
            let req = mchose_kb::build_battery_query(seq);
            if !handle.write_timeout(&req, 250) {
                continue;
            }
            if let Some(reply) = wait_report(&handle, mchose_kb::REPORT_LEN, 550, |b| {
                mchose_kb::parse_battery_response(b, seq).is_some()
            }) {
                if let Some(reading) = mchose_kb::parse_battery_response(&reply, seq) {
                    let mut out = VendorQueryOutput::from_reading(
                        reading,
                        HandledBy::MchoseK87,
                        "MCHOSE K87 V3 QHW 0x4D",
                        format!("seq=0x{seq:02X}"),
                    );
                    out.device_name = Some("MCHOSE K87 V3".into());
                    out.kind_override = Some(DeviceKind::Keyboard);
                    out.transport_override = Some("2.4G");
                    return Some(out);
                }
            }
        }
    }
    None
}

fn query_rapoo_status(
    profile: rapoo::RapooStatusProfile,
    product: &str,
    collections: &[HidCollection],
) -> Option<VendorQueryOutput> {
    let len = profile.report_len() as usize;
    for col in collections {
        if !rapoo::matches_collection(
            profile,
            product,
            col.caps.usage_page,
            col.caps.usage,
            col.caps.input_len,
            col.caps.output_len,
            col.caps.feature_len,
        ) {
            continue;
        }
        // 纯被动监听，严禁向雷柏接口发送写命令
        let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
            continue;
        };
        if let Some(raw) = wait_report(&handle, len, 1800, |b| rapoo::decode(profile, b).is_some())
        {
            if let Some(reading) = rapoo::decode(profile, &raw) {
                let mut out = VendorQueryOutput::from_reading(
                    reading,
                    HandledBy::RapooStatus,
                    format!("雷柏被动状态帧 0x{:02X}", profile.report_id()),
                    format!("pid=0x{:04X}", profile.pid),
                );
                out.device_name = Some(profile.model.into());
                out.kind_override = Some(DeviceKind::Mouse);
                out.transport_override = Some("2.4G");
                return Some(out);
            }
        }
    }
    None
}

fn query_hyperx_headset(
    family: HyperXFamily,
    model: &'static str,
    collections: &[HidCollection],
) -> Option<VendorQueryOutput> {
    for col in collections {
        if col.caps.usage_page < 0xFF00 {
            continue;
        }
        let in_len = col.caps.input_len as usize;
        let out_len = col.caps.output_len as usize;
        let feat_len = col.caps.feature_len as usize;

        let reading = match family {
            HyperXFamily::Cloud3 => {
                let use_output = (62..=64).contains(&out_len);
                let use_feature = !use_output && (62..=64).contains(&feat_len);
                if (!use_output && !use_feature) || !(5..=64).contains(&in_len) {
                    continue;
                }
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let mut req = vec![0u8; if use_output { out_len } else { feat_len }];
                req[0] = 0x66;
                req[1] = 0x89;

                let read_once = || -> Option<BatteryReading> {
                    drain_input(&handle, in_len);
                    let ok = if use_output {
                        handle.write_timeout(&req, 300)
                    } else {
                        handle.set_feature(&req)
                    };
                    if !ok {
                        return None;
                    }
                    std::thread::sleep(Duration::from_millis(90));
                    let resp = wait_report(&handle, in_len, 1100, |b| {
                        headsets::parse_hyperx_cloud3(b).is_some()
                    })?;
                    headsets::parse_hyperx_cloud3(&resp)
                };

                let _first = read_once()?;
                let mut second = read_once()?;
                if use_output {
                    let mut chg_req = vec![0u8; out_len];
                    chg_req[0] = 0x66;
                    chg_req[1] = 0x8A;
                    drain_input(&handle, in_len);
                    if handle.write_timeout(&chg_req, 300) {
                        if let Some(resp) = wait_report(&handle, in_len, 550, |b| {
                            b.len() == in_len && b.len() >= 3 && b[0] == 0x66 && b[1] == 0x8A
                        }) {
                            second.charging = resp[2] == 1;
                        }
                    }
                }
                Some(second)
            }
            HyperXFamily::Cloud2 | HyperXFamily::Stinger2 => {
                if in_len != 20 || out_len != 20 {
                    continue;
                }
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let query_cmd = |cmd: u8, timeout: u64| -> Option<Vec<u8>> {
                    drain_input(&handle, in_len);
                    let mut req = [0u8; 20];
                    req[0] = 0x06;
                    req[1] = 0xFF;
                    req[2] = 0xBB;
                    req[3] = cmd;
                    if !handle.write_timeout(&req, 300) {
                        return None;
                    }
                    std::thread::sleep(Duration::from_millis(90));
                    wait_report(&handle, in_len, timeout, |b| {
                        b.len() == 20
                            && b[0] == 0x06
                            && b[1] == 0xFF
                            && b[2] == 0xBB
                            && b[3] == cmd
                    })
                };
                if family == HyperXFamily::Stinger2 {
                    let link = query_cmd(1, 900)?;
                    if link[4] != 1 {
                        continue;
                    }
                }
                let _r1 = headsets::parse_hyperx_cloud2(&query_cmd(2, 1000)?)?;
                let mut r2 = headsets::parse_hyperx_cloud2(&query_cmd(2, 1000)?)?;
                if let Some(chg) = query_cmd(3, 600) {
                    r2.charging = chg[4] == 1;
                }
                Some(r2)
            }
            HyperXFamily::Alpha => {
                if in_len < 4 || out_len < 4 || out_len > 64 {
                    continue;
                }
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let query_alpha = |cmd: u8, reject_echo: bool, timeout: u64| -> Option<u8> {
                    let mut req = vec![0u8; out_len];
                    req[0] = 0x21;
                    req[1] = 0xBB;
                    req[2] = cmd;
                    drain_input(&handle, in_len);
                    if !handle.write_timeout(&req, 300) {
                        return None;
                    }
                    let resp = wait_report(&handle, in_len, timeout, |b| {
                        b.len() == in_len
                            && b.len() >= 4
                            && b[0] == 0x21
                            && b[1] == 0xBB
                            && b[2] == cmd
                            && (!reject_echo || b != req.as_slice())
                    })?;
                    Some(resp[3])
                };
                let link = query_alpha(3, false, 900)?;
                if link != 0 && link != 2 {
                    continue;
                }
                let first = query_alpha(0x0B, true, 1000)?;
                if first > 100 {
                    continue;
                }
                let level = query_alpha(0x0B, true, 1000)?;
                if level > 100 {
                    continue;
                }
                let charging = query_alpha(0x0C, false, 600) == Some(1);
                BatteryReading::verified(level, charging)
            }
            HyperXFamily::Universal => {
                if in_len != 64 || out_len != 64 {
                    continue;
                }
                let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
                    continue;
                };
                let exchange = |rep: u8, cmd: u8| -> Option<Vec<u8>> {
                    let mut req = [0u8; 64];
                    req[0] = rep;
                    req[1] = cmd;
                    drain_input(&handle, 64);
                    if !handle.write_timeout(&req, 300) {
                        return None;
                    }
                    wait_report(&handle, 64, 1000, |b| {
                        b.len() == 64 && b[0] == rep.wrapping_add(1) && b[1] == cmd
                    })
                };
                let link = exchange(0x52, 0x01)?;
                if link[2] != 1 {
                    continue;
                }
                let _r1 = headsets::parse_hyperx_universal(&exchange(0x50, 0x02)?)?;
                headsets::parse_hyperx_universal(&exchange(0x50, 0x02)?)
            }
        };

        if let Some(reading) = reading {
            let mut out = VendorQueryOutput::from_reading(
                reading,
                HandledBy::HyperXHeadset,
                format!("HyperX 无线耳机 ({family:?})"),
                format!("up=0x{:04X}", col.caps.usage_page),
            );
            out.device_name = Some(model.into());
            out.kind_override = Some(DeviceKind::Headset);
            out.transport_override = Some("2.4G");
            return Some(out);
        }
    }
    None
}

fn query_corsair_headset(
    profile: headsets::CorsairHeadsetProfile,
    collections: &[HidCollection],
) -> Option<VendorQueryOutput> {
    for col in collections {
        if col.caps.usage_page != 0xFFC5
            || col.caps.usage != 1
            || !(5..=64).contains(&col.caps.input_len)
            || !(2..=64).contains(&col.caps.output_len)
        {
            continue;
        }
        let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
            continue;
        };
        let req = headsets::build_corsair_status_request(col.caps.output_len as usize);
        drain_input(&handle, col.caps.input_len as usize);
        if !handle.write_timeout(&req, 300) {
            continue;
        }
        let mut parsed = None;
        let _ = wait_report(&handle, col.caps.input_len as usize, 1100, |b| {
            if let Some(res) = headsets::parse_corsair_status(profile, b) {
                parsed = Some(res);
                true
            } else {
                false
            }
        });
        match parsed {
            Some(CorsairDecodeResult::Reading(reading)) => {
                let mut out = VendorQueryOutput::from_reading(
                    reading,
                    HandledBy::CorsairHeadset,
                    "Corsair 接收器状态 0x64",
                    "ok",
                );
                out.device_name = Some(profile.model.into());
                out.kind_override = Some(DeviceKind::Headset);
                out.transport_override = Some("2.4G");
                return Some(out);
            }
            Some(CorsairDecodeResult::Offline) => return None,
            None => continue,
        }
    }
    None
}

fn query_controller_hid(
    family: ControllerFamily,
    model: &'static str,
    pid: u16,
    collections: &[HidCollection],
) -> Option<VendorQueryOutput> {
    for col in collections {
        let bt = is_bt_hid_path(&col.path);
        let in_len = col.caps.input_len as usize;
        let ch_ok = match family {
            ControllerFamily::SonyDs4 | ControllerFamily::SonyDs5 | ControllerFamily::Nintendo => {
                col.caps.usage_page == 0x0001
                    && (col.caps.usage == 0x0004 || col.caps.usage == 0x0005)
            }
            ControllerFamily::EightBitDo => {
                col.caps.usage_page == 0x0001
                    && (col.caps.usage == 0x0004 || col.caps.usage == 0x0005)
                    && (15..=512).contains(&col.caps.input_len)
            }
            ControllerFamily::FlydigiVader5 => {
                col.caps.usage_page == 0xFFA0
                    && col.caps.usage == 1
                    && (32..=65).contains(&col.caps.input_len)
                    && (32..=65).contains(&col.caps.output_len)
            }
            ControllerFamily::FlydigiApex5 => {
                readers_expansion::path_has_mi(&col.path, 2)
                    && col.caps.usage_page == 0xFFA0
                    && col.caps.usage == 1
                    && col.caps.input_len == 32
                    && col.caps.output_len == 32
            }
            ControllerFamily::Leadjoy => {
                readers_expansion::path_has_mi(&col.path, 4)
                    && col.caps.usage_page == 0xFF80
                    && col.caps.usage == 1
                    && col.caps.input_len == 65
                    && col.caps.output_len == 65
            }
            ControllerFamily::BeitongKp70 => {
                readers_expansion::path_has_mi(&col.path, 1)
                    && col.caps.usage_page == 0x00FF
                    && col.caps.usage == 3
                    && col.caps.input_len == 64
                    && col.caps.output_len == 64
                    && col.caps.feature_len == 0
            }
        };
        if !ch_ok {
            continue;
        }
        let Some(handle) = HidHandle::open_rw_overlapped(&col.path) else {
            continue;
        };

        let decoded = match family {
            ControllerFamily::SonyDs4 | ControllerFamily::SonyDs5 => {
                let dual_sense = family == ControllerFamily::SonyDs5;
                let expected_len = if bt { 78 } else { 64 };
                if in_len < expected_len {
                    continue;
                }
                let is_adapter = pid == 0x0BA0;
                // 蓝牙 DS4/DS5 需要先触发一次 Feature 读取才能切出完整 78 字节报告
                if bt && col.caps.feature_len > 0 {
                    let mut feat = vec![0u8; col.caps.feature_len as usize];
                    feat[0] = if dual_sense { 0x05 } else { 0x02 };
                    let _ = handle.get_feature(&mut feat);
                }
                let mut found = None;
                let _ = wait_report(&handle, in_len, 900, |b| {
                    let slice = if b.len() >= expected_len {
                        &b[..expected_len]
                    } else {
                        b
                    };
                    if let Some(out) =
                        controllers::decode_sony(slice, dual_sense, bt, is_adapter, model)
                    {
                        found = Some(out);
                        true
                    } else {
                        false
                    }
                });
                found
            }
            ControllerFamily::Nintendo => {
                if !bt || in_len < 49 {
                    continue;
                }
                if col.caps.output_len >= 49 {
                    let req = controllers::build_nintendo_device_info_request();
                    let mut pkt = vec![0u8; col.caps.output_len as usize];
                    pkt[..49].copy_from_slice(&req);
                    let _ = handle.write_timeout(&pkt, 200);
                }
                let mut found = None;
                let _ = wait_report(&handle, in_len, 900, |b| {
                    let slice = if b.len() >= 49 { &b[..49] } else { b };
                    if let Some(out) = controllers::decode_nintendo(slice, bt, model) {
                        found = Some(out);
                        true
                    } else {
                        false
                    }
                });
                found
            }
            ControllerFamily::EightBitDo => {
                let mut found = None;
                let _ = wait_report(&handle, in_len, 900, |b| {
                    if let Some(out) = controllers::decode_eightbitdo(b, bt, model) {
                        found = Some(out);
                        true
                    } else {
                        false
                    }
                });
                found
            }
            ControllerFamily::FlydigiVader5 | ControllerFamily::FlydigiApex5 => {
                let apex = family == ControllerFamily::FlydigiApex5;
                let Some(req) =
                    controllers::build_flydigi_request(col.caps.output_len as usize, apex)
                else {
                    continue;
                };
                let mut found = None;
                for _ in 0..2 {
                    let mut got = None;
                    if let Some(resp) = readers_expansion::output_exchange(
                        &handle,
                        &req,
                        in_len,
                        1000,
                        |b| controllers::decode_flydigi(b, apex, model).is_some(),
                    ) {
                        got = controllers::decode_flydigi(&resp, apex, model);
                    }
                    found = got;
                    if found.is_none() {
                        break;
                    }
                }
                found
            }
            ControllerFamily::Leadjoy => {
                let req = controllers::build_leadjoy_request();
                let mut found = None;
                for _ in 0..2 {
                    let mut got = None;
                    if let Some(resp) = readers_expansion::output_exchange(
                        &handle,
                        &req,
                        in_len,
                        1000,
                        |b| controllers::decode_leadjoy(b, model).is_some(),
                    ) {
                        got = controllers::decode_leadjoy(&resp, model);
                    }
                    found = got;
                    if found.is_none() {
                        break;
                    }
                }
                found
            }
            ControllerFamily::BeitongKp70 => {
                let req = controllers::build_beitong_kp70_request();
                let mut found = None;
                for _ in 0..2 {
                    let mut got = None;
                    if let Some(resp) = readers_expansion::output_exchange(
                        &handle,
                        &req,
                        64,
                        800,
                        |b| controllers::decode_beitong_kp70(b, model).is_some(),
                    ) {
                        got = controllers::decode_beitong_kp70(&resp, model);
                    }
                    found = got;
                    if found.is_none() {
                        break;
                    }
                }
                found
            }
        };

        if let Some(ctrl) = decoded {
            let transport = if bt {
                "蓝牙"
            } else if matches!(
                family,
                ControllerFamily::FlydigiVader5
                    | ControllerFamily::FlydigiApex5
                    | ControllerFamily::Leadjoy
                    | ControllerFamily::BeitongKp70
            ) {
                "2.4G"
            } else {
                "有线"
            };
            return Some(VendorQueryOutput {
                reading: ctrl.reading,
                battery_band: ctrl.band_label,
                charging_override: ctrl.charging,
                device_name: Some(ctrl.model_name.into()),
                kind_override: Some(DeviceKind::Controller),
                transport_override: Some(transport),
                handled_by: HandledBy::ControllerHid,
                note: if ctrl.band_label.is_some() {
                    "手柄原生 HID 档位".into()
                } else {
                    "手柄原生 HID 电量".into()
                },
                diagnostic: format!("family={family:?} bt={bt}"),
            });
        }
    }
    None
}
