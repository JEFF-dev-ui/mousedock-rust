use mousedock_core::BatteryReading;

/// 英菲克（Inphic）无线鼠标全系协议：
/// - `0x1D57:FA60/FA65`（Split Receiver：UsagePage 0x0B Feature 唤醒 + UsagePage 0x0A 被动状态帧）
/// - `0x248A/0x249A:5C2E/5D2E/5E2E/5C2F`（Legacy 33B 0x10 + 主动推送 0x40/0x41 + SC525 0x0E 0x20 兜底）
/// 对应原版 `VendorProtocol.Inphic.cs`，保留防 AJAZZ AJ159 / DELUX 撞号逻辑。
pub const VID_PRIMARY: u16 = 0x248A;
pub const VID_ALT: u16 = 0x249A;
pub const VID_HUB: u16 = 0x1D57;
pub const PID_RECEIVER: u16 = 0x5C2F;

pub const WAKE_FRAME: [u8; 10] = [0x0C, 0x0A, 0x01, 0xFE, 0x01, 0xFE, 0x00, 0x00, 0x00, 0x00];

/// 网页驱动 mouseNum 白名单，压低 0x40/0x41 撞到无关报告的概率。
const MODEL_IDS: &[u8] = &[
    1, 6, 7, 16, 48, 61, 65, 66, 67, 77, 78, 85, 113, 114, 115, 116, 133, 144, 146, 147, 149, 152,
    153, 177, 188, 190, 195, 201,
];

pub fn is_split_receiver(vid: u16, pid: u16) -> bool {
    vid == VID_HUB && matches!(pid, 0xFA60 | 0xFA65)
}

pub fn is_device(vid: u16, pid: u16, product: &str) -> bool {
    let vid_pid_ok = match vid {
        VID_HUB => matches!(pid, 0xFA60 | 0xFA65),
        VID_PRIMARY | VID_ALT => matches!(pid, 0x5C2E | 0x5D2E | 0x5E2E | PID_RECEIVER),
        _ => false,
    };
    if !vid_pid_ok {
        return false;
    }
    let up = product.to_ascii_uppercase();
    if vid == VID_HUB && pid == 0xFA65 && (up.contains("DELUX") || product.contains("多彩")) {
        return false;
    }
    if pid == PID_RECEIVER && up.contains("AJ159") {
        return false;
    }
    true
}

pub fn is_split_input(usage_page: u16, usage: u16, input_len: u16) -> bool {
    usage_page == 0x000A && usage == 0 && input_len == 5
}

pub fn is_split_feature(usage_page: u16, usage: u16, feature_len: u16) -> bool {
    usage_page == 0x000B && usage == 0 && feature_len as usize >= WAKE_FRAME.len()
}

pub fn build_wake_request(feature_len: usize) -> Vec<u8> {
    let mut buf = vec![0u8; feature_len.max(WAKE_FRAME.len())];
    buf[..WAKE_FRAME.len()].copy_from_slice(&WAKE_FRAME);
    buf
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InphicLegacyResult {
    pub reading: BatteryReading,
    pub model_code: String,
}

/// 解析官方旧版 33B 0x10 协议响应。
pub fn parse_legacy(report: &[u8]) -> Option<InphicLegacyResult> {
    let at = if report.len() > 1 && report[0] == 0 && report[1] == 0x10 {
        1
    } else {
        0
    };
    if report.len() < at + 15
        || report[at] != 0x10
        || report[at + 1] != 0
        || report[at + 2] != 1
        || report[at + 12] > 1
        || report[at + 13] > 100
        || report[at + 14] != 1
    {
        return None;
    }
    let id = &report[at + 4..at + 8];
    if !looks_like_model_code(id) {
        return None;
    }
    let code = std::str::from_utf8(id).ok()?.to_string();
    // 排除 Valkyrie Get10 协议的型号前缀
    if code.starts_with("VK") {
        return None;
    }
    let reading = BatteryReading::verified(report[at + 13], report[at + 12] == 1)?;
    Some(InphicLegacyResult {
        reading,
        model_code: code,
    })
}

fn looks_like_model_code(bytes: &[u8]) -> bool {
    if bytes.len() != 4 || !bytes[0].is_ascii_uppercase() {
        return false;
    }
    bytes[1..4]
        .iter()
        .all(|&b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

/// 解析接收器主动推送的 0x40 / 0x41 电量状态帧（兼容有/无 Report ID）。
pub fn parse_status(report: &[u8]) -> Option<(BatteryReading, u8)> {
    if report.len() < 4 {
        return None;
    }
    for i in 1..report.len().saturating_sub(2) {
        if report[i] != 0x40 && report[i] != 0x41 {
            continue;
        }
        let model = report[i - 1];
        if !MODEL_IDS.contains(&model) {
            continue;
        }
        let status = report[i + 1];
        let pct = report[i + 2];
        match status {
            1 if pct <= 100 => return Some((BatteryReading::verified(pct, false)?, model)),
            2 => return Some((BatteryReading::verified(100, false)?, model)),
            3 if pct <= 100 => return Some((BatteryReading::verified(pct, true)?, model)),
            _ => {}
        }
    }
    None
}

/// 解析 SC525 兜底帧 `0x0E 0x20`（返回 `Some(reading)`，休眠返回 `None`）。
pub fn parse_sc525(report: &[u8]) -> Option<BatteryReading> {
    if report.len() < 10 || report[0] != 0x0E || report[1] != 0x20 {
        return None;
    }
    let sleeping = (report[9] & 0x80) == 0;
    if sleeping {
        return None;
    }
    let pct = report[8] & 0x7F;
    let charging = (report[8] & 0x80) != 0;
    BatteryReading::verified(pct, charging)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_inphic_status_legacy_and_collision_guards() {
        assert!(is_device(VID_HUB, 0xFA60, "Wireless Receiver"));
        assert!(!is_device(VID_HUB, 0xFA65, "DELUX M800 Pro"));
        assert!(!is_device(VID_PRIMARY, PID_RECEIVER, "AJAZZ AJ159 Pro"));

        // 主动上报帧（带 Report ID=0x03，机型=149 IN9 Pro，充电 68%）
        let (r, m) = parse_status(&[0x03, 149, 0x40, 3, 68]).unwrap();
        assert_eq!(m, 149);
        assert_eq!(r.level, 68);
        assert!(r.charging);

        // Legacy 0x10 帧（型号 J315，85%）
        let mut leg = [0u8; 33];
        leg[1] = 0x10;
        leg[3] = 1;
        leg[5..9].copy_from_slice(b"J315");
        leg[13] = 0;
        leg[14] = 85;
        leg[15] = 1;
        let out = parse_legacy(&leg).unwrap();
        assert_eq!(out.model_code, "J315");
        assert_eq!(out.reading.level, 85);
    }
}
