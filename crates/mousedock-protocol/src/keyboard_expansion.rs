use mousedock_core::BatteryReading;

/// 键盘扩展协议大族（对应原版 `KeyboardExpansion.*.cs`）。
/// 覆盖 15+ 主流机械键盘协议族：
/// ATK HFD、黑爵 AK980/AK820 MAX (SonixRf32/Nova)、瓦尔基里 VK75/VK99/VK99 MAX/Ultra、
/// CHERRY、洛斐 Lofree、迈从 G87/G75 V2/K99/K99 V3/G98 V3 (MchoseBy/Glw/Qhw)、
/// VGN V98Pro V1~V4 / N75 Pro / VXE75 / S99 / ATK V75X、ROG Direct、
/// 艾石头 IROK / VGN Neon75 Turbo / Keycool K19 (Royuan/Relay)、狼途 Langtu、PMO WAVE 75 / Aurora 80。

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardFamily {
    AtkHfd,
    SonixRf32,
    Nova,
    Cherry,
    Lofree,
    MchoseBy,
    Glw,
    Qhw,
    Vgn,
    AtkV75,
    VgnV3,
    VgnV4,
    Exx,
    RogDirect,
    Irok,
    Neon,
    RoyuanLegacy,
    Relay,
    Langtu,
    Pmo,
    PmoCable,
}

fn eq_any_ci(product: &str, names: &[&str]) -> bool {
    let trimmed = product.trim();
    names.iter().any(|n| trimmed.eq_ignore_ascii_case(n))
}

pub fn is_pmo_cable_pid(pid: u16) -> bool {
    matches!(pid, 0x3004 | 0x3009 | 0x3012 | 0x302B)
}

pub fn pmo_model_name(pid: u16) -> Option<&'static str> {
    match pid {
        0x3004 => Some("PMO Aurora 80"),
        0x3008 => Some("PMO WAVE 75"),
        0x3009 => Some("PMO WAVE 75 RGB"),
        0x3012 => Some("PMO 80"),
        0x302B => Some("PMO P75"),
        _ => None,
    }
}

pub fn find_family(vid: u16, pid: u16, product: &str) -> Option<KeyboardFamily> {
    use KeyboardFamily::*;
    match (vid, pid) {
        (0x0C45, 0xFEFE) if eq_any_ci(product, &["AJAZZ AK980 2.4G", "AJAZZ AK980 PRO 2.4G"]) => {
            Some(SonixRf32)
        }
        (0x0C45, 0xFDFD) if eq_any_ci(product, &["2.4G Dongle"]) => Some(SonixRf32),
        (0x05AC, 0x024F) if eq_any_ci(product, &["AJAZZ AK820 MAX 2.4G"]) => Some(SonixRf32),
        (0x373B, 0x111E | 0x111F | 0x114D | 0x114E | 0x1151 | 0x1152 | 0x1231) => Some(AtkHfd),
        (0x05AC, 0x024F)
            if eq_any_ci(
                product,
                &[
                    "2.4G Dongle",
                    "F98Pro V3 Dongle",
                    "LT75PRO-2.4G",
                    "VK 75 Wireless Receiver",
                    "VK99Pro Wireless Receiver",
                ],
            ) =>
        {
            Some(Nova)
        }
        (0x0C45, 0xFEFE) if eq_any_ci(product, &["2.4G Dongle"]) => Some(Nova),
        (0x3151, 0x5026) | (0x374A, 0xA263 | 0xA278 | 0xA281) => Some(Relay),
        (0x3151, 0x5038) if !eq_any_ci(product, &["MonsGeek 2.4G Wireless Keyboard"]) => Some(Irok),
        (0x391D, 0x2A07) if eq_any_ci(product, &["VGN Neon75 Turbo2.4G"]) => Some(Neon),
        (0x3151, 0x502B) if eq_any_ci(product, &["2.4G Wireless Keyboard"]) => Some(Irok),
        (0x3151, 0x4015) => Some(RoyuanLegacy),
        (0x046A, 0x01E0 | 0x01DE) => Some(Cherry),
        (0x41E4, 0x2001)
            if eq_any_ci(
                product,
                &[
                    "MCHOSE 2.4G Wireless-G87",
                    "2.4G Wireless Receiver-G87",
                    "MCHOSE G87",
                    "MCHOSE 2.4G Wireless",
                    "MCHOSE 2.4G Wireless-G75_V2",
                    "2.4G Wireless Receiver-G75_V2",
                ],
            ) =>
        {
            Some(MchoseBy)
        }
        (0x3837, 0x201B)
            if eq_any_ci(
                product,
                &[
                    "MCHOSE 2.4G Wireless-G87_V2",
                    "2.4G Wireless Receiver-G87_V2",
                    "MCHOSE 2.4G Wireless",
                    "2.4G Wireless Receiver",
                ],
            ) =>
        {
            Some(MchoseBy)
        }
        (0x05AC, 0x024F)
            if eq_any_ci(
                product,
                &["MCHOSE 2.4G Wireless-K99", "2.4G Wireless Receiver-K99"],
            ) =>
        {
            Some(MchoseBy)
        }
        (0x3837, 0x3033)
            if eq_any_ci(
                product,
                &["MCHOSE K99 V3 2.4G", "MCHOSE G87 V2 2.4G", "MCHOSE G75 V2 2.4G"],
            ) =>
        {
            Some(Glw)
        }
        (0x3837, 0x1015) if eq_any_ci(product, &["MCHOSE G98 V3 2.4G"]) => Some(Qhw),
        (0x320F, 0x5088)
            if eq_any_ci(product, &["ATK V75X 2.4G Dongle", "VXE V75X 2.4G dongle"]) =>
        {
            Some(AtkV75)
        }
        (0x320F, 0x5088)
            if eq_any_ci(
                product,
                &[
                    "VGN V98 PRO 2.4G Dongle",
                    "VGN N75 PRO 2.4G Dongle",
                    "VXE V87 2.4G dongle",
                    "VGN V98pro V2 2.4G Dongle",
                    "VGN VXE75 2.4G Dongle",
                    "VGN S99 2.4G Dongle",
                ],
            ) =>
        {
            Some(Vgn)
        }
        (0x258A, 0x024F | 0x027F) if eq_any_ci(product, &["VGN V98pro V3 2.4G Dongle"]) => {
            Some(VgnV3)
        }
        (0x391D, 0x2A03) if eq_any_ci(product, &["VGN V98Pro V4 8K 2.4G Dongle"]) => Some(VgnV4),
        (0x391D, 0x2A04) if eq_any_ci(product, &["VGN V98Pro V4 1K 2.4G Dongle"]) => Some(VgnV4),
        (0x391D, 0x2A0A) if eq_any_ci(product, &["VGN V98Pro V4 8K TIMI"]) => Some(VgnV4),
        (0x372E, 0x10EB) | (0x258A, 0x02D8) => Some(Exx),
        (0x0B05, 0x1A85 | 0x1C24 | 0x1C25 | 0x196B) => Some(RogDirect),
        (0x388D, 0x0025) => Some(Lofree),
        (0x1A2C, 0x8FFF) => Some(Langtu),
        (0x36B0, 0x3002) => Some(Pmo),
        (0x36B0, p) if is_pmo_cable_pid(p) => Some(PmoCable),
        _ => None,
    }
}

// ── 编解码纯函数 ─────────────────────────────────────────────────────────────

pub fn decode_atk_hfd(raw: &[u8]) -> Option<BatteryReading> {
    let b = if raw.len() == 33 && raw[0] == 0 {
        &raw[1..]
    } else {
        raw
    };
    if b.len() != 32
        || b[0] != 2
        || b[1] != 0x96
        || b[2] != 0x24
        || b[3] > 100
        || b[4] > 1
        || b[3..].iter().all(|&x| x == 0)
    {
        return None;
    }
    // 外接供电时官方固件冻结百分比，严禁上报假电量
    if b[4] == 1 {
        return None;
    }
    BatteryReading::verified(b[3], false)
}

pub fn decode_nova(raw: &[u8], check_sum: bool) -> Option<BatteryReading> {
    let b = if (raw.len() == 33 || raw.len() == 65) && raw[0] == 0 {
        &raw[1..]
    } else {
        raw
    };
    if !(32..=64).contains(&b.len())
        || b[0] != 0x20
        || b[1] != 1
        || b[2] != 0
        || !(1..=100).contains(&b[3])
    {
        return None;
    }
    if check_sum {
        let sum = b[..b.len() - 1]
            .iter()
            .fold(0u8, |a, &x| a.wrapping_add(x));
        if sum != b[b.len() - 1] {
            return None;
        }
    }
    BatteryReading::verified(b[3], false)
}

pub fn decode_cherry(raw: &[u8]) -> Option<BatteryReading> {
    if !(11..=65).contains(&raw.len())
        || raw[0] != 4
        || raw[3] != 0x1A
        || raw[4] != 3
        || raw[5] != 0
        || raw[6] != 0
        || raw[7] != 0x55
        || !(1..=100).contains(&raw[8])
    {
        return None;
    }
    BatteryReading::verified(raw[8], false)
}

pub fn build_mchose_by_req(output_len: usize) -> Vec<u8> {
    let mut b = vec![0u8; output_len.max(20)];
    b[0] = 19;
    b[1] = 74;
    b[2] = 1;
    b[19] = 94;
    b
}

pub fn decode_mchose_by(raw: &[u8]) -> Option<BatteryReading> {
    if !(20..=65).contains(&raw.len()) || raw[20..].iter().any(|&x| x != 0) {
        return None;
    }
    let b = &raw[..20];
    let sum = b[..19].iter().fold(0u8, |a, &x| a.wrapping_add(x));
    if b[0] != 19
        || b[1] != 74
        || b[2] != 1
        || b[3] != 0
        || b[4] != 2
        || b[5] > 100
        || b[7..19].iter().any(|&x| x != 0)
        || b[19] != sum
        || (b[6] & 0x0F) > 1
        || (b[6] >> 4) > 1
    {
        return None;
    }
    // 高半字节为充电状态，低半字节为充满状态（0x01 表示已充满而非充电中）
    BatteryReading::verified(b[5], (b[6] >> 4) == 1)
}

pub fn build_vgn_v4_req(output_len: usize, report_id: u8) -> Vec<u8> {
    let mut pkt = vec![0u8; output_len.max(64)];
    pkt[0] = report_id;
    pkt[1] = 0x87;
    pkt[4] = 1;
    let sum = pkt[..63].iter().fold(0u8, |a, &x| a.wrapping_add(x));
    pkt[63] = 255u8.wrapping_sub(sum);
    pkt
}

pub fn decode_vgn_v4(raw: &[u8], report_id: u8, exx: bool) -> Option<BatteryReading> {
    if (raw.len() != 64 && raw.len() != 65)
        || raw[64..].iter().any(|&x| x != 0)
        || raw[0] != report_id
        || raw[1] != 0x87
        || raw[2] != 0
        || raw[4] != 1
        || raw[5] != 0
        || !(2..=56).contains(&raw[6])
        || raw[7] > 100
    {
        return None;
    }
    if exx && !matches!(raw[8], 0 | 1 | 16 | 17) {
        return None;
    }
    let charging = exx && (raw[8] & 0xF0) != 0;
    BatteryReading::verified(raw[7], charging)
}

pub fn decode_rog_direct(raw: &[u8], charging_known: bool) -> Option<BatteryReading> {
    let b = if raw.len() == 65 && raw[0] == 0 {
        &raw[1..]
    } else {
        raw
    };
    if b.len() != 64
        || b[0] != 0x12
        || b[1] != 1
        || b[5] > 100
        || b[8] > 1
        || b[2..].iter().all(|&x| x == 0)
    {
        return None;
    }
    BatteryReading::verified(b[5], charging_known && b[8] == 1)
}

pub fn decode_royuan(raw: &[u8], neon: bool) -> Option<BatteryReading> {
    if raw.len() != 65 || raw[0] != 0 {
        return None;
    }
    let b = &raw[1..];
    if b.iter().all(|&x| x == 0) || b[0] > 1 {
        return None;
    }
    if neon {
        if b[3] != 0 || b[5] > 1 || b[9] > 1 || !(1..=100).contains(&b[1]) {
            return None;
        }
        return BatteryReading::verified(b[1], b[9] == 1);
    }
    let (offline, level) = if b[3] > 1 { (b[4], b[2]) } else { (b[3], b[1]) };
    if offline != 0 || level > 100 {
        return None;
    }
    BatteryReading::verified(level, false)
}

pub fn decode_royuan_legacy(raw: &[u8]) -> Option<BatteryReading> {
    if raw.len() != 65 || raw[0] != 0 {
        return None;
    }
    let b = &raw[1..];
    if b[0] != 0 || b[2] != 0 || b[3] != 1 || !(1..=100).contains(&b[1]) || b[4..].iter().any(|&x| x != 0)
    {
        return None;
    }
    BatteryReading::verified(b[1], false)
}

pub fn decode_langtu(raw: &[u8]) -> Option<BatteryReading> {
    let b = if raw.len() == 65 && raw[0] == 0 {
        &raw[1..]
    } else {
        raw
    };
    if b.len() != 64
        || b[..5] != [0xAA, 0x55, 0xCC, 0x33, 0x0E]
        || b[5] > 100
        || (b[6] != 1 && b[6] != 3)
    {
        return None;
    }
    BatteryReading::verified(b[5], false)
}

pub fn build_glw_req(cmd: u8, offset: u16, count: u8) -> [u8; 65] {
    let mut pkt = [0u8; 65];
    pkt[1] = 0x55;
    pkt[2] = cmd;
    pkt[4] = count
        .wrapping_add((offset & 0xFF) as u8)
        .wrapping_add((offset >> 8) as u8);
    pkt[5] = count;
    pkt[6] = (offset & 0xFF) as u8;
    pkt[7] = (offset >> 8) as u8;
    pkt
}

pub fn glw_active_slot(basis: &[u8]) -> Option<usize> {
    if basis.len() != 56 || basis[0] > 3 {
        return None;
    }
    let mut sorted = [basis[2], basis[3], basis[4], basis[5]];
    sorted.sort_unstable();
    let ordered = sorted == [0, 1, 2, 3];
    if ordered && basis[1] > 4 {
        return None;
    }
    Some(if ordered {
        basis[2 + basis[0] as usize] as usize
    } else {
        basis[0] as usize
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_mchose_by_vgn_v4_nova_cherry_and_royuan() {
        // MCHOSE Report 19 (checksum + high-nibble charging)
        let mut by = [0u8; 20];
        by[0] = 19;
        by[1] = 74;
        by[2] = 1;
        by[4] = 2;
        by[5] = 84;
        by[6] = 0x10; // charging
        by[19] = by[..19].iter().fold(0u8, |a, &x| a.wrapping_add(x));
        let r = decode_mchose_by(&by).unwrap();
        assert_eq!(r.level, 84);
        assert!(r.charging);

        // VGN V4
        let mut v4 = [0u8; 64];
        v4[0] = 1;
        v4[1] = 0x87;
        v4[4] = 1;
        v4[6] = 10;
        v4[7] = 67;
        v4[8] = 0x10;
        let rv4 = decode_vgn_v4(&v4, 1, true).unwrap();
        assert_eq!(rv4.level, 67);
        assert!(rv4.charging);

        // Nova / Sonix AK820 MAX checksum
        let mut nv = [0u8; 32];
        nv[0] = 0x20;
        nv[1] = 1;
        nv[3] = 58;
        nv[31] = nv[..31].iter().fold(0u8, |a, &x| a.wrapping_add(x));
        assert_eq!(decode_nova(&nv, true).unwrap().level, 58);

        // Royuan Neon
        let mut ry = [0u8; 65];
        ry[2] = 91; // b[1]
        ry[10] = 1; // b[9] charging
        let rry = decode_royuan(&ry, true).unwrap();
        assert_eq!(rry.level, 91);
        assert!(rry.charging);
    }
}
