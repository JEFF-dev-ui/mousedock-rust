use mousedock_core::BatteryReading;

pub const COMPX_LEN: usize = 17;

/// COMPX 通用 17 字节电量查询帧（ATK / VGN / VXE / Lamzu / G-Wolves）：`08 04 ... 49`。
pub fn build_battery_req() -> [u8; COMPX_LEN] {
    let mut frame = [0u8; COMPX_LEN];
    frame[0] = 0x08;
    frame[1] = 0x04;
    set_checksum(&mut frame);
    frame
}

/// VGN F1 身份查询帧（命令 1，`[5]=8`，固定非零 nonce）。
pub fn build_vgn_f1_identity_req(nonce: [u8; 4]) -> [u8; COMPX_LEN] {
    let mut frame = [0u8; COMPX_LEN];
    frame[0] = 0x08;
    frame[1] = 0x01;
    frame[5] = 0x08;
    frame[6..10].copy_from_slice(&nonce);
    set_checksum(&mut frame);
    frame
}

pub fn set_checksum(frame: &mut [u8; COMPX_LEN]) {
    let sum: u32 = frame[..16].iter().map(|&b| b as u32).sum();
    frame[16] = 0x55u8.wrapping_sub(sum as u8);
}

pub fn verify_checksum(frame: &[u8]) -> bool {
    if frame.len() < COMPX_LEN {
        return false;
    }
    let sum: u32 = frame[..COMPX_LEN].iter().map(|&b| b as u32).sum();
    (sum & 0xFF) == 0x55
}

/// 解析 COMPX 17 字节电量回包：`b[0]==0x08 && b[1]==0x04`，校验和 0x55，`b[6]` 百分比，`b[7]&1` 充电。
pub fn parse_battery_resp(resp: &[u8]) -> Option<BatteryReading> {
    if resp.len() < COMPX_LEN || resp[0] != 0x08 || resp[1] != 0x04 {
        return None;
    }
    if !verify_checksum(resp) {
        return None;
    }
    let pct = resp[6];
    if (1..=100).contains(&pct) {
        let charging = (resp[7] & 0x01) != 0;
        BatteryReading::verified(pct, charging)
    } else {
        None
    }
}

/// 根据 VGN F1 身份应答 `[10],[11]`（CID/MID）识别精确子型号。
pub fn vgn_f1_model_from_identity(resp: &[u8]) -> Option<&'static str> {
    if resp.len() < COMPX_LEN || resp[0] != 0x08 || resp[1] != 0x01 || !verify_checksum(resp) {
        return None;
    }
    match (resp[10], resp[11]) {
        (2, 1 | 2 | 23 | 24) => Some("VGN F1 Pro"),
        (2, 3 | 4 | 25 | 26) => Some("VGN F1 Pro Max"),
        (2, 48) => Some("VGN F1 Pro Max Elden"),
        (2, 52) => Some("VGN F1 Pro Max JOJO"),
        (2, 19 | 20 | 21 | 22) => Some("VGN F1 S"),
        (2, 5 | 6 | 33) => Some("VGN F1 MOBA"),
        _ => None,
    }
}

pub fn is_vgn_f1_candidate(vid: u16, pid: u16, product: &str) -> bool {
    vid == 0x3554
        && pid == 0xF503
        && product.trim().eq_ignore_ascii_case("VGN Mouse 2.4G Receiver")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_and_parses_compx_frame() {
        let req = build_battery_req();
        assert_eq!(req[0], 0x08);
        assert_eq!(req[1], 0x04);
        assert_eq!(req[16], 0x49);
        assert!(verify_checksum(&req));

        let mut resp = [0u8; COMPX_LEN];
        resp[0] = 0x08;
        resp[1] = 0x04;
        resp[6] = 84;
        resp[7] = 1;
        set_checksum(&mut resp);
        let r = parse_battery_resp(&resp).unwrap();
        assert_eq!(r.level, 84);
        assert!(r.charging);

        resp[16] ^= 0xFF;
        assert!(parse_battery_resp(&resp).is_none());
    }

    #[test]
    fn identifies_vgn_f1_moba_and_pro_max() {
        let mut resp = [0u8; COMPX_LEN];
        resp[0] = 0x08;
        resp[1] = 0x01;
        resp[10] = 2;
        resp[11] = 5;
        set_checksum(&mut resp);
        assert_eq!(vgn_f1_model_from_identity(&resp), Some("VGN F1 MOBA"));
    }
}
