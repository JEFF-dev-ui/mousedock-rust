use mousedock_core::BatteryReading;

/// RK R98Pro V2（2.4G `258A:01BB` / 有线 `258A:0233`）只读身份、连接与电量协议。
/// 对应原版 `RkKeyboardProtocol.cs`：先查连接（0x07），在线时必须先校验身份（0x05），
/// 确认型号为 `0A 00 00 00 00 46` 后再查电量（0x4A），防止共用 PID 误判。
pub const REPORT_LEN: usize = 20;
pub const REPORT_ID: u8 = 0x13;
pub const CMD_IDENTITY: u8 = 0x05;
pub const CMD_CONNECTION: u8 = 0x07;
pub const CMD_BATTERY: u8 = 0x4A;

pub fn is_candidate(vid: u16, pid: u16) -> bool {
    vid == 0x258A && (pid == 0x01BB || pid == 0x0233)
}

pub fn is_supported_interface(
    usage_page: u16,
    usage: u16,
    input_len: u16,
    output_len: u16,
) -> bool {
    usage_page == 0xFF02 && usage == 2 && input_len == 20 && output_len == 20
}

pub fn build_query(cmd: u8) -> [u8; REPORT_LEN] {
    let mut buf = [0u8; REPORT_LEN];
    buf[0] = REPORT_ID;
    buf[1] = cmd;
    buf[2] = 0x01;
    buf[19] = REPORT_ID.wrapping_add(cmd).wrapping_add(1);
    buf
}

fn valid_reply(report: &[u8], cmd: u8, payload_len: u8) -> bool {
    if report.len() != REPORT_LEN
        || report[0] != REPORT_ID
        || report[1] != cmd
        || report[2] != 0x01
        || report[3] != 0x00
        || report[4] != payload_len
    {
        return false;
    }
    let sum = report[..19]
        .iter()
        .fold(0u8, |acc, &b| acc.wrapping_add(b));
    sum == report[19]
}

pub fn is_r98_identity(report: &[u8]) -> bool {
    valid_reply(report, CMD_IDENTITY, 6)
        && report[5..11] == [0x0A, 0x00, 0x00, 0x00, 0x00, 0x46]
}

pub fn parse_connection(report: &[u8]) -> Option<bool> {
    if valid_reply(report, CMD_CONNECTION, 1) && report[5] <= 1 {
        Some(report[5] == 1)
    } else {
        None
    }
}

pub fn parse_battery(report: &[u8]) -> Option<BatteryReading> {
    if !valid_reply(report, CMD_BATTERY, 2) || report[5] > 100 {
        return None;
    }
    // 官方驱动：高半字节 0x10 为充电，0x00 为未充电；低半字节绝不替代 report[5] 百分比。
    let charging = match report[6] & 0xF0 {
        0x10 => true,
        _ => false,
    };
    BatteryReading::verified(report[5], charging)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_checksum(mut r: [u8; REPORT_LEN]) -> [u8; REPORT_LEN] {
        r[19] = r[..19].iter().fold(0u8, |a, &b| a.wrapping_add(b));
        r
    }

    #[test]
    fn validates_r98_connection_identity_and_battery() {
        let q = build_query(CMD_BATTERY);
        assert_eq!(q[0], 0x13);
        assert_eq!(q[1], 0x4A);
        assert_eq!(q[19], 0x13u8.wrapping_add(0x4A).wrapping_add(1));

        let mut conn = [0u8; 20];
        conn[0] = 0x13;
        conn[1] = CMD_CONNECTION;
        conn[2] = 1;
        conn[4] = 1;
        conn[5] = 1;
        assert_eq!(parse_connection(&with_checksum(conn)), Some(true));

        let mut id = [0u8; 20];
        id[0] = 0x13;
        id[1] = CMD_IDENTITY;
        id[2] = 1;
        id[4] = 6;
        id[5..11].copy_from_slice(&[0x0A, 0, 0, 0, 0, 0x46]);
        assert!(is_r98_identity(&with_checksum(id)));

        let mut bat = [0u8; 20];
        bat[0] = 0x13;
        bat[1] = CMD_BATTERY;
        bat[2] = 1;
        bat[4] = 2;
        bat[5] = 88;
        bat[6] = 0x10;
        let reading = parse_battery(&with_checksum(bat)).unwrap();
        assert_eq!(reading.level, 88);
        assert!(reading.charging);
    }
}
