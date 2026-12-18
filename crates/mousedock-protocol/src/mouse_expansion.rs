use mousedock_core::BatteryReading;

/// 鼠标扩展协议大族（对应原版 `VendorProtocol.MouseExpansion*.cs` 与 `VendorProtocol.Mchose.cs`）。
/// 覆盖 35+ 品牌 / 180+ 无线鼠标 VID:PID：
/// WLmouse / Lamzu / G-Wolves / Scyrox / Pulsar / VGN & VXE / MCHOSE (A7 V2, V3, L7, A5) /
/// Ninjutso Sora V2 & V3 / Waizowl / VAXEE / Hitscan / Akko / Delux / AULA V9 / Hecate /
/// Keychron / NZXT / ROG 8K / Corsair Bragi / AJAZZ AJ159 PRO / Royuan / Incott / X7 /
/// X23 Pro / Zynoo / Hechi / Ausdom / SC525 / IPI / Rapoo Short。

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseFamily {
    Hechi,
    Ausdom,
    Sc525,
    Scyrox,
    Zynoo,
    Waizowl,
    SoraV2,
    SoraV3,
    Incott,
    Wl83,
    Cube,
    Ko83,
    Luna83,
    Feature83,
    Lamzu83,
    Ipi,
    Akko,
    GwolvesOld,
    Gwolves,
    Hts,
    Hitscan,
    Nk,
    Nordic54,
    VxeR1SePlus,
    Compx,
    Pulsar,
    Rog8k,
    RogStandard,
    VgnLd,
    VgnMaster,
    VgnSe,
    Mchose4d,
    MchoseA7V2,
    MchoseOld,
    MchoseL7,
    RapooShort,
    Keychron,
    Nzxt,
    Hecate,
    AulaV9,
    Delux,
    DeluxPro,
    X7,
    Bragi,
    RoyuanMouse,
    Aj159Pro,
    X23Pro,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseDecodeResult {
    Offline,
    Reading(BatteryReading),
}

const WL_PIDS: &[u16] = &[
    0xA867, 0xA866, 0xA886, 0xA885, 0xA869, 0xA868, 0xA881, 0xA880, 0xA884, 0xA883, 0xA871,
    0xA870, 0xA861, 0xA860, 0xA857, 0xA856, 0xA882, 0xA864, 0xA863, 0xA859, 0xA873, 0xA872,
    0xA875, 0xA874, 0xA879, 0xA878,
];

const PULSAR_PIDS: &[u16] = &[
    21510, 21762, 21761, 21764, 21511, 22017, 22019, 13332, 13333, 29953, 29954, 29955, 29956,
    29957, 29958, 13574, 13575, 13576, 13577, 13584, 13586, 13587, 13588, 13589, 13590, 13591,
    13592, 13593, 13604, 13605, 13606, 13607, 13608, 13609, 13825, 13827, 13828, 13830, 13831,
    13832, 13833, 13840, 13841, 38146, 38147, 38401, 29960, 29961, 29968, 29959, 30209, 30210,
    30211, 30212, 30213,
];

const GWOLVES_PIDS: &[u16] = &[
    0x3808, 0x3817, 0x6808, 0x6817, 0x5608, 0x5617, 0x3608, 0x3617, 0x5418, 0x3854, 0x4718,
    0x5618, 0x4719, 0x5619, 0x5419, 0x3619, 0x2719, 0x4219, 0x5219, 0x3519,
];

const ROG_STANDARD_PIDS: &[u16] = &[
    0x1A72, 0x1A70, 0x1B0C, 0x1B0A, 0x197F, 0x197D, 0x1A1A, 0x1A18, 0x1A94, 0x1A92, 0x1A68,
    0x1A66, 0x1979, 0x1977, 0x19F4, 0x1A8D, 0x1AF5, 0x1AF3, 0x1C57, 0x1C56,
];

pub fn find_family(vid: u16, pid: u16, product: &str) -> Option<MouseFamily> {
    use MouseFamily::*;
    match (vid, pid) {
        (0x373B, 0x1147 | 0x1148 | 0x1196) => Some(Hechi),
        (0x363C, 0xFF99) => Some(Ausdom),
        (0x32C2, 0x0027) => Some(Sc525),
        (0x395A, 4 | 10 | 12 | 14) => Some(Scyrox),
        (0x3886, 0xCA02 | 0xCA03 | 0xCA04 | 0xCBFE | 0xCBFF) => Some(Zynoo),
        (0x1915, 0x0728) => Some(Waizowl),
        (0x1915, 0xAE8C | 0xAE1C | 0xAE11 | 0xAE12 | 0xAE13 | 0xAE14 | 0xAE15 | 0xAE16) => {
            Some(SoraV2)
        }
        (0x093A, 0xEB02 | 0xE010) => Some(SoraV3),
        (0x093A, 0x522C | 0x622C) => Some(Incott),
        (0x36A7, p) if WL_PIDS.contains(&p) => Some(Wl83),
        (0x373E, 0x0065) => Some(Wl83),
        (0x36A7, 0xA887 | 0xA888) => Some(Cube),
        (0x373E, 0x006A | 0x006B) => Some(Ko83),
        (0x373E, 0x0032 | 0x0033 | 0x0054 | 0x0084) => Some(Luna83),
        (0x373E, 0x0047 | 0x0022 | 0x003B) => Some(Feature83),
        (0x37B0, 0x0015 | 0x0048 | 0x0009 | 0x000F | 0x0010 | 0x0023 | 0x002E | 0x0032)
        | (0x373E, 0x001C | 0x001D | 0x001E) => Some(Lamzu83),
        (0x372E, 0x1014) => Some(Ipi),
        (0x38EE, 0x000C | 0x000F | 0x0011 | 0x0013 | 0x0024) => Some(Akko),
        (0x33E4, 0x5317) => Some(GwolvesOld),
        (0x33E4, p) if GWOLVES_PIDS.contains(&p) => Some(Gwolves),
        (0x33E4, 0x5408 | 0x5417 | 0x5404 | 0x5403) => Some(Hts),
        (0x3770, 0x0100 | 0x0200) => Some(Hitscan),
        (0x373B, 0x10C9 | 0x12E9 | 0x101B | 0x1303) => Some(Nk),
        (0x373B, 0x1154 | 0x1155 | 0x124F | 0x12CE | 0x1312) => Some(Nordic54),
        (0x373B, 0x1085) => Some(VxeR1SePlus),
        (0x373B, 0x1031 | 0x102E | 0x11D9 | 0x11B6)
        | (
            0x3554,
            0xF502
            | 0xF503
            | 0xF507
            | 0xF508
            | 0xF509
            | 0xF50D
            | 0xF58A
            | 0xF58C
            | 0xF58E
            | 0xF58F
            | 0xF5F6
            | 0xFB3D
            | 0xFB3E
            | 0xFB5E
            | 0xFB5F,
        )
        | (0x25A7, 0xFA7B | 0xFA7C) => Some(Compx),
        (0x3710, p) if PULSAR_PIDS.contains(&p) => Some(Pulsar),
        (0x0B05, 0x1AD0) => Some(Rog8k),
        (0x0B05, p) if ROG_STANDARD_PIDS.contains(&p) => Some(RogStandard),
        (0x391D, 0x102E | 0x1A2A | 0x1037 | 0x1A29) => Some(VgnLd),
        (
            0x391D,
            0x102D | 0x1A05 | 0x1A1A | 0x1A2F | 0x1A30 | 0x1A31 | 0x1A32 | 0x1A33,
        ) => Some(VgnMaster),
        (0x391D, 0x1A01) => Some(VgnSe),
        (0x3837, 0x100A | 0x100B | 0x4021) => Some(MchoseA7V2),
        (
            0x3837,
            0x1014 | 0x1018 | 0x101C | 0x4026 | 0x4028 | 0x4033 | 0x4034 | 0x4037 | 0x4038 | 0x4040,
        ) => Some(Mchose4d),
        (0x3837, 0x100C) => Some(MchoseOld),
        (0x5253, 0x1020) if product.trim().eq_ignore_ascii_case("MCHOSE L7 Pro") => Some(MchoseL7),
        (0x24AE, 0x1423) => Some(RapooShort),
        (0x3434, 0xD028 | 0xD048) => Some(Keychron),
        (0x1E71, 0x2101 | 0x2129) => Some(Nzxt),
        (0x320F, 0x706E) => Some(Hecate),
        (0x373B, 0x1058) => Some(AulaV9),
        (0x320F, 0x228A) => Some(Delux),
        (0x1D57, 0xFA60 | 0xFA65)
            if product.to_ascii_uppercase().contains("DELUX") || product.contains("多彩") =>
        {
            Some(DeluxPro)
        }
        (0x36F9, 0xAA20) => Some(X7),
        (0x1B1C, 0x1B62) => Some(Bragi),
        (0x3151, 0x5045) => Some(RoyuanMouse),
        (0x3151, 0x4027) => Some(Aj159Pro),
        (0x04F3, 0x026F) => Some(X23Pro),
        _ => None,
    }
}

pub fn mchose_a7_v2_model(pid: u16) -> &'static str {
    if pid == 0x100A {
        "MCHOSE A7 V2 Pro"
    } else {
        "MCHOSE A7 V2 Ultra+"
    }
}

pub fn byte_sum(slice: &[u8]) -> u8 {
    slice.iter().fold(0u8, |acc, &b| acc.wrapping_add(b))
}

pub fn build_compx_cmd(cmd: u8) -> [u8; 17] {
    let mut pkt = [0u8; 17];
    pkt[0] = 0x08;
    pkt[1] = cmd;
    pkt[16] = 85u8.wrapping_sub(byte_sum(&pkt[..16]));
    pkt
}

pub fn build_report4_cmd(cmd: u8) -> [u8; 64] {
    let mut pkt = [0u8; 64];
    pkt[0] = 4;
    pkt[3] = cmd;
    pkt[4] = if cmd == 0x1A { 6 } else { 0 };
    let sum: u32 = pkt[3..].iter().map(|&b| b as u32).sum();
    pkt[1] = (sum & 0xFF) as u8;
    pkt[2] = ((sum >> 8) & 0xFF) as u8;
    pkt
}

pub fn build_cube_req() -> [u8; 64] {
    let mut pkt = [0u8; 64];
    pkt[0] = 4;
    pkt[3] = 0x1A;
    pkt[4] = 6;
    let mut crc = 0xFFFFu16;
    for &v in &pkt[3..32] {
        crc ^= v as u16;
        for _ in 0..8 {
            crc = if (crc & 1) != 0 {
                (crc >> 1) ^ 0xA001
            } else {
                crc >> 1
            };
        }
    }
    pkt[1] = (crc & 0xFF) as u8;
    pkt[2] = (crc >> 8) as u8;
    pkt
}

pub fn build_scyrox_req(report_id: u8) -> [u8; 64] {
    let mut pkt = [0u8; 64];
    pkt[0] = report_id;
    pkt[1] = 0x2E;
    pkt[3] = 3;
    pkt[63] = byte_sum(&pkt[..63]);
    pkt
}

pub fn build_mchose_a7_v2_req() -> [u8; 21] {
    let mut req = [0xFFu8; 21];
    req[0] = 0x11;
    req[1] = 0xF9;
    req
}

pub fn build_mchose4d_req() -> [u8; 64] {
    let mut pkt = [0u8; 64];
    pkt[0] = 0x4D;
    pkt[1] = 0x01;
    pkt[2] = 0x01;
    pkt[5] = 0x09;
    pkt[8] = 0x08;
    pkt
}

pub fn build_waizowl_cmd(cmd: u8) -> [u8; 65] {
    let mut pkt = [0u8; 65];
    pkt[1] = cmd;
    pkt[3] = 0x81;
    pkt[4] = 1;
    pkt[64] = 0xA1u8.wrapping_sub(byte_sum(&pkt[1..64]));
    pkt
}

pub fn parse_mchose_a7_v2(report: &[u8], pid: u16) -> Option<BatteryReading> {
    if report.len() < 21 || report[0] != 0x11 || report[1] != 0xF9 {
        return None;
    }
    let mut body = [0u8; 19];
    for (i, slot) in body.iter_mut().enumerate() {
        *slot = report[i + 2] ^ 0xFF;
    }
    let body_vid = u16::from_le_bytes([body[0], body[1]]);
    let model_id = u16::from_le_bytes([body[2], body[3]]);
    let expected_model = if pid == 0x100A { 0x4018 } else { 0x4021 };
    let wired = pid == 0x4021;
    let expected_conn = if wired { 0 } else { 9 };
    let wired_full = wired && body[9] == 100 && body[10] == 2;
    if body_vid != 0x3837
        || model_id != expected_model
        || (body[8] & 0x0F) != expected_conn
        || (body[10] > 1 && !wired_full)
        || body[9] > 100
    {
        return None;
    }
    BatteryReading::verified(body[9], body[10] == 1)
}

pub fn parse_mchose_old(report: &[u8]) -> Option<MouseDecodeResult> {
    if report.len() != 21 || report[0] != 0x11 || report[1] != 0xF9 {
        return None;
    }
    let mut body = [0u8; 19];
    for (i, slot) in body.iter_mut().enumerate() {
        *slot = report[i + 2] ^ 0xFF;
    }
    let body_vid = u16::from_le_bytes([body[0], body[1]]);
    let model_id = u16::from_le_bytes([body[2], body[3]]);
    if body_vid != 0x41E4
        || model_id != 0x1101
        || body[10] > 1
        || !matches!(body[8] & 7, 0 | 1 | 2)
        || body[9] > 100
    {
        return None;
    }
    if (body[8] & 7) == 1 && (body[8] & 8) == 0 {
        return Some(MouseDecodeResult::Offline);
    }
    BatteryReading::verified(body[9], body[10] == 1).map(MouseDecodeResult::Reading)
}

pub fn parse_mchose_l7(report: &[u8]) -> Option<BatteryReading> {
    if (report.len() != 16 && report.len() != 64) || report[0] != 0x13 || report[1] != 0x1D {
        return None;
    }
    let pct = report[5] ^ 0xFF;
    BatteryReading::verified(pct, false)
}

/// 解码各类鼠标扩展家族的响应/状态帧。
pub fn decode(family: MouseFamily, raw: &[u8]) -> Option<MouseDecodeResult> {
    use MouseDecodeResult::{Offline, Reading};
    use MouseFamily::*;
    match family {
        Hechi => {
            if raw.len() != 64
                || (raw[0] != 10 && raw[0] != 11)
                || raw[1] != 19
                || raw[3] != 0
                || raw[2..].iter().all(|&b| b == 0)
            {
                return None;
            }
            BatteryReading::verified(raw[18], raw[17] == 1).map(Reading)
        }
        Ausdom => {
            if raw.len() != 64 || raw[0] != 11 || raw[1] != 19 || raw[3] != 0 || raw[4] > 7 {
                return None;
            }
            if raw[2..].iter().all(|&b| b == 0) {
                return None;
            }
            BatteryReading::verified(raw[18], false).map(Reading)
        }
        Sc525 => {
            if raw.len() != 32 || raw[0] != 14 || raw[1] != 32 {
                return None;
            }
            if (raw[9] & 0x80) == 0 {
                return Some(Offline);
            }
            BatteryReading::verified(raw[8] & 0x7F, false).map(Reading)
        }
        Scyrox => {
            if raw.len() != 64 || raw[0] == 0 || raw[1] != 46 || raw[62] == 1 || raw[5] > 1 || raw[6] > 1 {
                return None;
            }
            if raw[6] == 0 {
                return Some(Offline);
            }
            BatteryReading::verified(raw[4], raw[5] == 1).map(Reading)
        }
        Zynoo => {
            let b = if raw.len() == 17 && raw[0] == 0 {
                &raw[1..]
            } else {
                raw
            };
            if b.len() != 16 || b[0] != 0x9A || b[1] != 0 || b[2] != 0 {
                return None;
            }
            if b[3] == 8 && b[4..].iter().all(|&x| x == 0) {
                return None;
            }
            if b[11] == 0 {
                return Some(Offline);
            }
            BatteryReading::verified(b[10] & 0x7F, false).map(Reading)
        }
        Compx | Hts | Nk | Hitscan | VgnMaster | Pulsar | VxeR1SePlus => {
            if raw.len() != 17
                || raw[0] != 8
                || raw[1] != 4
                || raw[2] == 0xFF
                || raw[7] > 1
                || byte_sum(raw) != 85
                || raw == build_compx_cmd(4)
            {
                return None;
            }
            if matches!(family, Hts | Hitscan | Nk | VxeR1SePlus) && raw[2] != 0 {
                return None;
            }
            if family == Hitscan && raw[5] != 2 {
                return None;
            }
            BatteryReading::verified(raw[6], raw[7] == 1).map(Reading)
        }
        Nordic54 => {
            if raw.len() != 64 || raw[0] != 8 || raw[1] != 0x72 || raw[2] > 1 || raw[5] != 7 || raw[6] != 1 {
                return None;
            }
            if raw[2] == 1 {
                return Some(Offline);
            }
            BatteryReading::verified(raw[7], false).map(Reading)
        }
        Ipi => {
            if raw.len() == 64 && raw[0] == 3 && raw[4] == 2 {
                BatteryReading::verified(raw[6], false).map(Reading)
            } else {
                None
            }
        }
        Feature83 | Wl83 | Lamzu83 | Luna83 | Ko83 => {
            let mut padded = [0u8; 65];
            let b: &[u8] = if raw.len() == 64 && raw[0] == 0xA1 {
                padded[1..].copy_from_slice(raw);
                &padded
            } else {
                raw
            };
            if b.len() != 65 || b[0] != 0 || b[4] != 2 || b[6] != 0x83 {
                return None;
            }
            if family == Wl83 && b[1] == 0xA0 {
                return Some(Offline);
            }
            let head_ok = b[1] == 0xA1 || (family == Wl83 && b[1] == 0xA2);
            if !head_ok || b[7] > 1 {
                return None;
            }
            BatteryReading::verified(b[8], b[7] == 1).map(Reading)
        }
        Akko | Cube | Delux | AulaV9 => {
            if raw.len() != 64 || raw[0] != 4 || raw[3] != 0x1A {
                return None;
            }
            if family == Akko && raw[9] > 1 {
                return None;
            }
            if family == Cube && raw[4] != 6 {
                return None;
            }
            if family == Delux
                && ((raw[4] != 0 && raw[4] != 6)
                    || raw[5] != 0
                    || raw[6] != 0
                    || matches!(raw[7], 0xFE | 0xFF)
                    || raw[9] != 0
                    || raw[8..14].iter().all(|&x| x == 0))
            {
                return None;
            }
            BatteryReading::verified(raw[8], false).map(Reading)
        }
        Hecate => {
            if raw.len() != 64
                || raw[0] != 4
                || raw[3] != 0x1A
                || raw[4] != 6
                || raw[5] != 0
                || raw[6] != 0
                || matches!(raw[7], 0xFE | 0xFF)
                || raw[9] > 2
            {
                return None;
            }
            BatteryReading::verified(raw[8], false).map(Reading)
        }
        Keychron => {
            if raw.len() == 64 && raw[0] == 0xB4 && raw[1] == 6 {
                BatteryReading::verified(raw[20], false).map(Reading)
            } else {
                None
            }
        }
        Nzxt => {
            if raw.len() == 64 && raw[0] == 0x4E && raw[1] == 2 && raw[2] == 0x97 {
                let val = u16::from_le_bytes([raw[17], raw[18]]);
                if val <= 100 {
                    BatteryReading::verified(val as u8, false).map(Reading)
                } else {
                    None
                }
            } else {
                None
            }
        }
        RogStandard => {
            let b = if raw.len() == 65 && raw[0] == 0 {
                &raw[1..]
            } else {
                raw
            };
            if b.len() != 64 || b[0] != 0x12 || b[1] != 7 || b[4] > 100 {
                return None;
            }
            if b[4] == 0 && b[9] == 0 {
                return Some(Offline);
            }
            BatteryReading::verified(b[4], false).map(Reading)
        }
        Rog8k => {
            if !(21..=65).contains(&raw.len())
                || raw[0] != 3
                || raw[1] != 0x12
                || raw[2] != 7
                || raw[3] != 0
                || raw[4] != 0
                || raw[10] > 1
            {
                return None;
            }
            if raw[5] == 0 {
                return Some(Offline);
            }
            BatteryReading::verified(raw[5], raw[10] == 1).map(Reading)
        }
        X7 => {
            let b = if raw.len() == 65 && raw[0] == 0 {
                &raw[1..]
            } else {
                raw
            };
            if b.len() != 64
                || b[0] != 0x55
                || b[1] != 0x12
                || !(5..=60).contains(&b[2])
                || b[4] > 1
                || (b[7] & 0x0F) != 1
                || b[8] != 1
            {
                return None;
            }
            BatteryReading::verified(b[5], b[4] == 1).map(Reading)
        }
        Mchose4d => {
            if raw.len() != 64
                || raw[0] != 0x4D
                || raw[1] != 1
                || raw[2] != 1
                || !(14..=55).contains(&raw[3])
                || raw[4] != 0
                || raw[5] != 9
                || raw[6] != 0
                || raw[7] != 0
                || u16::from_le_bytes([raw[8], raw[9]]) != 0x3837
                || raw[19] > 1
            {
                return None;
            }
            let model_pid = u16::from_le_bytes([raw[10], raw[11]]);
            if !matches!(
                model_pid,
                0x1014
                    | 0x1018
                    | 0x4026
                    | 0x4028
                    | 0x4030
                    | 0x4031
                    | 0x4032
                    | 0x4033
                    | 0x4034
                    | 0x4037
                    | 0x4038
                    | 0x403A
                    | 0x403D
                    | 0x403F
                    | 0x4040
            ) {
                return None;
            }
            let len = raw[3] as usize;
            let xor = raw[2..8 + len].iter().fold(0u8, |a, &x| a ^ x);
            if xor != raw[8 + len] {
                return None;
            }
            if raw[20] == 0 {
                return Some(Offline);
            }
            BatteryReading::verified(raw[20], raw[19] == 1).map(Reading)
        }
        Incott => {
            let b = if raw.len() == 33 {
                if raw[8..].iter().any(|&x| x != 0) {
                    return None;
                }
                &raw[..8]
            } else {
                raw
            };
            if b.len() == 8 && b[0] == 9 {
                BatteryReading::verified(b[1] & 0x7F, false).map(Reading)
            } else {
                None
            }
        }
        RapooShort => {
            if raw.len() != 13 || raw[0] != 7 || (raw[1] & 0x0F) > 2 || raw[7] > 2 {
                return None;
            }
            if raw[7] == 0 {
                return Some(Offline);
            }
            BatteryReading::verified(raw[8], false).map(Reading)
        }
        DeluxPro => {
            if !(5..=64).contains(&raw.len())
                || raw[0] != 3
                || raw[2] != 0x40
                || raw[3] > 1
                || raw[4] == 0
                || raw[5..].iter().any(|&x| x != 0)
            {
                return None;
            }
            BatteryReading::verified(raw[4], false).map(Reading)
        }
        X23Pro => {
            if raw.len() != 32 || raw[0] != 4 || raw[1] > 1 || raw[5] > 2 {
                return None;
            }
            if raw[1] == 0 {
                return Some(Offline);
            }
            BatteryReading::verified(raw[4], false).map(Reading)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_mchose_a7_v2_and_mchose4d_and_wl83_and_scyrox() {
        // MCHOSE A7 V2 Ultra+ (100B -> 0x4021, conn=9, 88%, charging=1)
        let mut a7 = [0u8; 21];
        a7[0] = 0x11;
        a7[1] = 0xF9;
        let mut plain = [0u8; 19];
        plain[0..2].copy_from_slice(&0x3837u16.to_le_bytes());
        plain[2..4].copy_from_slice(&0x4021u16.to_le_bytes());
        plain[8] = 9;
        plain[9] = 88;
        plain[10] = 1;
        for i in 0..19 {
            a7[i + 2] = plain[i] ^ 0xFF;
        }
        let r = parse_mchose_a7_v2(&a7, 0x100B).unwrap();
        assert_eq!(r.level, 88);
        assert!(r.charging);

        // MHUB v2 0x4D (A7 V3 4033, 73%)
        let mut m4d = [0u8; 64];
        m4d[0] = 0x4D;
        m4d[1] = 1;
        m4d[2] = 1;
        m4d[3] = 16;
        m4d[5] = 9;
        m4d[8..10].copy_from_slice(&0x3837u16.to_le_bytes());
        m4d[10..12].copy_from_slice(&0x4033u16.to_le_bytes());
        m4d[19] = 0;
        m4d[20] = 73;
        m4d[24] = m4d[2..24].iter().fold(0u8, |a, &x| a ^ x);
        assert_eq!(
            decode(MouseFamily::Mchose4d, &m4d),
            Some(MouseDecodeResult::Reading(
                BatteryReading::verified(73, false).unwrap()
            ))
        );

        // WLmouse Feature83 offline (0xA0) vs online (0xA1, 55%)
        let mut wl = [0u8; 65];
        wl[1] = 0xA0;
        wl[4] = 2;
        wl[6] = 0x83;
        assert_eq!(decode(MouseFamily::Wl83, &wl), Some(MouseDecodeResult::Offline));
        wl[1] = 0xA1;
        wl[8] = 55;
        assert_eq!(
            decode(MouseFamily::Wl83, &wl),
            Some(MouseDecodeResult::Reading(
                BatteryReading::verified(55, false).unwrap()
            ))
        );

        // Scyrox (64B)
        let mut sc = [0u8; 64];
        sc[0] = 0x01;
        sc[1] = 46;
        sc[4] = 92;
        sc[5] = 1;
        sc[6] = 1;
        assert_eq!(
            decode(MouseFamily::Scyrox, &sc),
            Some(MouseDecodeResult::Reading(
                BatteryReading::verified(92, true).unwrap()
            ))
        );
    }

    #[test]
    fn decodes_rog8k_nordic54_and_cube_crc() {
        let cube_req = build_cube_req();
        assert_eq!(cube_req[0], 4);
        assert_eq!(cube_req[3], 0x1A);

        let mut rog8k = [0u8; 64];
        rog8k[0] = 3;
        rog8k[1] = 0x12;
        rog8k[2] = 7;
        rog8k[5] = 61;
        rog8k[10] = 1;
        assert_eq!(
            decode(MouseFamily::Rog8k, &rog8k),
            Some(MouseDecodeResult::Reading(
                BatteryReading::verified(61, true).unwrap()
            ))
        );

        let mut n54 = [0u8; 64];
        n54[0] = 8;
        n54[1] = 0x72;
        n54[2] = 0;
        n54[5] = 7;
        n54[6] = 1;
        n54[7] = 44;
        assert_eq!(
            decode(MouseFamily::Nordic54, &n54),
            Some(MouseDecodeResult::Reading(
                BatteryReading::verified(44, false).unwrap()
            ))
        );
    }
}
