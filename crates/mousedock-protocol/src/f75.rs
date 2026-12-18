use mousedock_core::BatteryReading;

pub const F75_LEN: usize = 20;
pub const F75_IDENTITY_BYTES: [u8; 6] = [0x03, 0x00, 0x00, 0x00, 0x00, 0xCD];

pub fn is_candidate(vid: u16, pid: u16, product: &str) -> bool {
    vid == 0x3554
        && pid == 0xFA09
        && product.trim().eq_ignore_ascii_case("2.4G Wireless Receiver")
}

pub fn build_req(command: u8) -> [u8; F75_LEN] {
    let mut frame = [0u8; F75_LEN];
    frame[0] = 19; // 0x13
    frame[1] = command;
    frame[2] = if command == 5 { 1 } else { 0 };
    frame[19] = frame[0].wrapping_add(frame[1]).wrapping_add(frame[2]);
    frame
}

pub fn valid_reply(packet: &[u8], command: u8, data_len: u8) -> bool {
    if packet.len() != F75_LEN
        || packet[0] != 19
        || packet[1] != command
        || packet[2] != 1
        || packet[3] != 0
        || packet[4] != data_len
    {
        return false;
    }
    let sum: u32 = packet[..19].iter().map(|&b| b as u32).sum();
    packet[19] == (sum as u8)
}

pub fn is_valid_identity(packet: &[u8]) -> bool {
    valid_reply(packet, 5, 6) && packet[5..11] == F75_IDENTITY_BYTES
}

pub fn parse_battery(packet: &[u8]) -> Option<BatteryReading> {
    if !valid_reply(packet, 74, 2) {
        return None;
    }
    let pct = packet[5];
    // 狼蛛 F75 官方 Report13 未提供充电位，charging 固定 false
    BatteryReading::verified(pct, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_f75_identity_and_battery() {
        let mut id = [0u8; F75_LEN];
        id[0] = 19;
        id[1] = 5;
        id[2] = 1;
        id[4] = 6;
        id[5..11].copy_from_slice(&F75_IDENTITY_BYTES);
        id[19] = id[..19].iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
        assert!(is_valid_identity(&id));

        let mut bat = [0u8; F75_LEN];
        bat[0] = 19;
        bat[1] = 74;
        bat[2] = 1;
        bat[4] = 2;
        bat[5] = 78;
        bat[19] = bat[..19].iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
        let r = parse_battery(&bat).unwrap();
        assert_eq!(r.level, 78);
        assert!(!r.charging);
    }
}
