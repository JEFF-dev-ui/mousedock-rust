use mousedock_core::BatteryReading;

/// 无线耳机扩展协议大族：
/// - SteelSeries Arctis / Nova 全系 24 款（Arctis 7+/7P+/7X+、Nova 3P/3X/5/5X/7/7P/7X/7 Gen2、
///   Nova Pro Wireless/X/Omni、Nova Elite、GameBuds/X）
/// - Razer 无线耳机（BlackShark V2 Pro / Barracuda PA / BlackShark V3 Pro & Passive）
/// - ASUS ROG 无线耳机（`0xCC 0x12 0x07/0x08`）
/// - Bolutek / MHUB / ATK N9 V2 / MCHOSE V9 Pro 无线耳机
/// 对应原版 `HeadsetExpansion.SteelSeries.cs` / `Razer*.cs` / `Rog.cs` / `Bolutek.cs`。

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArctisLayout {
    Arctis7Plus,
    Nova3P,
    Nova7Steps,
    Nova7Percent,
    Omni,
    GameBuds,
    NovaProBase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArctisProfile {
    pub model: &'static str,
    pub layout: ArctisLayout,
    pub new_model: bool,
}

impl ArctisProfile {
    pub const fn report_id(self) -> u8 {
        match self.layout {
            ArctisLayout::Omni => 1,
            ArctisLayout::NovaProBase => 6,
            _ => 0,
        }
    }

    pub const fn interface_mi(self) -> i32 {
        if matches!(self.layout, ArctisLayout::NovaProBase) {
            4
        } else {
            3
        }
    }
}

pub fn find_arctis(vid: u16, pid: u16) -> Option<ArctisProfile> {
    if vid != 0x1038 {
        return None;
    }
    use ArctisLayout::*;
    let p = |model, layout, new_model| {
        Some(ArctisProfile {
            model,
            layout,
            new_model,
        })
    };
    match pid {
        0x220E => p("SteelSeries Arctis 7+", Arctis7Plus, false),
        0x2212 => p("SteelSeries Arctis 7P+", Arctis7Plus, true),
        0x2216 => p("SteelSeries Arctis 7X+", Arctis7Plus, true),
        0x2236 => p("SteelSeries Arctis 7+ Destiny 2", Arctis7Plus, true),
        0x12E0 => p("SteelSeries Arctis Nova Pro Wireless", NovaProBase, true),
        0x12E5 | 0x225D => p("SteelSeries Arctis Nova Pro Wireless X", NovaProBase, true),
        0x2244 | 0x2270 => p("SteelSeries Arctis Nova Elite", Omni, true),
        0x2269 => p("SteelSeries Arctis Nova 3P Wireless", Nova3P, false),
        0x2202 => p("SteelSeries Arctis Nova 7", Nova7Steps, false),
        0x22A1 => p("SteelSeries Arctis Nova 7", Nova7Percent, false),
        0x2290 => p("SteelSeries Arctis Nova Pro Omni", Omni, false),
        0x230A => p("SteelSeries Arctis GameBuds", GameBuds, false),
        0x227E => p("SteelSeries Arctis Nova 7 Gen 2", Nova7Percent, true),
        0x2206 | 0x22A4 => p("SteelSeries Arctis Nova 7X", Nova7Steps, true),
        0x2258 | 0x229E | 0x22A5 | 0x22AD => p("SteelSeries Arctis Nova 7X", Nova7Percent, true),
        0x220A => p("SteelSeries Arctis Nova 7P", Nova7Steps, true),
        0x22A7 => p("SteelSeries Arctis Nova 7P", Nova7Percent, true),
        0x223A => p("SteelSeries Arctis Nova 7 Diablo IV", Nova7Steps, true),
        0x22A9 => p("SteelSeries Arctis Nova 7 Diablo IV", Nova7Percent, true),
        0x227A => p("SteelSeries Arctis Nova 7 WoW", Nova7Steps, true),
        0x22AB => p("SteelSeries Arctis Nova 7 WoW", Nova7Percent, true),
        0x2232 => p("SteelSeries Arctis Nova 5", Nova3P, true),
        0x2253 => p("SteelSeries Arctis Nova 5X", Nova3P, true),
        0x226D => p("SteelSeries Arctis Nova 3X Wireless", Nova3P, true),
        0x2317 => p("SteelSeries Arctis GameBuds X", GameBuds, true),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadsetDecodeResult {
    Offline,
    Reading(BatteryReading),
}

pub fn build_arctis_status_req(profile: ArctisProfile, output_len: usize) -> Vec<u8> {
    let mut pkt = vec![0u8; output_len.clamp(64, 65)];
    pkt[0] = profile.report_id();
    pkt[1] = 0xB0;
    pkt
}

pub fn decode_arctis(profile: ArctisProfile, raw: &[u8]) -> Option<HeadsetDecodeResult> {
    use ArctisLayout::*;
    use HeadsetDecodeResult::{Offline, Reading};

    // Windows 无编号 65B 报告读回时首字节为 0，剥离后对齐原版 63/64 字节解析
    let reply = if profile.report_id() == 0 && raw.len() == 65 && raw[0] == 0 {
        &raw[1..]
    } else {
        raw
    };
    if reply.len() != 63 && reply.len() != 64 {
        return None;
    }

    if profile.layout == NovaProBase {
        if reply.len() != 64 || reply[0] != 6 || reply[1] != 0xB0 {
            return None;
        }
        if reply[15] == 1 {
            return Some(Offline);
        }
        if reply[6] > 8 || (reply[15] != 2 && reply[15] != 8) {
            return None;
        }
        return BatteryReading::estimated(((reply[6] as u16 * 100) / 8) as u8, reply[15] == 2)
            .map(Reading);
    }

    if profile.layout == Omni {
        if reply.len() != 64 || reply[0] != 1 || reply[1] != 0xB0 {
            return None;
        }
        let link = reply[14];
        if matches!(link, 1 | 2 | 4) {
            return Some(Offline);
        }
        if link != 8 || reply[6] > 100 || !matches!(reply[15], 1 | 2 | 4 | 8) {
            return None;
        }
        return BatteryReading::verified(reply[6], reply[15] == 2).map(Reading);
    }

    if reply[0] != 0xB0 {
        return None;
    }

    if profile.layout == GameBuds {
        if reply[3] > 3 || reply[4] > 3 {
            return None;
        }
        let left_on = reply[3] == 3;
        let right_on = reply[4] == 3;
        if !left_on && !right_on {
            return Some(Offline);
        }
        if (left_on && reply[5] > 100) || (right_on && reply[6] > 100) {
            return None;
        }
        let level = match (left_on, right_on) {
            (true, true) => reply[5].min(reply[6]),
            (true, false) => reply[5],
            (false, true) => reply[6],
            (false, false) => unreachable!(),
        };
        return BatteryReading::verified(level, false).map(Reading);
    }

    let link = reply[1];
    if link > 3 {
        return None;
    }
    let seven_plus = profile.layout == Arctis7Plus;
    if (seven_plus && link == 1) || (!seven_plus && link != 3) {
        return Some(Offline);
    }

    let nova_3p = profile.layout == Nova3P;
    let charge = reply[if nova_3p { 4 } else { 3 }];
    let value = reply[if nova_3p { 3 } else { 2 }];
    let discrete = matches!(profile.layout, Arctis7Plus | Nova7Steps);
    if charge > 3 || value > if discrete { 4 } else { 100 } {
        return None;
    }
    if profile.new_model && !nova_3p && charge == 0 {
        return Some(Offline);
    }
    if seven_plus && link == 0 && charge == 0 && value == 0 {
        return Some(Offline);
    }
    let charging = charge == 1;
    if discrete {
        BatteryReading::estimated(value * 25, charging).map(Reading)
    } else {
        BatteryReading::verified(value, charging).map(Reading)
    }
}

// ── 其它无线耳机扩展协议家族 ─────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtraHeadsetFamily {
    BlacksharkPa,
    BarracudaPa,
    RazerV3Pro,
    RazerV3Passive,
    RogHeadset,
    AtkN9V2,
    Bolutek,
    Mhub,
    V9Pro,
    Zhou,
    RogStrixGo,
    LogiCenturion,
    LogiG325,
    AstroGen3,
    AstroGen4,
    RazerNariStatus,
    RazerKrakenV4,
    RazerBlackSharkV3X,
    FractalScape,
    AulaA7Pro,
}

pub fn find_extra_headset(
    vid: u16,
    pid: u16,
    product: &str,
) -> Option<(ExtraHeadsetFamily, &'static str)> {
    use ExtraHeadsetFamily::*;
    match (vid, pid) {
        (0x1532, 0x0555 | 0x0556) => Some((BlacksharkPa, "Razer BlackShark Wireless")),
        (0x1532, 0x053A | 0x053C) => Some((BarracudaPa, "Razer Barracuda Wireless")),
        (0x1532, 0x0577 | 0x101B) => Some((RazerV3Pro, "Razer BlackShark V3 Pro")),
        (0x1532, 0x057A) => Some((RazerV3Passive, "Razer BlackShark V3")),
        (0x0B05, 0x1AFA | 0x1B84) => Some((RogHeadset, "ROG Wireless Headset")),
        (0x0B05, 0x18D6) => Some((RogStrixGo, "ROG Strix Go 2.4")),
        (0x0B05, 0x194F) => Some((RogStrixGo, "ROG Strix Go 2.4 Electro Punk")),
        (0x046D, 0x0AF7) => Some((LogiCenturion, "Logitech G PRO X 2 LIGHTSPEED")),
        (0x046D, 0x0B18) => Some((LogiCenturion, "Logitech G522 LIGHTSPEED")),
        (0x046D, 0x0B35) => Some((LogiCenturion, "Logitech ASTRO A20 X")),
        (0x046D, 0x0B21) => Some((LogiG325, "Logitech G325 LIGHTSPEED")),
        (0x9886, 0x002C | 0x002A | 0x002D) => Some((AstroGen4, "ASTRO A50 Gen 4")),
        (0x9886, 0x0015 | 0x0014 | 0x0018 | 0x001D | 0x0026) => {
            Some((AstroGen3, "ASTRO A50 Gen 3"))
        }
        (0x1532, 0x051C) => Some((RazerNariStatus, "Razer Nari")),
        (0x1532, 0x051E) => Some((RazerNariStatus, "Razer Nari Essential")),
        (0x1532, 0x0536) => Some((RazerNariStatus, "Razer Barracuda X (2021)")),
        (0x1532, 0x056C) => Some((RazerKrakenV4, "Razer Kraken V4")),
        (0x1532, 0x057D | 0x057C) => Some((RazerBlackSharkV3X, "Razer BlackShark V3 X HyperSpeed")),
        (0x36BC, 0x0001) => Some((FractalScape, "Fractal Scape")),
        (0x38A6, 0x0001) if product.trim().eq_ignore_ascii_case("AULA-A7Pro") => {
            Some((AulaA7Pro, "AULA A7 Pro"))
        }
        (0x373B, 0x1262 | 0x12D6) => Some((AtkN9V2, "ATK N9 V2")),
        (0x3837, 0x600A) => Some((Bolutek, "MCHOSE Wireless Headset")),
        (0x3837, 0x6011 | 0x6013) => Some((Mhub, "MCHOSE Wireless Headset")),
        (0x291D, 0x385D) if product.trim().eq_ignore_ascii_case("MCHOSE V9 PRO") => {
            Some((V9Pro, "MCHOSE V9 Pro"))
        }
        (0x372E, 0x10BB) => Some((Zhou, "Wireless Headset")),
        _ => None,
    }
}

pub fn build_razer_pa_req(blackshark: bool, remote: Option<bool>) -> [u8; 64] {
    let mut b = [0u8; 64];
    if blackshark {
        b[0..3].copy_from_slice(&[2, 128, 8]);
        b[5..8].copy_from_slice(&[80, 65, 8]);
        b[9] = 3;
        b[10] = 33;
        if let Some(en) = remote {
            b[2] = 7;
            b[7] = 14;
            b[9] = 2;
            b[10] = 225;
            b[11] = u8::from(en);
        }
    } else {
        b[0..9].copy_from_slice(&[1, 128, 8, 80, 65, 8, 8, 3, 33]);
        if let Some(en) = remote {
            b[2] = 7;
            b[5] = 14;
            b[7] = 2;
            b[8] = 225;
            b[9] = u8::from(en);
        }
    }
    b
}

pub fn decode_razer_pa(b: &[u8], blackshark: bool) -> Option<BatteryReading> {
    if !(16..=64).contains(&b.len()) {
        return None;
    }
    let at = if blackshark { 12 } else { 13 };
    let head_ok = if blackshark {
        b[0] == 2
    } else {
        b[0] == 1 && b[1] == 128 && b[3] == 80 && b[4] == 73 && b[5] == 8
    };
    if !head_ok || b.len() <= at + 3 || b[at] != 33 {
        return None;
    }
    let kind_ok = if blackshark {
        b[at + 1] == 1
    } else {
        b[at + 1] == 1 || b[at + 1] == 2
    };
    let plen = b[at + 2] as usize;
    if !kind_ok || !(1..=32).contains(&plen) || b.len() < at + 3 + plen || b[at + 3] > 100 {
        return None;
    }
    BatteryReading::verified(b[at + 3], false)
}

pub fn build_razer_v3_req(cmd: u8) -> [u8; 64] {
    let mut b = [0u8; 64];
    b[0] = 2;
    b[2] = 0x60;
    b[6] = 4;
    b[9] = if cmd == 0x20 { 0 } else { 0x80 };
    b[10] = cmd;
    b[62] = b[..62].iter().fold(0u8, |a, &x| a ^ x);
    b
}

pub fn decode_razer_v3_pro(b: &[u8], cmd: u8) -> Option<u8> {
    if b.len() != 64
        || b[0] != 2
        || b[1] != 2
        || b[2] != 0x60
        || b[7] != 0
        || b[8] != 0
        || b[9] != if cmd == 0x20 { 0 } else { 128 }
        || b[10] != cmd
        || b[11] != 1
    {
        return None;
    }
    let xor = b[..62].iter().fold(0u8, |a, &x| a ^ x);
    let size = if cmd == 0x20 { 2 } else { 1 };
    if xor != b[62] || b[12] != size || b[6] != 4 + size {
        return None;
    }
    if cmd == 0x20 {
        if b[13] > 1 || b[14] != 0 {
            return None;
        }
    } else if b[13] > 100 {
        return None;
    }
    Some(b[13])
}

pub fn decode_rog_headset(b: &[u8]) -> Option<BatteryReading> {
    if !(9..=64).contains(&b.len())
        || b[0] != 0xCC
        || b[1] != 0x12
        || b[2] != 7
        || (b[5] == 255 && b[6] == 170)
        || b[3..].iter().all(|&x| x == 0)
        || b[6] > 100
    {
        return None;
    }
    BatteryReading::verified(b[6], false)
}

pub fn decode_bolutek(raw: &[u8], v9_pro: bool, zhou: bool) -> Option<BatteryReading> {
    if raw.len() != 64 || raw[0] != 0x55 || raw[1] != 0x65 || raw[2] > 100 {
        return None;
    }
    if raw[2] == 1 && raw[3..].iter().all(|&x| x == 0) {
        return None;
    }
    if zhou {
        return BatteryReading::verified(raw[2], false);
    }
    if v9_pro {
        // 外接供电 (0/3) 冻结接收器读数，必须拒绝
        if raw[3] != 2 {
            return None;
        }
    } else if !matches!(raw[3], 2 | 3 | 4) {
        return None;
    }
    BatteryReading::verified(raw[2], false)
}

pub fn decode_mhub_headset(raw: &[u8]) -> Option<BatteryReading> {
    if raw.len() != 64
        || raw[0] != 0x55
        || raw[1] != 0xAA
        || raw[2] != 1
        || raw[3] > 1
        || raw[4] != 3
        || raw[5] != 0
        || raw[6] != 1
        || raw[7] != 11
    {
        return None;
    }
    let checksum = if raw[3] == 1 {
        raw[3..10].iter().fold(0u8, |a, &x| a ^ x)
    } else {
        0
    };
    if raw[10] != checksum || raw[8] == 0 || (raw[9] & 0x7F) > 100 {
        return None;
    }
    BatteryReading::verified(raw[9] & 0x7F, false)
}

/// ROG Strix Go 2.4 (`0B05:18D6/194F`) Feature 0xFF 电压 4 档估算（跳过休眠缓存 `raw[1]==1`）。
pub fn decode_rog_strix_go(raw: &[u8]) -> Option<BatteryReading> {
    if raw.len() < 13
        || raw[..9] != [0xFF, 0x1B, 5, 0xFE, 0x12, 4, 0x1F, 0x14, 1]
        || !(1..=5).contains(&raw[10])
    {
        return None;
    }
    let mv = u16::from_le_bytes([raw[11], raw[12]]);
    if !(3000..=4400).contains(&mv) {
        return None;
    }
    let charging = (1..=4).contains(&raw[10]);
    let (low, mid, high) = if charging {
        (3970, 4060, 4110)
    } else {
        (3670, 3760, 3930)
    };
    let level = if mv <= low {
        25
    } else if mv <= mid {
        50
    } else if mv <= high {
        75
    } else {
        100
    };
    BatteryReading::estimated(level, charging)
}

/// ASTRO A50 Gen 3 / Gen 4 无线基座查询帧。
pub fn build_astro_req(cmd: u8) -> [u8; 64] {
    let mut b = [0u8; 64];
    b[0] = 2;
    b[1] = cmd;
    if cmd == 0x72 {
        b[2] = 1;
        b[3] = 1;
    }
    b
}

/// Logitech Centurion 桥接帧（G PRO X 2 / G522 / ASTRO A20 X）。
pub fn build_centurion_frame(report_id: u8, payload: &[u8]) -> [u8; 64] {
    let mut b = [0u8; 64];
    if report_id == 0x51 {
        b[0] = 0x51;
        b[1] = (payload.len() + 1) as u8;
        b[3..3 + payload.len()].copy_from_slice(payload);
    } else {
        b[0] = 0x50;
        b[1] = 0x23;
        b[2] = (payload.len() + 1) as u8;
        b[4..4 + payload.len()].copy_from_slice(payload);
    }
    b
}

pub fn centurion_payload(report_id: u8, raw: &[u8]) -> Option<&[u8]> {
    if raw.len() != 64 || raw[0] != report_id {
        return None;
    }
    let prefix = if report_id == 0x51 { 1 } else { 2 };
    if prefix == 2 && raw[1] != 0x23 {
        return None;
    }
    let count = (raw[prefix] as usize).checked_sub(1)?;
    if count >= 2 && prefix + 2 + count <= raw.len() {
        Some(&raw[prefix + 2..prefix + 2 + count])
    } else {
        None
    }
}

/// 解析 Razer Nari / Barracuda X 2021 Feature 0xFF 档位响应。
pub fn decode_razer_nari_status(raw: &[u8]) -> Option<BatteryReading> {
    if raw.len() < 15 || raw[..9] != [0xFF, 0x0F, 0x05, 0xFE, 0x12, 4, 0x1F, 8, 5] {
        return None;
    }
    let mv = u16::from_be_bytes([raw[12], raw[13]]);
    if !(2500..=5000).contains(&mv) {
        return None;
    }
    match raw[11] {
        6 if raw[14] == 100 => BatteryReading::verified(100, false),
        1 | 2 | 3 if matches!(raw[14], 10 | 30 | 50 | 80 | 100) => {
            BatteryReading::estimated(raw[14], false)
        }
        _ => None,
    }
}

/// 解析 Logitech G325 LIGHTSPEED 64B 状态帧。
pub fn decode_logi_g325(raw: &[u8]) -> Option<BatteryReading> {
    const HDR: [u8; 11] = [0x50, 0x23, 0x0B, 0, 3, 0x10, 0, 6, 0, 7, 0x0A];
    if raw.len() >= 14 && raw[..11] == HDR && (1..=100).contains(&raw[12]) {
        BatteryReading::verified(raw[12], raw[13] == 2)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_steelseries_arctis_layouts_and_offline() {
        // Nova 7 Gen 2 (percent)
        let n7 = find_arctis(0x1038, 0x227E).unwrap();
        let mut r = [0u8; 64];
        r[0] = 0xB0;
        r[1] = 3; // online
        r[2] = 77;
        r[3] = 1; // charging
        assert_eq!(
            decode_arctis(n7, &r),
            Some(HeadsetDecodeResult::Reading(
                BatteryReading::verified(77, true).unwrap()
            ))
        );
        r[1] = 1; // offline
        assert_eq!(decode_arctis(n7, &r), Some(HeadsetDecodeResult::Offline));

        // GameBuds takes minimum of both online buds
        let buds = find_arctis(0x1038, 0x230A).unwrap();
        let mut rb = [0u8; 64];
        rb[0] = 0xB0;
        rb[3] = 3;
        rb[4] = 3;
        rb[5] = 85;
        rb[6] = 62;
        assert_eq!(
            decode_arctis(buds, &rb),
            Some(HeadsetDecodeResult::Reading(
                BatteryReading::verified(62, false).unwrap()
            ))
        );

        // Nova Pro Base (9 steps -> estimated)
        let base = find_arctis(0x1038, 0x12E0).unwrap();
        let mut rp = [0u8; 64];
        rp[0] = 6;
        rp[1] = 0xB0;
        rp[6] = 6; // 75%
        rp[15] = 8; // online discharging
        assert_eq!(
            decode_arctis(base, &rp),
            Some(HeadsetDecodeResult::Reading(
                BatteryReading::estimated(75, false).unwrap()
            ))
        );
    }

    #[test]
    fn decodes_razer_v3_pro_and_bolutek_and_mhub_headset() {
        let mut v3 = [0u8; 64];
        v3[0] = 2;
        v3[1] = 2;
        v3[2] = 0x60;
        v3[6] = 5;
        v3[9] = 128;
        v3[10] = 0x21;
        v3[11] = 1;
        v3[12] = 1;
        v3[13] = 83;
        v3[62] = v3[..62].iter().fold(0u8, |a, &x| a ^ x);
        assert_eq!(decode_razer_v3_pro(&v3, 0x21), Some(83));

        let mut mh = [0u8; 64];
        mh[0] = 0x55;
        mh[1] = 0xAA;
        mh[2] = 1;
        mh[3] = 1;
        mh[4] = 3;
        mh[6] = 1;
        mh[7] = 11;
        mh[8] = 1;
        mh[9] = 69;
        mh[10] = mh[3..10].iter().fold(0u8, |a, &x| a ^ x);
        assert_eq!(decode_mhub_headset(&mh).unwrap().level, 69);
    }
}
