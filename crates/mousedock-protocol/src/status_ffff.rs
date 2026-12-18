use mousedock_core::BatteryReading;

/// `0xFFFF:0x0002` 只读 Feature 状态解析（如 VGN Neon75 Air `391D:2A05`）。
/// 只认「首字节 0x00、次字节 1..=100、第三字节 0|1」形状，兼容带/不带报告 ID 两种对齐。
pub fn parse_status_ffff(buf: &[u8]) -> Option<BatteryReading> {
    for &at in &[0usize, 1usize] {
        if buf.len() < at + 4 {
            break;
        }
        if buf[at] != 0x00 {
            continue;
        }
        let pct = buf[at + 1];
        let charge = buf[at + 2];
        if (1..=100).contains(&pct) && charge <= 1 {
            return BatteryReading::verified(pct, charge == 1);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_neon75_readonly_feature() {
        let raw = [0x00, 0x64, 0x00, 0x01, 0x01];
        let r = parse_status_ffff(&raw).unwrap();
        assert_eq!(r.level, 100);
        assert!(!r.charging);

        let with_id = [0x05, 0x00, 0x4B, 0x01, 0x00];
        let r2 = parse_status_ffff(&with_id).unwrap();
        assert_eq!(r2.level, 75);
        assert!(r2.charging);

        assert!(parse_status_ffff(&[0x01, 0x50, 0x02, 0x00]).is_none());
    }
}
