use mousedock_core::BatteryReading;

pub const STEELSERIES_REPORT_LEN: usize = 64;

pub fn build_query() -> [u8; STEELSERIES_REPORT_LEN] {
    let mut req = [0u8; STEELSERIES_REPORT_LEN];
    req[0] = 0xD2;
    req
}

/// SteelSeries Aerox：report 0xD2，电量是 21 级台阶（step 1..=21 => (step - 1) * 5），step == 0 为休眠。
pub fn parse_reply(resp: &[u8]) -> Option<BatteryReading> {
    if resp.len() < 2 || resp[0] != 0xD2 {
        return None;
    }
    let step = resp[1] & 0x7F;
    if (1..=21).contains(&step) {
        BatteryReading::verified((step - 1) * 5, false)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_21_steps_and_rejects_sleep_zero() {
        assert_eq!(parse_reply(&[0xD2, 1]).unwrap().level, 0);
        assert_eq!(parse_reply(&[0xD2, 21]).unwrap().level, 100);
        assert_eq!(parse_reply(&[0xD2, 11]).unwrap().level, 50);
        assert!(parse_reply(&[0xD2, 0]).is_none());
        assert!(parse_reply(&[0xD2, 22]).is_none());
    }
}
