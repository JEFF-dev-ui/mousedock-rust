use mousedock_core::BatteryReading;

/// 主流无线游戏耳机接收器协议家族：
/// - HyperX (`0x03F0`): Cloud II / Cloud II Core / Cloud III / Cloud Alpha / Cloud Alpha 2 / Stinger 2 / Flight 2
/// - Corsair (`0x1B1C`): VOID RGB / VOID PRO / VOID ELITE / HS70 / HS70 PRO
/// 对应原版 `HeadsetExpansion.HyperX.cs` 与 `HeadsetExpansion.Corsair.cs`。

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HyperXFamily {
    Cloud3,
    Cloud2,
    Stinger2,
    Alpha,
    Universal, // Alpha 2 / Flight 2
}

pub fn find_hyperx(vid: u16, pid: u16) -> Option<(HyperXFamily, &'static str)> {
    if vid != 0x03F0 {
        return None;
    }
    match pid {
        0x05B7 | 0x0C9D | 0x0FCC => Some((HyperXFamily::Cloud3, "HyperX Cloud III Wireless")),
        0x069F | 0x0995 => Some((HyperXFamily::Cloud3, "HyperX Cloud II Core Wireless")),
        0x018B | 0x0696 => Some((HyperXFamily::Cloud2, "HyperX Cloud II Wireless")),
        0x0D93 => Some((HyperXFamily::Stinger2, "HyperX Cloud Stinger 2 Wireless")),
        0x098D => Some((HyperXFamily::Alpha, "HyperX Cloud Alpha Wireless")),
        0x08BE => Some((HyperXFamily::Universal, "HyperX Cloud Alpha 2 Wireless")),
        0x0CC1 => Some((HyperXFamily::Universal, "HyperX Cloud Flight 2")),
        _ => None,
    }
}

pub fn parse_hyperx_cloud3(report: &[u8]) -> Option<BatteryReading> {
    if report.len() < 5
        || report.len() > 64
        || report[0] != 0x66
        || (report[1] != 0x89 && report[1] != 0x0D)
        || (report[2] | report[3]) == 0
        || report[4] > 100
    {
        return None;
    }
    BatteryReading::verified(report[4], false)
}

pub fn parse_hyperx_cloud2(report: &[u8]) -> Option<BatteryReading> {
    if report.len() != 20
        || report[0] != 0x06
        || report[1] != 0xFF
        || report[2] != 0xBB
        || report[3] != 0x02
        || report[4..].iter().all(|&b| b == 0)
        || report[7] > 100
    {
        return None;
    }
    BatteryReading::verified(report[7], false)
}

pub fn parse_hyperx_universal(report: &[u8]) -> Option<BatteryReading> {
    if report.len() != 64 || report[0] != 0x51 || report[1] != 0x02 || report[2] > 100 {
        return None;
    }
    let charging = report[3] == 1;
    BatteryReading::verified(report[2], charging)
}

// ── Corsair VOID / HS70 (`0x1B1C`) ──────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CorsairHeadsetProfile {
    pub model: &'static str,
    pub void_status: bool,
}

pub fn find_corsair(vid: u16, pid: u16) -> Option<CorsairHeadsetProfile> {
    if vid != 0x1B1C {
        return None;
    }
    match pid {
        0x0A2B => Some(CorsairHeadsetProfile {
            model: "Corsair VOID RGB Wireless",
            void_status: true,
        }),
        0x0A14 => Some(CorsairHeadsetProfile {
            model: "Corsair VOID PRO RGB Wireless",
            void_status: true,
        }),
        0x0A51 | 0x0A55 => Some(CorsairHeadsetProfile {
            model: "Corsair VOID RGB ELITE Wireless",
            void_status: true,
        }),
        0x0A38 => Some(CorsairHeadsetProfile {
            model: "Corsair HS70 Wireless",
            void_status: false,
        }),
        0x0A4F => Some(CorsairHeadsetProfile {
            model: "Corsair HS70 PRO Wireless",
            void_status: false,
        }),
        _ => None,
    }
}

pub fn build_corsair_status_request(output_len: usize) -> Vec<u8> {
    let mut pkt = vec![0u8; output_len.clamp(2, 64)];
    pkt[0] = 0xC9;
    pkt[1] = 0x64;
    pkt
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CorsairDecodeResult {
    Offline,
    Reading(BatteryReading),
}

pub fn parse_corsair_status(
    profile: CorsairHeadsetProfile,
    report: &[u8],
) -> Option<CorsairDecodeResult> {
    if report.len() < 5
        || report[0] != 0x64
        || report[1] != 0
        || report[5..].iter().any(|&b| b != 0)
    {
        return None;
    }
    let status = report[4];
    if status == 0 || matches!(report[3], 0x10 | 0x26 | 0x31 | 0x33 | 0x34) {
        return Some(CorsairDecodeResult::Offline);
    }
    // 最高位为麦克风悬臂位置标志，低 7 位才是电量百分比
    let level = report[2] & 0x7F;
    if report[3] != 0xB1 || level > 100 || !matches!(status, 1 | 2 | 4 | 5) {
        return None;
    }
    let charging = if status == 4 && profile.void_status {
        false
    } else {
        status == 5
    };
    BatteryReading::verified(level, charging).map(CorsairDecodeResult::Reading)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hyperx_cloud3_cloud2_and_universal() {
        let c3 = [0x66, 0x89, 0x01, 0x00, 82, 0];
        assert_eq!(parse_hyperx_cloud3(&c3).unwrap().level, 82);
        assert!(parse_hyperx_cloud3(&[0x66, 0x89, 0, 0, 82, 0]).is_none());

        let mut c2 = [0u8; 20];
        c2[0] = 0x06;
        c2[1] = 0xFF;
        c2[2] = 0xBB;
        c2[3] = 0x02;
        c2[7] = 63;
        assert_eq!(parse_hyperx_cloud2(&c2).unwrap().level, 63);

        let mut u = [0u8; 64];
        u[0] = 0x51;
        u[1] = 0x02;
        u[2] = 91;
        u[3] = 1;
        let ru = parse_hyperx_universal(&u).unwrap();
        assert_eq!(ru.level, 91);
        assert!(ru.charging);
    }

    #[test]
    fn parses_corsair_headset_status_and_masks_mic_bit() {
        let p = find_corsair(0x1B1C, 0x0A51).unwrap();
        // level 74 with mic-boom high bit set (0x80 | 74 = 0xCA), charging (5)
        let r = parse_corsair_status(p, &[0x64, 0x00, 0x80 | 74, 0xB1, 5]).unwrap();
        match r {
            CorsairDecodeResult::Reading(b) => {
                assert_eq!(b.level, 74);
                assert!(b.charging);
            }
            _ => panic!("expected online reading"),
        }
        // receiver offline
        assert_eq!(
            parse_corsair_status(p, &[0x64, 0x00, 0, 0x10, 0]),
            Some(CorsairDecodeResult::Offline)
        );
    }
}
