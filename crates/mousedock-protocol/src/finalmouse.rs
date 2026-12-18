use mousedock_core::BatteryReading;

pub const FINALMOUSE_LEN: usize = 64;

/// ULX (tx=0x04, rx=0x05) 与 SLX (tx=0x01, rx=0x02)。
pub const CHANNELS: &[(u8, u8)] = &[(0x04, 0x05), (0x01, 0x02)];

pub fn build_query(tx: u8, cmd: u8) -> [u8; FINALMOUSE_LEN] {
    let mut req = [0u8; FINALMOUSE_LEN];
    req[0] = tx;
    req[1] = 0x02;
    req[2] = 0x80 | cmd;
    req
}

pub fn parse_reply(rx: u8, cmd: u8, resp: &[u8]) -> Option<BatteryReading> {
    if resp.len() < 6 || resp[0] != rx || resp[1] != cmd.wrapping_add(2) {
        return None;
    }
    if cmd == 38 {
        let pct = resp[4];
        if (1..=100).contains(&pct) {
            return BatteryReading::verified(pct, false);
        }
        return None;
    }
    if cmd == 5 {
        let mv = u16::from_le_bytes([resp[4], resp[5]]) as i32;
        let pct = voltage_to_percent(mv)?;
        return BatteryReading::estimated(pct, false);
    }
    None
}

/// 锂电电压→百分比（7 点线性插值，仅用于 Finalmouse cmd=5 电压回包）。
pub fn voltage_to_percent(mv: i32) -> Option<u8> {
    if !(2500..=4600).contains(&mv) {
        return None;
    }
    let pct = if mv >= 4380 {
        100
    } else if mv >= 4170 {
        75 + (mv - 4170) * 25 / (4380 - 4170)
    } else if mv >= 3880 {
        50 + (mv - 3880) * 25 / (4170 - 3880)
    } else if mv >= 3740 {
        25 + (mv - 3740) * 25 / (3880 - 3740)
    } else if mv >= 3660 {
        10 + (mv - 3660) * 15 / (3740 - 3660)
    } else if mv >= 3620 {
        5 + (mv - 3620) * 5 / (3660 - 3620)
    } else if mv >= 3000 {
        1 + (mv - 3000) * 4 / (3620 - 3000)
    } else {
        0
    };
    Some(pct.clamp(0, 100) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_finalmouse_percent_and_voltage() {
        let mut r38 = [0u8; 64];
        r38[0] = 0x05;
        r38[1] = 40;
        r38[4] = 92;
        assert_eq!(parse_reply(0x05, 38, &r38).unwrap().level, 92);

        let mut r5 = [0u8; 64];
        r5[0] = 0x02;
        r5[1] = 7;
        r5[4..6].copy_from_slice(&4170u16.to_le_bytes());
        let est = parse_reply(0x02, 5, &r5).unwrap();
        assert_eq!(est.level, 75);
        assert!(est.estimated);
    }
}
