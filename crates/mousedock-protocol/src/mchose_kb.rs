use mousedock_core::BatteryReading;

/// 迈从 MCHOSE K87 V3 2.4G（`3837:1015`）官方 QHW `0x0904` 电量协议。
/// 对应原版 `MchoseKeyboardProtocol.cs`：Report ID `0x4D`，64 字节固定帧，
/// 校验序列号 `report[7]` 与 `report[2..10]` XOR 校验和 `report[10]`。
pub const REPORT_LEN: usize = 64;
pub const REPORT_ID: u8 = 0x4D;

pub fn is_supported_device(vid: u16, pid: u16, product: &str) -> bool {
    vid == 0x3837
        && pid == 0x1015
        && product.trim().eq_ignore_ascii_case("MCHOSE K87 V3 2.4G")
}

pub fn is_supported_interface(
    usage_page: u16,
    usage: u16,
    input_len: u16,
    output_len: u16,
) -> bool {
    usage_page == 0xFF80 && usage == 1 && input_len == 64 && output_len == 64
}

pub fn build_battery_query(sequence: u8) -> [u8; REPORT_LEN] {
    let mut report = [0u8; REPORT_LEN];
    report[0] = REPORT_ID;
    report[1] = 1;
    report[2] = 3;
    report[4] = 4;
    report[5] = 9;
    report[7] = sequence;
    report[8] = 0x0E ^ sequence;
    report
}

pub fn parse_battery_response(report: &[u8], sequence: u8) -> Option<BatteryReading> {
    if report.len() < 11
        || report[0] != REPORT_ID
        || report[1] != 1
        || report[2] != 3
        || report[3] != 2
        || report[4] != 4
        || report[5] != 9
        || report[6] != 0
        || report[7] != sequence
        || report[8] > 2
        || report[9] > 100
    {
        return None;
    }
    let checksum = report[2..10].iter().fold(0u8, |acc, &b| acc ^ b);
    if checksum != report[10] {
        return None;
    }
    BatteryReading::verified(report[9], report[8] == 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_and_parses_k87_v3_qhw_battery() {
        let seq = 0x2A;
        let q = build_battery_query(seq);
        assert_eq!(q[0], 0x4D);
        assert_eq!(q[7], seq);
        assert_eq!(q[8], 0x0E ^ seq);

        let mut resp = [0u8; 64];
        resp[0] = 0x4D;
        resp[1] = 1;
        resp[2] = 3;
        resp[3] = 2;
        resp[4] = 4;
        resp[5] = 9;
        resp[6] = 0;
        resp[7] = seq;
        resp[8] = 1; // charging
        resp[9] = 76;
        resp[10] = resp[2..10].iter().fold(0u8, |a, &b| a ^ b);

        let r = parse_battery_response(&resp, seq).unwrap();
        assert_eq!(r.level, 76);
        assert!(r.charging);

        // 序列号或校验和错误必须拒绝
        assert!(parse_battery_response(&resp, seq.wrapping_add(1)).is_none());
        resp[10] ^= 0xFF;
        assert!(parse_battery_response(&resp, seq).is_none());
    }
}
