use mousedock_core::BatteryReading;

/// 主流游戏手柄原生 HID 电量协议（Sony DualSense PS5 / DualShock 4 PS4 / Nintendo Switch Pro & Joy-Con）。
/// 对应原版 `ControllerExpansion.Sony.cs` 与 `ControllerExpansion.Nintendo.cs`，
/// 完整保留 Sony 蓝牙输入帧 IEEE CRC-32（前置 `0xA1` 标签）校验与档位语义。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControllerFamily {
    SonyDs4,
    SonyDs5,
    Nintendo,
    EightBitDo,
    FlydigiVader5,
    FlydigiApex5,
    Leadjoy,
    BeitongKp70,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControllerBatteryOutput {
    pub reading: Option<BatteryReading>,
    pub band_label: Option<&'static str>,
    pub charging: bool,
    pub model_name: &'static str,
}

pub fn find_family(vid: u16, pid: u16) -> Option<(ControllerFamily, &'static str)> {
    match (vid, pid) {
        (0x054C, 0x05C4 | 0x09CC | 0x05C5 | 0x0BA0) => {
            Some((ControllerFamily::SonyDs4, "Sony DualShock 4"))
        }
        (0x054C, 0x0CE6) => Some((ControllerFamily::SonyDs5, "Sony DualSense")),
        (0x054C, 0x0DF2) => Some((ControllerFamily::SonyDs5, "Sony DualSense Edge")),
        (0x057E, 0x2009) => Some((ControllerFamily::Nintendo, "Nintendo Switch Pro")),
        (0x057E, 0x2006) => Some((ControllerFamily::Nintendo, "Nintendo Joy-Con (L)")),
        (0x057E, 0x2007) => Some((ControllerFamily::Nintendo, "Nintendo Joy-Con (R)")),
        (0x2DC8, 0x6000 | 0x6100 | 0x6001 | 0x6101 | 0x6003 | 0x6006 | 0x6009) => {
            Some((ControllerFamily::EightBitDo, "8BitDo Controller"))
        }
        (0x37D7, 0x2401) => Some((ControllerFamily::FlydigiVader5, "Flydigi Vader 5")),
        (0x37D7, 0x2501) => Some((ControllerFamily::FlydigiApex5, "Flydigi Apex 5")),
        (0x4131, 0x3519) => Some((ControllerFamily::Leadjoy, "LeadJoy Controller")),
        (0x20BC, 0x5130) => Some((ControllerFamily::BeitongKp70, "北通鲲鹏70")),
        _ => None,
    }
}

pub fn sony_bt_crc32(report_without_crc: &[u8]) -> u32 {
    let mut crc = crc32_step(u32::MAX, 0xA1);
    for &b in report_without_crc {
        crc = crc32_step(crc, b);
    }
    !crc
}

fn crc32_step(mut crc: u32, byte: u8) -> u32 {
    crc ^= byte as u32;
    for _ in 0..8 {
        if (crc & 1) != 0 {
            crc = (crc >> 1) ^ 0xEDB8_8320;
        } else {
            crc >>= 1;
        }
    }
    crc
}

/// 解析 Sony DualSense / DualShock 4 原生 HID 输入报告。
pub fn decode_sony(
    report: &[u8],
    dual_sense: bool,
    bluetooth: bool,
    is_adapter: bool,
    model_name: &'static str,
) -> Option<ControllerBatteryOutput> {
    let (expected_id, expected_len, bat_offset) = match (dual_sense, bluetooth) {
        (false, false) => (0x01u8, 64usize, 30usize),
        (false, true) => (0x11, 78, 32),
        (true, false) => (0x01, 64, 53),
        (true, true) => (0x31, 78, 54),
    };
    if report.len() != expected_len || report[0] != expected_id {
        return None;
    }
    if bluetooth {
        let got_crc = u32::from_le_bytes([
            report[expected_len - 4],
            report[expected_len - 3],
            report[expected_len - 2],
            report[expected_len - 1],
        ]);
        if sony_bt_crc32(&report[..expected_len - 4]) != got_crc {
            return None;
        }
    }
    if is_adapter && (report[31] & 0x04) != 0 {
        return None;
    }

    let status = report[bat_offset];
    let band = status & 0x0F;
    if dual_sense {
        let power_state = status >> 4;
        if power_state == 2 {
            return Some(ControllerBatteryOutput {
                reading: BatteryReading::verified(100, false),
                band_label: None,
                charging: false,
                model_name,
            });
        }
        if !(power_state == 0 || power_state == 1) || band > 10 {
            return None;
        }
        let charging = power_state == 1;
        let reading = if band == 10 {
            BatteryReading::verified(100, charging)
        } else {
            BatteryReading::estimated(band * 10 + 5, charging)
        };
        return Some(ControllerBatteryOutput {
            reading,
            band_label: None,
            charging,
            model_name,
        });
    }

    // DualShock 4：按真实硬件档位报告（绝不编造未验证精确百分比）
    let cable = (status & 0x10) != 0;
    if cable && band == 11 {
        return Some(ControllerBatteryOutput {
            reading: BatteryReading::verified(100, false),
            band_label: Some("已充满"),
            charging: false,
            model_name,
        });
    }
    if band > 10 {
        return None;
    }
    let reading = BatteryReading::estimated((band * 10).min(100), cable);
    Some(ControllerBatteryOutput {
        reading,
        band_label: None,
        charging: cable,
        model_name,
    })
}

pub fn build_nintendo_device_info_request() -> [u8; 49] {
    let mut report = [0u8; 49];
    report[0] = 0x01;
    report[3] = 0x01;
    report[7] = 0x01;
    report[4] = 0x40;
    report[5] = 0x40;
    report[8] = 0x40;
    report[9] = 0x40;
    report[10] = 0x02; // DeviceInfo
    report
}

/// 解析 Nintendo Switch Pro / Joy-Con 蓝牙 49 字节输入帧（返回真实 4 档位，不伪造精细百分比）。
pub fn decode_nintendo(
    report: &[u8],
    bluetooth: bool,
    model_name: &'static str,
) -> Option<ControllerBatteryOutput> {
    if !bluetooth || report.len() != 49 {
        return None;
    }
    let valid = report[0] == 0x30 || (report[0] == 0x21 && report[13] == 0x82 && report[14] == 0x02);
    if !valid {
        return None;
    }
    let power = report[2];
    let band = power >> 5;
    if band > 4 {
        return None;
    }
    let charging = (power & 0x10) != 0;
    let label = match band {
        0 => "耗尽",
        1 => "低",
        2 => "中",
        3 => "较高",
        _ => "满",
    };
    Some(ControllerBatteryOutput {
        reading: None,
        band_label: Some(label),
        charging,
        model_name,
    })
}

/// 解析 8BitDo 原生 HID 电量输入报告（蓝牙报告 ID=0x01，有线/2.4G=0x04，偏移 14）。
pub fn decode_eightbitdo(
    report: &[u8],
    bluetooth: bool,
    model_name: &'static str,
) -> Option<ControllerBatteryOutput> {
    let status_report = if bluetooth { 0x01 } else { 0x04 };
    if report.len() <= 14 || report.len() > 64 || report[0] != status_report {
        return None;
    }
    let battery = report[14];
    let pct = battery & 0x7F;
    if !(1..=100).contains(&pct) {
        return None;
    }
    let charging = pct < 100 && (battery & 0x80) != 0;
    Some(ControllerBatteryOutput {
        reading: BatteryReading::verified(pct, charging),
        band_label: None,
        charging,
        model_name,
    })
}

/// 构造飞智 Vader 5 / Apex 5 `GET_INFO` 查询帧。
pub fn build_flydigi_request(size: usize, apex: bool) -> Option<Vec<u8>> {
    if apex {
        if size != 32 {
            return None;
        }
    } else if !(32..=65).contains(&size) {
        return None;
    }
    let mut b = vec![0u8; size];
    b[0] = if apex { 3 } else { 0 };
    b[1] = 0x5A;
    b[2] = 0xA5;
    b[3] = 1;
    b[4] = 2;
    b[5] = 0;
    Some(b)
}

/// 解析飞智 Vader 5 / Apex 5 真实 5 档位电量（绝不编造精细百分比）。
pub fn decode_flydigi(
    raw: &[u8],
    apex: bool,
    model_name: &'static str,
) -> Option<ControllerBatteryOutput> {
    let b = if !apex && raw.len() == 65 && raw[0] == 0 {
        &raw[1..]
    } else {
        raw
    };
    if apex {
        if b.len() != 32 || b[0] != 4 {
            return None;
        }
    } else if !(31..=64).contains(&b.len()) {
        return None;
    }
    let at = usize::from(apex);
    if b[at] != 0x5A || b[at + 1] != 0xA5 || b[at + 2] != 1 {
        return None;
    }
    let id_ok = if apex {
        matches!(b[at + 5], 128 | 129 | 133 | 134)
    } else {
        b[at + 5] == 130
    };
    if !id_ok {
        return None;
    }
    let level = b[at + 11] & 0x0F;
    let state = b[at + 11] >> 4;
    if state > 2 || (apex && level > 5) || (!apex && state != 2 && level > 6) {
        return None;
    }
    let band = if state == 2 {
        5
    } else {
        (level + 1).min(5)
    };
    let label = match band {
        1 => "极低",
        2 => "低",
        3 => "中",
        4 => "较高",
        _ => "满",
    };
    let charging = state == 1;
    Some(ControllerBatteryOutput {
        reading: None,
        band_label: Some(label),
        charging,
        model_name,
    })
}

/// 构造 LeadJoy 手柄命令 14 查询帧（65 字节，含字节累加和）。
pub fn build_leadjoy_request() -> [u8; 65] {
    let json = br#"{"c":14}"#;
    let mut b = [0u8; 65];
    b[1] = 0xA5;
    b[2] = (json.len() + 4) as u8;
    b[3] = 0xCC;
    b[4..4 + json.len()].copy_from_slice(json);
    let sum = b[1..4 + json.len()]
        .iter()
        .fold(0u8, |a, &x| a.wrapping_add(x));
    b[4 + json.len()] = sum;
    b
}

/// 解析 LeadJoy 64 字节 JSON 电量帧（校验和 + `c=14,e=0` + `mb`/`cs` 字段）。
pub fn decode_leadjoy(raw: &[u8], model_name: &'static str) -> Option<ControllerBatteryOutput> {
    let b = if raw.len() == 65 && raw[0] == 0 {
        &raw[1..]
    } else {
        raw
    };
    if b.len() != 64 || b[0] != 0xA5 || b[2] != 0xCC {
        return None;
    }
    let size = b[1] as usize;
    if !(5..=64).contains(&size) {
        return None;
    }
    let sum = b[..size - 1].iter().fold(0u8, |a, &x| a.wrapping_add(x));
    if sum != b[size - 1] {
        return None;
    }
    let text = std::str::from_utf8(&b[3..size - 1]).ok()?;
    let val: serde_json::Value = serde_json::from_str(text).ok()?;
    if val.get("c")?.as_i64()? != 14 || val.get("e")?.as_i64()? != 0 {
        return None;
    }
    let r = val.get("r")?.as_object()?;
    let main = r.get("mb")?.as_u64()?;
    let _sec = r.get("sb")?.as_u64()?;
    let cs = r.get("cs")?.as_u64()?;
    if main > 100 || cs > 255 {
        return None;
    }
    let charging = cs != 0;
    Some(ControllerBatteryOutput {
        reading: BatteryReading::verified(main as u8, charging),
        band_label: None,
        charging,
        model_name,
    })
}

/// 北通鲲鹏 70（`20BC:5130`）官方 Report 0x02 / 0x15 电量查询。
pub fn build_beitong_kp70_request() -> [u8; 64] {
    let mut b = [0u8; 64];
    b[0] = 0x02;
    b[1] = 0x15;
    b
}

pub fn decode_beitong_kp70(raw: &[u8], model_name: &'static str) -> Option<ControllerBatteryOutput> {
    if raw.len() != 64 || raw[0] != 0x02 || raw[1] != 0x15 || !(1..=100).contains(&raw[2]) {
        return None;
    }
    Some(ControllerBatteryOutput {
        reading: BatteryReading::verified(raw[2], false),
        band_label: None,
        charging: false,
        model_name,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_dualsense_usb_and_bluetooth_with_crc() {
        // USB DualSense: 64 bytes, offset 53
        let mut usb = [0u8; 64];
        usb[0] = 0x01;
        usb[53] = (1 << 4) | 6; // charging, band 6 -> ~65%
        let out = decode_sony(&usb, true, false, false, "Sony DualSense").unwrap();
        let r = out.reading.unwrap();
        assert_eq!(r.level, 65);
        assert!(r.charging);
        assert!(r.estimated);

        // Bluetooth DualSense: 78 bytes, offset 54 + IEEE CRC-32
        let mut bt = [0u8; 78];
        bt[0] = 0x31;
        bt[54] = 2 << 4; // full
        let crc = sony_bt_crc32(&bt[..74]).to_le_bytes();
        bt[74..78].copy_from_slice(&crc);
        let out_bt = decode_sony(&bt, true, true, false, "Sony DualSense").unwrap();
        assert_eq!(out_bt.reading.unwrap().level, 100);
        assert!(!out_bt.reading.unwrap().estimated);

        // 损坏 CRC 必须拒绝
        bt[74] ^= 0x01;
        assert!(decode_sony(&bt, true, true, false, "Sony DualSense").is_none());
    }

    #[test]
    fn decodes_nintendo_switch_pro_bt_band() {
        let mut r = [0u8; 49];
        r[0] = 0x30;
        r[2] = (3 << 5) | 0x10; // band 3 + charging
        let out = decode_nintendo(&r, true, "Nintendo Switch Pro").unwrap();
        assert!(out.reading.is_none());
        assert_eq!(out.band_label, Some("较高"));
        assert!(out.charging);
    }

    #[test]
    fn decodes_eightbitdo_flydigi_and_leadjoy() {
        // 8BitDo BT 64% charging
        let mut e8 = [0u8; 20];
        e8[0] = 0x01;
        e8[14] = 0x80 | 64;
        let o8 = decode_eightbitdo(&e8, true, "8BitDo Controller").unwrap();
        assert_eq!(o8.reading.unwrap().level, 64);
        assert!(o8.charging);

        // Flydigi Apex 5 (band 4, charging)
        let mut ap = [0u8; 32];
        ap[0] = 4;
        ap[1] = 0x5A;
        ap[2] = 0xA5;
        ap[3] = 1;
        ap[6] = 128;
        ap[12] = (1 << 4) | 3; // state=1 charging, level=3 -> band 4 ("较高")
        let oap = decode_flydigi(&ap, true, "Flydigi Apex 5").unwrap();
        assert!(oap.reading.is_none());
        assert_eq!(oap.band_label, Some("较高"));
        assert!(oap.charging);

        // LeadJoy JSON
        let payload = br#"{"c":14,"e":0,"r":{"mb":78,"sb":0,"cs":1}}"#;
        let mut lj = [0u8; 64];
        lj[0] = 0xA5;
        lj[1] = (payload.len() + 4) as u8;
        lj[2] = 0xCC;
        lj[3..3 + payload.len()].copy_from_slice(payload);
        lj[3 + payload.len()] = lj[..3 + payload.len()]
            .iter()
            .fold(0u8, |a, &x| a.wrapping_add(x));
        let olj = decode_leadjoy(&lj, "LeadJoy Controller").unwrap();
        assert_eq!(olj.reading.unwrap().level, 78);
        assert!(olj.charging);
    }
}
