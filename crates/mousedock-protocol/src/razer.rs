use mousedock_core::BatteryReading;

pub const RAZER_FEATURE_LEN: usize = 91;

/// 构造雷蛇 91 字节 Feature 电量查询帧（参见 VendorProtocol.cs TryReadRazer）。
/// `b[89] = XOR(b[3..89])`，transaction 0..=30 轮转。
pub fn build_battery_req(transaction_id: u8) -> [u8; RAZER_FEATURE_LEN] {
    let mut req = [0u8; RAZER_FEATURE_LEN];
    req[2] = transaction_id;
    req[6] = 0x02;
    req[7] = 0x07;
    req[8] = 0x5B;
    let mut crc = 0u8;
    for &b in &req[3..89] {
        crc ^= b;
    }
    req[89] = crc;
    req
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RazerReply {
    Ready(BatteryReading),
    Busy,
    Invalid,
}

/// 解析雷蛇 91 字节响应：`resp[1] == 2` 表示成功，电量在 `resp[10]`（1..=100）。
pub fn parse_battery_resp(resp: &[u8]) -> RazerReply {
    if resp.len() < RAZER_FEATURE_LEN {
        return RazerReply::Invalid;
    }
    match resp[1] {
        2 => {
            let pct = resp[10];
            if (1..=100).contains(&pct) {
                RazerReply::Ready(BatteryReading {
                    level: pct,
                    charging: false,
                    stale: false,
                    estimated: false,
                })
            } else {
                RazerReply::Invalid
            }
        }
        0 | 1 => RazerReply::Busy,
        _ => RazerReply::Invalid,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_valid_xor_checksum_and_parses_reply() {
        let req = build_battery_req(5);
        assert_eq!(req[2], 5);
        assert_eq!(req[89], 0x02 ^ 0x07 ^ 0x5B);

        let mut resp = [0u8; RAZER_FEATURE_LEN];
        resp[1] = 2;
        resp[10] = 68;
        assert_eq!(
            parse_battery_resp(&resp),
            RazerReply::Ready(BatteryReading::verified(68, false).unwrap())
        );

        resp[10] = 0;
        assert_eq!(parse_battery_resp(&resp), RazerReply::Invalid);
    }
}
