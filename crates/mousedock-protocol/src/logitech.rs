use mousedock_core::BatteryReading;

pub const REPORT_SHORT: u8 = 0x10;
pub const REPORT_LONG: u8 = 0x11;
pub const SW_ID: u8 = 0x0F;

pub const FEATURE_DEVICE_NAME: u16 = 0x0005;
pub const FEATURE_BATTERY_STATUS: u16 = 0x1000;
pub const FEATURE_BATTERY_VOLTAGE: u16 = 0x1001;
pub const FEATURE_UNIFIED_BATTERY: u16 = 0x1004;

/// 构造 IRoot getFeature 请求帧（用于查询 feature_id 对应的索引）。
pub fn build_get_feature_req(report_len: usize, device_index: u8, feature_id: u16) -> Vec<u8> {
    let len = report_len.max(7);
    let mut req = vec![0u8; len];
    req[0] = if len >= 20 { REPORT_LONG } else { REPORT_SHORT };
    req[1] = device_index;
    req[2] = 0x00; // IRoot
    req[3] = SW_ID; // function 0 | swId
    req[4] = (feature_id >> 8) as u8;
    req[5] = (feature_id & 0xFF) as u8;
    req
}

/// 构造普通 HID++ feature 函数调用帧。
pub fn build_call_req(
    report_len: usize,
    device_index: u8,
    feature_index: u8,
    function: u8,
    param0: Option<u8>,
) -> Vec<u8> {
    let len = report_len.max(7);
    let mut req = vec![0u8; len];
    req[0] = if len >= 20 { REPORT_LONG } else { REPORT_SHORT };
    req[1] = device_index;
    req[2] = feature_index;
    req[3] = ((function & 0x0F) << 4) | SW_ID;
    if let Some(p0) = param0 {
        req[4] = p0;
    }
    req
}

/// 校验 HID++ 响应帧是否匹配 `(device_index, feature_index, function)`。
/// 返回 `Some(true)` 表示精确回显 `SW_ID`，`Some(false)` 表示宽松匹配（部分接收器不回显 swId）。
pub fn match_response(
    report: &[u8],
    device_index: u8,
    feature_index: u8,
    function: u8,
) -> Option<bool> {
    if report.len() < 7 {
        return None;
    }
    if report[0] != REPORT_LONG && report[0] != REPORT_SHORT {
        return None;
    }
    if report[1] != device_index || report[2] != feature_index {
        return None;
    }
    let fn_id = (report[3] >> 4) & 0x0F;
    if fn_id != (function & 0x0F) {
        return None;
    }
    Some((report[3] & 0x0F) == SW_ID)
}

/// 解析 IRoot getFeature 响应，0x00 或 0xFF 表示设备不支持该特性。
pub fn parse_feature_index(report: &[u8]) -> Option<u8> {
    if report.len() < 5 {
        return None;
    }
    let idx = report[4];
    if idx == 0x00 || idx == 0xFF {
        None
    } else {
        Some(idx)
    }
}

/// 解析 HID++ 电量响应（支持 0x1004 Unified Battery 与 0x1000 Battery Status）。
///
/// 严守原版规则（参见 LogitechHidpp.cs TryParseBattery）：
/// - `r[4] > 100 || r[6] > 7` 一律拒绝
/// - `r[4] == 0` 且 (`feature == 0x1000 || r[5] != 0`) 一律拒绝（避免把未知 0 误报成 0%）
/// - `charging = r[6] == 1 || r[6] == 2`
pub fn parse_battery(feature: u16, report: &[u8]) -> Option<BatteryReading> {
    if report.len() < 7 || (report[0] != REPORT_LONG && report[0] != REPORT_SHORT) {
        return None;
    }
    if feature == FEATURE_UNIFIED_BATTERY || feature == FEATURE_BATTERY_STATUS {
        let pct = report[4];
        let next_or_level = report[5];
        let status = report[6];
        if pct > 100 || status > 7 {
            return None;
        }
        if pct == 0 && (feature == FEATURE_BATTERY_STATUS || next_or_level != 0) {
            return None;
        }
        let charging = status == 1 || status == 2;
        return BatteryReading::verified(pct, charging);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_unified_battery_1004() {
        let frame = [0x11, 0x01, 0x07, 0x1F, 82, 0x00, 0x01];
        let reading = parse_battery(FEATURE_UNIFIED_BATTERY, &frame).unwrap();
        assert_eq!(reading.level, 82);
        assert!(reading.charging);
    }

    #[test]
    fn rejects_unknown_zero_in_1000_and_invalid_status() {
        let unknown_1000 = [0x10, 0x01, 0x05, 0x0F, 0, 0, 0];
        assert!(parse_battery(FEATURE_BATTERY_STATUS, &unknown_1000).is_none());

        let bad_status = [0x11, 0x01, 0x07, 0x1F, 50, 0, 8];
        assert!(parse_battery(FEATURE_UNIFIED_BATTERY, &bad_status).is_none());

        let out_of_range = [0x11, 0x01, 0x07, 0x1F, 105, 0, 0];
        assert!(parse_battery(FEATURE_UNIFIED_BATTERY, &out_of_range).is_none());
    }

    #[test]
    fn matches_exact_and_loose_sw_id() {
        let exact = [0x11, 0x01, 0x07, 0x1F, 0, 0, 0];
        assert_eq!(match_response(&exact, 0x01, 0x07, 0x01), Some(true));

        let loose = [0x11, 0x01, 0x07, 0x10, 0, 0, 0];
        assert_eq!(match_response(&loose, 0x01, 0x07, 0x01), Some(false));

        let wrong_fn = [0x11, 0x01, 0x07, 0x2F, 0, 0, 0];
        assert_eq!(match_response(&wrong_fn, 0x01, 0x07, 0x01), None);
    }
}
