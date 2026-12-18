use mousedock_core::BatteryReading;

/// 标准 BLE Battery Service (0x180F) -> Battery Level Characteristic (0x2A19)。
pub fn parse_ble_battery_level(bytes: &[u8]) -> Option<BatteryReading> {
    let &pct = bytes.first()?;
    BatteryReading::verified(pct, false)
}

/// 标准 HID Generic Device Controls (UsagePage 0x06) -> Battery Strength (Usage 0x20)。
pub fn parse_standard_hid_battery(value: u32, logical_min: i32, logical_max: i32) -> Option<BatteryReading> {
    if logical_max <= logical_min {
        return None;
    }
    let val = value as i32;
    if val < logical_min || val > logical_max {
        return None;
    }
    let span = (logical_max - logical_min) as f64;
    let pct = (((val - logical_min) as f64 / span) * 100.0).round() as u8;
    BatteryReading::verified(pct, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_ble_and_standard_hid_ranges() {
        assert_eq!(parse_ble_battery_level(&[88]).unwrap().level, 88);
        assert!(parse_ble_battery_level(&[101]).is_none());
        assert!(parse_ble_battery_level(&[]).is_none());

        assert_eq!(parse_standard_hid_battery(50, 0, 100).unwrap().level, 50);
        assert_eq!(parse_standard_hid_battery(128, 0, 255).unwrap().level, 50);
        assert!(parse_standard_hid_battery(300, 0, 255).is_none());
    }
}
