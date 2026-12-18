use mousedock_core::BatteryReading;

/// 雷柏 Rapoo (`0x24AE`) 被动输入状态电量协议（覆盖 VT3S V2 / VT3 V2 / VT3 PRO V2 / VT9 PRO 1K 等）。
/// 对应原版 `RapooMouseStatusProtocol.cs`：仅监听设备主动上报的已验证 Input 07 / BB 帧，零写操作。
pub const VENDOR_ID: u16 = 0x24AE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RapooStatusProfile {
    pub pid: u16,
    pub model: &'static str,
    pub mouse_pid: u16,
    pub bb_variant: u8,
    pub product_filter: Option<&'static str>,
    pub charging_verified: bool,
}

impl RapooStatusProfile {
    pub const fn report_id(self) -> u8 {
        if self.mouse_pid == 0 {
            0xBB
        } else {
            0x07
        }
    }

    pub const fn report_len(self) -> u16 {
        if self.mouse_pid == 0 {
            7
        } else {
            19
        }
    }
}

pub const PROFILES: &[RapooStatusProfile] = &[
    RapooStatusProfile {
        pid: 0x1464,
        model: "雷柏 VT3S V2",
        mouse_pid: 0x4664,
        bb_variant: 0,
        product_filter: None,
        charging_verified: false,
    },
    RapooStatusProfile {
        pid: 0x1462,
        model: "雷柏 VT3 V2",
        mouse_pid: 0x4662,
        bb_variant: 0,
        product_filter: None,
        charging_verified: false,
    },
    RapooStatusProfile {
        pid: 0x14A5,
        model: "雷柏 VT3 PRO V2",
        mouse_pid: 0x46A5,
        bb_variant: 0,
        product_filter: None,
        charging_verified: true,
    },
    RapooStatusProfile {
        pid: 0x185A,
        model: "雷柏 VT9 PRO",
        mouse_pid: 0,
        bb_variant: 0x42,
        product_filter: Some("Rapoo Gaming Device"),
        charging_verified: true,
    },
    RapooStatusProfile {
        pid: 0x1601,
        model: "雷柏 VT9 PRO",
        mouse_pid: 0,
        bb_variant: 0x43,
        product_filter: Some("HID KEYBOARD DEVICE"),
        charging_verified: false,
    },
    RapooStatusProfile {
        pid: 0x1211,
        model: "雷柏 VT9 PRO",
        mouse_pid: 0,
        bb_variant: 0x51,
        product_filter: Some("Rapoo Gaming Device"),
        charging_verified: false,
    },
];

pub fn find_profile(vid: u16, pid: u16) -> Option<RapooStatusProfile> {
    if vid != VENDOR_ID {
        return None;
    }
    PROFILES.iter().copied().find(|p| p.pid == pid)
}

pub fn matches_collection(
    profile: RapooStatusProfile,
    product: &str,
    usage_page: u16,
    usage: u16,
    input_len: u16,
    output_len: u16,
    feature_len: u16,
) -> bool {
    if let Some(expected) = profile.product_filter {
        if !product.trim().eq_ignore_ascii_case(expected) {
            return false;
        }
    }
    let len = profile.report_len();
    usage_page == 0xFF00
        && usage == 2
        && input_len == len
        && (output_len == len || (profile.pid == 0x14A5 && output_len == 0))
        && feature_len == 0
}

pub fn decode(profile: RapooStatusProfile, raw: &[u8]) -> Option<BatteryReading> {
    if raw.len() != profile.report_len() as usize || raw[0] != profile.report_id() {
        return None;
    }
    if profile.mouse_pid != 0 {
        let reported_pid = u16::from_le_bytes([raw[13], raw[14]]);
        if (raw[1] & 0x0F) != 0
            || (raw[18] & 0x80) == 0
            || reported_pid != profile.mouse_pid
            || !(1..=100).contains(&raw[8])
        {
            return None;
        }
        let valid_state = raw[7] == 1 || (profile.charging_verified && raw[7] == 2);
        if !valid_state {
            return None;
        }
        return BatteryReading::verified(raw[8], profile.charging_verified && raw[7] == 2);
    }

    if raw[1] != 0xB0 || !(1..=100).contains(&raw[6]) || raw[2] != profile.bb_variant {
        return None;
    }
    let valid_state = raw[5] == 1 || (profile.charging_verified && raw[5] == 2);
    if !valid_state {
        return None;
    }
    BatteryReading::verified(raw[6], profile.charging_verified && raw[5] == 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_vt3_pro_v2_input_07_and_vt9_pro_bb() {
        let vt3 = find_profile(VENDOR_ID, 0x14A5).unwrap();
        let mut r07 = [0u8; 19];
        r07[0] = 0x07;
        r07[7] = 2; // charging
        r07[8] = 64;
        r07[13] = 0xA5;
        r07[14] = 0x46;
        r07[18] = 0x80;
        let reading = decode(vt3, &r07).unwrap();
        assert_eq!(reading.level, 64);
        assert!(reading.charging);

        let vt9 = find_profile(VENDOR_ID, 0x185A).unwrap();
        let rbb = [0xBB, 0xB0, 0x42, 0, 0, 1, 85];
        let reading2 = decode(vt9, &rbb).unwrap();
        assert_eq!(reading2.level, 85);
        assert!(!reading2.charging);

        // 电量 0 或未验证变体必须拒绝
        assert!(decode(vt9, &[0xBB, 0xB0, 0x42, 0, 0, 1, 0]).is_none());
        assert!(decode(vt9, &[0xBB, 0xB0, 0x99, 0, 0, 1, 85]).is_none());
    }
}
