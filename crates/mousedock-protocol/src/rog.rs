use mousedock_core::BatteryReading;

pub const ROG_REPORT_LEN: usize = 64;

pub const ROG_HEADS: &[&[u8]] = &[
    &[0x03, 0x12, 0x07, 0x00, 0x00], // rog_8k
    &[0x03, 0x12, 0x07],             // rog_omni
];

pub fn build_query(head: &[u8]) -> [u8; ROG_REPORT_LEN] {
    let mut req = [0u8; ROG_REPORT_LEN];
    let n = head.len().min(ROG_REPORT_LEN);
    req[..n].copy_from_slice(&head[..n]);
    req
}

pub fn parse_reply(head: &[u8], resp: &[u8]) -> Option<BatteryReading> {
    if resp.len() < 11 || resp.len() < head.len() {
        return None;
    }
    if &resp[..head.len()] != head {
        return None;
    }
    let pct = resp[5];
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
    fn parses_rog_omni_reply_and_rejects_mismatch() {
        let head = ROG_HEADS[1];
        let mut resp = [0u8; 64];
        resp[..3].copy_from_slice(head);
        resp[5] = 91;
        let r = parse_reply(head, &resp).unwrap();
        assert_eq!(r.level, 91);

        resp[5] = 0;
        assert!(parse_reply(head, &resp).is_none());
    }
}
