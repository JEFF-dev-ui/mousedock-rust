use mousedock_core::BatteryReading;

pub const REALTEK_REQ_LEN: usize = 21;

/// RealTek / 迈从官方只读电量查询帧 `11 06`（21 字节）。
pub fn build_read_06_req() -> [u8; REALTEK_REQ_LEN] {
    let mut frame = [0u8; REALTEK_REQ_LEN];
    frame[0] = 0x11;
    frame[1] = 0x06;
    frame
}

/// 迈从 M HUB Legacy 查询帧 `11 F9 FF×19`（21 字节，用于 5253:1021 MCHOSE A7 等）。
pub fn build_mchose_legacy_req() -> [u8; REALTEK_REQ_LEN] {
    let mut frame = [0xFFu8; REALTEK_REQ_LEN];
    frame[0] = 0x11;
    frame[1] = 0xF9;
    frame
}

/// 解码 RealTek / 迈从 Feature 回包（跳过前 2 字节命令头，后段逐字节 `^ 0xFF`）。
pub fn parse_battery(response: &[u8], expect_vid: u16) -> Option<BatteryReading> {
    if response.len() < 13 {
        return None;
    }
    let body: Vec<u8> = response[2..].iter().map(|&b| b ^ 0xFF).collect();
    let vid = u16::from_le_bytes([body[0], body[1]]);
    let pid = u16::from_le_bytes([body[2], body[3]]);
    if vid == 0 || pid == 0 {
        return None;
    }
    if expect_vid != 0 && vid != expect_vid {
        return None;
    }
    let status = body[8];
    let pct = body[9];
    let charge = body[10];
    if pct > 100 || charge > 1 {
        return None;
    }
    // 迈从/RealTek 2.4G 模式 1 且 bit3 == 0 表示鼠标休眠
    let sleeping = (status & 0x07) == 1 && (status & 0x08) == 0;
    let charging = !sleeping && charge == 1;
    Some(BatteryReading {
        level: pct,
        charging,
        stale: sleeping,
        estimated: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_xor_ff_realtek_reply_and_checks_vid() {
        let mut body = [0u8; 19];
        body[0..2].copy_from_slice(&0x5253u16.to_le_bytes());
        body[2..4].copy_from_slice(&0x1021u16.to_le_bytes());
        body[8] = 0x09; // mode=1, awake(bit3=1)
        body[9] = 63;
        body[10] = 1; // charging

        let mut raw = vec![0x11, 0x06];
        raw.extend(body.iter().map(|&b| b ^ 0xFF));

        let r = parse_battery(&raw, 0x5253).unwrap();
        assert_eq!(r.level, 63);
        assert!(r.charging);
        assert!(!r.stale);

        assert!(parse_battery(&raw, 0x3837).is_none());
    }
}
