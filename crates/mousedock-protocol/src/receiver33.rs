use mousedock_core::BatteryReading;

pub const RECEIVER33_LEN: usize = 33;

pub fn build_cmd(cmd: u8, sub: u8) -> [u8; RECEIVER33_LEN] {
    let mut frame = [0u8; RECEIVER33_LEN];
    frame[0] = 0x00;
    frame[1] = cmd;
    frame[2] = sub;
    frame[3] = 0x01;
    frame
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentifyResult {
    pub model: String,
    pub reading: BatteryReading,
    pub online: bool,
}

/// 解析公版 33 字节接收器 Identify (`0x30`) 响应（参见 VendorProtocol.cs TryParseIdentifyBattery）。
pub fn parse_identify(report: &[u8]) -> Option<IdentifyResult> {
    let at = if report.len() > 1 && report[0] == 0x00 && report[1] == 0x30 {
        1
    } else {
        0
    };
    if report.len() < at + 15 {
        return None;
    }
    if report[at] != 0x30 || report[at + 1] != 0x00 || report[at + 2] != 0x01 {
        return None;
    }
    let charge_byte = report[at + 12];
    let level_byte = report[at + 13];
    let online_byte = report[at + 14];
    if charge_byte > 1 || level_byte > 100 || online_byte > 1 {
        return None;
    }
    let model_bytes = &report[at + 4..at + 8];
    if model_bytes.iter().all(|&b| b == 0) {
        return None;
    }
    let model = String::from_utf8_lossy(model_bytes)
        .trim_matches(|c: char| c == '\0' || c == ' ')
        .to_string();
    let online = online_byte != 0;
    let charging = online && charge_byte == 1;
    let reading = BatteryReading {
        level: level_byte,
        charging,
        stale: !online,
        estimated: false,
    };
    Some(IdentifyResult {
        model,
        reading,
        online,
    })
}

/// 解析公版 33 字节主动推送帧 `0xD1`。
pub fn parse_push_d1(report: &[u8]) -> Option<BatteryReading> {
    let at = if report.len() > 32 && report[0] == 0x00 {
        1
    } else {
        0
    };
    if report.len() <= at + 3 || report[at] != 0xD1 {
        return None;
    }
    let pct = report[at + 2];
    if (1..=100).contains(&pct) {
        BatteryReading::verified(pct, false)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_real_m137_identify_frame_with_report_id() {
        let mut frame = [0u8; 33];
        frame[0] = 0x00;
        frame[1] = 0x30;
        frame[2] = 0x00;
        frame[3] = 0x01;
        frame[4] = 0x0B;
        frame[5..9].copy_from_slice(b"M137");
        frame[13] = 0x00; // charge
        frame[14] = 0x41; // 65%
        frame[15] = 0x01; // online
        let res = parse_identify(&frame).unwrap();
        assert_eq!(res.model, "M137");
        assert_eq!(res.reading.level, 65);
        assert!(!res.reading.charging);
        assert!(res.online);
    }

    #[test]
    fn rejects_empty_model_identify_frame() {
        let mut frame = [0u8; 32];
        frame[0] = 0x30;
        frame[2] = 0x01;
        frame[13] = 0;
        frame[14] = 1;
        assert!(parse_identify(&frame).is_none());
    }
}
