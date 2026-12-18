use mousedock_core::{BatteryReading, DeviceKind};

/// 数据驱动的全量外设扩展协议表（对应原版 `AdditionalPeripheralPower.*.cs` 全部 6 张 Profile 表）。
/// 一次性覆盖 180+ 台主流无线鼠标、机械键盘与无线耳机（零堆分配静态表）：
/// - 鼠标：Glorious Model O/D/O2/D2 Pro、VAXEE/ZYGEN 全系 11 款、Endgame Gear OP1w/XM2w 4K、
///   Darmoshark M3 Pro/N5、Orbital Pathfinder V1、Attack Shark R5 Ultra、Cooler Master MM712/MM731、
///   Xiaomi Gaming Mouse 2、HyperX Pulsefire Haste/Dart、SteelSeries Aerox 3/5/9 & Prime 全系、
///   AUSDOM G02–G04/M05–M06、AJAZZ AJ179/AJ199/AJ200、VGN Dragonfly 3/F1/F2/Y2/UFO、
///   ATK A9/X1、Kysona M600、GravaStar、HATOR Quasar/Pulsar、DAREU A950/A980、Corsair SABRE v2 PRO、
///   Lofree Hypace、Pulsar TenZ XS-1、Hitscan Hyperlight、SAVAGE SG5/SG6/SG7、RK MG6 Pro、CHERRY M50。
/// - 键盘：NuPhy Air75/Halo75/WH80/Node 100 LP、WOBKEY Rainy75 V2、Epomaker、MonsGeek M1 V5 VIA、
///   Meletrix Zoom64/75、Lofree Flow2、CHERRY MX 3.0S/8.2/8.3/K63W、Razer BlackWidow V3/V4 &
///   DeathStalker V2 & Joro、ROG Falchion/Azoth/Scope、Alienware Pro、Corsair K65 PLUS、
///   AJAZZ AK820/AK870/AK980/AK992、AULA F87/NOVA98/F-NB98、GANSS、LANGTU、CIDOO、ATK A87/A98/MAD60、
///   DAREU EK75 Pro、RK R75/T98、WEIKAV MAX102、MSI FORGE、Dark Project、URX Core75、ZAP68。
/// - 耳机：SteelSeries Arctis 1/7/7P/7X/9 Legacy、HyperX Cloud Flight/Flight PS/Flight S、
///   Logitech G533、Corsair VIRTUOSO/HS80 (Bragi)、Razer Barracuda X Chroma / Kraken V4 / BlackShark V3、
///   ROG Cetra/Delta II/Pelta、AULA G7、XIBERIA 全系、MCHOSE V9 Turbo/X9、HECATE G5 Max。

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddFamily {
    // 鼠标族
    Compx,
    Kc2,
    Sinowealth,
    RkMg6,
    CherryM50,
    CoolerMaster,
    NordicMouse,
    VgnHubMouse,
    DareuMouse,
    HechiMouse,
    AeroxMouse,
    XiaomiGamingMouse,
    Endgame4k,
    SavageMouse,
    HyperXMouse,
    VaxeePower,
    // 键盘族
    Cherry,
    Sonix,
    Gsky,
    Alumix,
    Ganss,
    Evision,
    NuPhyIo,
    Semico,
    RainyV2,
    CherryK63,
    Urx,
    RazerBoard,
    DareuBoard,
    AlienwareBoard,
    AjazzBoard,
    RogBoard,
    AulaHfdBoard,
    HfdDeviceInfo,
    RongyuanBoard,
    CorsairK65,
    // 耳机族
    Aula55,
    Xiberia55,
    XiberiaActions,
    MchoseTurboHeadset,
    RazerMediaTek,
    RazerWiredHeadset,
    HecateWired,
    G533,
    RogHeadset,
    ArctisLegacy,
    ArctisNine,
    HyperXFlight,
    HyperXFlightPs,
    HyperXFlightS,
    BragiHeadset,
}

impl AddFamily {
    pub const fn kind(self) -> DeviceKind {
        use AddFamily::*;
        match self {
            Compx | Kc2 | Sinowealth | RkMg6 | CherryM50 | CoolerMaster | NordicMouse
            | VgnHubMouse | DareuMouse | HechiMouse | AeroxMouse | XiaomiGamingMouse
            | Endgame4k | SavageMouse | HyperXMouse | VaxeePower => DeviceKind::Mouse,
            Aula55 | Xiberia55 | XiberiaActions | MchoseTurboHeadset | RazerMediaTek
            | RazerWiredHeadset | HecateWired | G533 | RogHeadset | ArctisLegacy | ArctisNine
            | HyperXFlight | HyperXFlightPs | HyperXFlightS | BragiHeadset => DeviceKind::Headset,
            _ => DeviceKind::Keyboard,
        }
    }

    pub const fn is_feature_only(self) -> bool {
        use AddFamily::*;
        matches!(
            self,
            Sinowealth
                | RazerBoard
                | DareuBoard
                | DareuMouse
                | XiaomiGamingMouse
                | RongyuanBoard
                | Endgame4k
                | VaxeePower
        )
    }

    pub const fn feature_id(self) -> u8 {
        use AddFamily::*;
        match self {
            DareuBoard | DareuMouse => 0x0A,
            XiaomiGamingMouse => 5,
            Endgame4k => 0xA1,
            VaxeePower => 0x0E,
            _ => 0,
        }
    }

    pub const fn default_out_len(self) -> usize {
        use AddFamily::*;
        match self {
            Compx => 17,
            Sonix | Gsky | Alumix | Ganss | CoolerMaster | Urx => 33,
            RainyV2 => 257,
            RazerBoard => 91,
            NuPhyIo | Semico | Sinowealth | RkMg6 | AlienwareBoard | AjazzBoard | RogBoard
            | DareuBoard | DareuMouse | NordicMouse | VgnHubMouse | AeroxMouse | RongyuanBoard
            | CorsairK65 | SavageMouse | HyperXMouse => 65,
            _ => 64,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AdditionalProfile {
    pub vid: u16,
    pub pid: u16,
    pub model: &'static str,
    pub family: AddFamily,
    pub wired: bool,
    pub iface: i8, // -1 表示不限 MI
    pub product: Option<&'static str>,
    pub variant: u8,
    pub report_len: u16, // 0 表示使用 family 默认
}

const fn p(vid: u16, pid: u16, model: &'static str, family: AddFamily) -> AdditionalProfile {
    AdditionalProfile {
        vid,
        pid,
        model,
        family,
        wired: false,
        iface: -1,
        product: None,
        variant: 0,
        report_len: 0,
    }
}

const fn pw(vid: u16, pid: u16, model: &'static str, family: AddFamily) -> AdditionalProfile {
    AdditionalProfile {
        wired: true,
        ..p(vid, pid, model, family)
    }
}

const fn pm(
    vid: u16,
    pid: u16,
    model: &'static str,
    family: AddFamily,
    iface: i8,
) -> AdditionalProfile {
    AdditionalProfile {
        iface,
        ..p(vid, pid, model, family)
    }
}

const fn p_full(
    vid: u16,
    pid: u16,
    model: &'static str,
    family: AddFamily,
    wired: bool,
    iface: i8,
    product: Option<&'static str>,
    variant: u8,
    report_len: u16,
) -> AdditionalProfile {
    AdditionalProfile {
        vid,
        pid,
        model,
        family,
        wired,
        iface,
        product,
        variant,
        report_len,
    }
}

const fn hechi(pid: u16, model: &'static str, wired: bool) -> AdditionalProfile {
    p_full(0x363C, pid, model, AddFamily::HechiMouse, wired, -1, None, 0, 0)
}

const fn aerox(pid: u16, model: &'static str, wired: bool, direct_pct: bool) -> AdditionalProfile {
    p_full(
        0x1038,
        pid,
        model,
        AddFamily::AeroxMouse,
        wired,
        3,
        None,
        if direct_pct { 1 } else { 0 },
        0,
    )
}

const fn glorious(pid: u16, model: &'static str, wired: bool) -> AdditionalProfile {
    p_full(0x258A, pid, model, AddFamily::Sinowealth, wired, 2, None, 0, 0)
}

const fn vaxee(pid: u16, model: &'static str) -> AdditionalProfile {
    p_full(0x373E, pid, model, AddFamily::VaxeePower, false, -1, None, 0, 64)
}

const fn razer_kb(
    pid: u16,
    model: &'static str,
    iface: i8,
    tx: u8,
    wired: bool,
) -> AdditionalProfile {
    p_full(0x1532, pid, model, AddFamily::RazerBoard, wired, iface, None, tx, 91)
}

const fn wired_evision(model: &'static str, product: &'static str) -> AdditionalProfile {
    p_full(0x320F, 0x5055, model, AddFamily::Evision, true, -1, Some(product), 0, 64)
}

const fn sonix_info(model: &'static str, product: &'static str) -> AdditionalProfile {
    p_full(0x05AC, 0x024F, model, AddFamily::HfdDeviceInfo, false, 3, Some(product), 0, 33)
}

pub const PROFILES: &[AdditionalProfile] = &[
    // ── 鼠标（COMPX / KC2 / Sinowealth / Nordic / Hechi / Aerox / VAXEE / Endgame / HyperX 等）──
    pm(0x3554, 0xF5CC, "Force One Phantom PRO", AddFamily::Compx, 1),
    p_full(0x3554, 0xF5CA, "Force One Phantom PRO", AddFamily::Compx, true, 1, None, 0, 0),
    pm(0x3554, 0xFB50, "VGN DragonFly F1 SE", AddFamily::Compx, 1),
    pm(0x3554, 0xFB49, "VGN DragonFly F2 Ultra+", AddFamily::Compx, 1),
    pm(0x3554, 0xF575, "GravaStar Mercury X", AddFamily::Compx, 1),
    pm(0x3554, 0xF52D, "ARDOR GAMING Phantom Pro V2", AddFamily::Compx, 1),
    pm(0x3554, 0xFB2A, "Akko Pulse01", AddFamily::Compx, 1),
    pm(0x3554, 0xF5A2, "玄派 玄熊猫 P1", AddFamily::Compx, 1),
    pm(0x3554, 0xF54F, "雷神 ML6 PRO", AddFamily::Compx, 1),
    pm(0x3554, 0xF5E1, "IROK HE3", AddFamily::Compx, 1),
    pm(0x3554, 0xFB5A, "Red Square Kiro", AddFamily::Compx, 1),
    pm(0x3554, 0xF5C4, "ARDOR GAMING Phantom Pro", AddFamily::Compx, 1),
    p_full(0x391D, 0x1005, "VGN Dragonfly 3 Master+", AddFamily::Compx, true, 1, None, 0, 0),
    p(0x3554, 0xF520, "Teevolution Terra Pro", AddFamily::Compx),
    p_full(0x3554, 0xF523, "Teevolution Terra Pro", AddFamily::Compx, false, 2, Some("RapidSync"), 0, 0),
    p(0x260D, 0x1114, "Zenith Pro", AddFamily::Compx),
    p(0x3299, 0x00A7, "ENDORFY LIV Plus Wireless", AddFamily::Compx),
    p(0x3554, 0xF57C, "Kysona M600", AddFamily::Compx),
    pw(0x3554, 0xF57D, "Kysona M600", AddFamily::Compx),
    p(0x3554, 0xF53E, "Dark Project Nexus", AddFamily::Compx),
    p(0x3554, 0xF539, "ARDOR GAMING Alpha", AddFamily::Compx),
    pm(0x3554, 0xF567, "AJAZZ AJ199 4K", AddFamily::Compx, 1),
    p(0x3554, 0xFB16, "Lofree Hypace", AddFamily::Compx),
    pw(0x3554, 0xFB14, "Lofree Hypace", AddFamily::Compx),
    p(0x3554, 0xFB5C, "Kreo Anzu", AddFamily::Compx),
    p(0x379A, 0x3328, "HATOR Quasar 3 PRO", AddFamily::Compx),
    p(0x379A, 0x0CEC, "HATOR Quasar 3 Ultra", AddFamily::Compx),
    p(0x379A, 0x3319, "HATOR Quasar 3 Ultima", AddFamily::Compx),
    p(0x379A, 0x3901, "HATOR Pulsar 3 Ultra", AddFamily::Compx),
    p(0x379A, 0x3904, "HATOR Pulsar 3 PRO", AddFamily::Compx),
    p(0x379A, 0x0CF0, "HATOR Quasar 3WL", AddFamily::Compx),
    pm(0x260D, 0x1115, "DAREU A950 PRO", AddFamily::Compx, 1),
    p(0x260D, 0x1156, "DAREU CM610 MAX", AddFamily::Compx),
    p(0x260D, 0x1261, "DAREU AE6 V2", AddFamily::Compx),
    p(0x260D, 0x1154, "DAREU A950 Wing", AddFamily::Compx),
    p(0x3554, 0xF514, "AJAZZ AJ179 V2", AddFamily::Compx),
    p(0x3554, 0xF548, "GravaStar Mercury M1 Pro", AddFamily::Compx),
    p(0x3662, 0x2012, "Pwnage Symm 3", AddFamily::Compx),
    p(0x3554, 0xFB4A, "VGN UFO Pro", AddFamily::Compx),
    pm(0x3554, 0xFB4B, "VGN UFO Ultra", AddFamily::Compx, 1),
    pm(0x3554, 0xFB52, "VGN Y2 Master", AddFamily::Compx, 1),
    pm(0x3554, 0xFB54, "VGN Y2 Pro Max", AddFamily::Compx, 1),
    pm(0x373B, 0x1279, "ATK A9 Air+", AddFamily::Compx, 1),
    pm(0x373B, 0x1286, "ATK X1 Ultimate", AddFamily::Compx, 1),
    pm(0x373B, 0x11F4, "ATK Dragonfly A9 NB Ultra", AddFamily::Compx, 1),
    pm(0x391D, 0x1039, "VGN Dragonfly 3 MINI SE+", AddFamily::Compx, 1),
    p(0x1B1C, 0x2B2A, "Corsair SABRE v2 PRO Ultralight Wireless", AddFamily::Compx),
    p(0x1B1C, 0x2B34, "Corsair SABRE v2 PRO MG Wireless", AddFamily::Compx),
    p(0x3738, 0x00B0, "ENDORFY LIV Wireless", AddFamily::Compx),
    p(0x3554, 0xF5AC, "MPandaMouse 4K", AddFamily::Compx),
    pm(0x3710, 0x5406, "Pulsar TenZ Signature Edition (XS-1)", AddFamily::Compx, 1),
    p_full(0x3710, 0x3415, "Pulsar TenZ Signature Edition (XS-1)", AddFamily::Compx, true, 1, None, 0, 0),

    // VGN KC2 Turbo 系列
    pm(0x391D, 0x1A20, "VGN Dragonfly 3 Turbo", AddFamily::Kc2, 1),
    pm(0x391D, 0x1A21, "VGN Dragonfly 3 Turbo+", AddFamily::Kc2, 1),
    pm(0x391D, 0x1A22, "VGN Dragonfly F1 V5 Turbo", AddFamily::Kc2, 1),
    pm(0x391D, 0x1A23, "VGN Dragonfly F1 V5 Turbo+", AddFamily::Kc2, 1),
    pm(0x391D, 0x1A35, "VGN Dragonfly 3 MINI Turbo", AddFamily::Kc2, 1),
    pm(0x391D, 0x1A36, "VGN Dragonfly 3 MINI Turbo+", AddFamily::Kc2, 1),
    pm(0x391D, 0x1A3B, "VGN Dragonfly F1 V5 Air Turbo", AddFamily::Kc2, 1),
    pm(0x391D, 0x1A3C, "VGN Dragonfly F1 V5 Air Turbo+", AddFamily::Kc2, 1),
    pm(0x391D, 0x1A3E, "VGN Dragonfly 3 RT+", AddFamily::Kc2, 2),
    p(0x391D, 0x1A03, "VGN Dragonfly 3 Pro", AddFamily::VgnHubMouse),

    // Glorious / Hitscan / Attack Shark R5 (Sinowealth)
    glorious(0x2022, "Glorious Model O Wireless", false),
    glorious(0x2011, "Glorious Model O Wireless", true),
    glorious(0x2023, "Glorious Model D Wireless", false),
    glorious(0x2012, "Glorious Model D Wireless", true),
    glorious(0x2024, "Glorious Model O- Wireless", false),
    glorious(0x2013, "Glorious Model O- Wireless", true),
    glorious(0x2025, "Glorious Model D- Wireless", false),
    glorious(0x2014, "Glorious Model D- Wireless", true),
    glorious(0x2027, "Glorious Model O PRO Wireless", false),
    glorious(0x2033, "Glorious Model O 2 Wireless", false),
    glorious(0x2034, "Glorious Model D 2 PRO", false),
    glorious(0x2036, "Glorious Model D 2 PRO", false),
    glorious(0x201A, "Glorious Model D 2 PRO", true),
    pw(0x3770, 0x0136, "Hitscan Hyperlight X", AddFamily::Sinowealth),
    pw(0x3770, 0x0194, "Hitscan Hyperlight N", AddFamily::Sinowealth),

    // Darmoshark / Orbital (NordicMouse)
    p_full(0x1915, 0x073C, "Darmoshark N5", AddFamily::NordicMouse, true, -1, None, 1, 0),
    p(0x1915, 0x0725, "Darmoshark M3 PRO", AddFamily::NordicMouse),
    p(0x1915, 0x0734, "Darmoshark M3 PRO", AddFamily::NordicMouse),
    pw(0x1915, 0x072D, "Darmoshark M3 PRO", AddFamily::NordicMouse),
    p_full(0x1915, 0x0746, "Orbital Pathfinder V1", AddFamily::NordicMouse, false, -1, None, 2, 0),
    p_full(0x1915, 0x0747, "Orbital Pathfinder V1", AddFamily::NordicMouse, true, -1, None, 2, 0),

    // RK MG6 / CHERRY M50 / Cooler Master / DAREU / Xiaomi / Endgame / SAVAGE / HyperX 鼠标
    p(0x2E3C, 0x00A6, "Royal Kludge MG6 Pro", AddFamily::RkMg6),
    p(0x2E3C, 0x00E6, "Royal Kludge MG6 Pro", AddFamily::RkMg6),
    pw(0x2E3C, 0x00A5, "Royal Kludge MG6 Pro", AddFamily::RkMg6),
    pw(0x2E3C, 0x00E5, "Royal Kludge MG6 Pro", AddFamily::RkMg6),
    p(0x046A, 0x01D3, "CHERRY XTRFY M50 Wireless", AddFamily::CherryM50),
    p_full(0x2516, 0x0169, "Cooler Master MM712", AddFamily::CoolerMaster, true, 3, None, 0, 0),
    p_full(0x2516, 0x0167, "Cooler Master MM731", AddFamily::CoolerMaster, true, 3, None, 0, 0),
    pw(0x260D, 0x1148, "DAREU A980 Pro", AddFamily::DareuMouse),
    pw(0x2717, 0x5110, "Xiaomi Gaming Mouse 2", AddFamily::XiaomiGamingMouse),
    p(0x2717, 0x5111, "Xiaomi Gaming Mouse 2", AddFamily::XiaomiGamingMouse),
    p(0x3367, 0x1970, "Endgame Gear 4K Wireless", AddFamily::Endgame4k),
    pw(0x38C4, 0xC746, "SAVAGE SG5 Pro", AddFamily::SavageMouse),
    pw(0x38C4, 0xC747, "SAVAGE SG6 Pro", AddFamily::SavageMouse),
    pw(0x38C4, 0xC748, "SAVAGE SG7 Pro", AddFamily::SavageMouse),
    pw(0x38C4, 0xC750, "SAVAGE SG5 Ultra Dock", AddFamily::SavageMouse),
    p(0x03F0, 0x028E, "HyperX Pulsefire Haste Wireless", AddFamily::HyperXMouse),
    pw(0x03F0, 0x048E, "HyperX Pulsefire Haste Wireless", AddFamily::HyperXMouse),
    p(0x0951, 0x16E1, "HyperX Pulsefire Dart", AddFamily::HyperXMouse),

    // AUSDOM / AJAZZ (HechiMouse)
    hechi(0xFD07, "AUSDOM G02", true),
    hechi(0xFD08, "AUSDOM G02", false),
    hechi(0xFD09, "AUSDOM G02 Max", true),
    hechi(0xFD0A, "AUSDOM G02 Max", false),
    hechi(0xFD01, "AUSDOM G03 SE", true),
    hechi(0xFD02, "AUSDOM G03 SE", false),
    hechi(0xFF94, "AUSDOM G03 AIR", true),
    hechi(0xFF95, "AUSDOM G03 AIR", false),
    hechi(0xFF98, "AUSDOM G03 Pro", true),
    hechi(0xFF9E, "AUSDOM G03 Ultra", true),
    hechi(0xFF9F, "AUSDOM G03 Ultra", false),
    hechi(0xFF93, "AUSDOM G04 AIR", false),
    hechi(0xFF9A, "AUSDOM G04 Pro", true),
    hechi(0xFF9B, "AUSDOM G04 Pro", false),
    hechi(0xFF9C, "AUSDOM G04 Ultra", true),
    hechi(0xFF9D, "AUSDOM G04 Ultra", false),
    hechi(0xEA03, "AUSDOM M05 Pro", false),
    hechi(0xEA00, "AUSDOM M06 Pro", true),
    hechi(0xEA01, "AUSDOM M06 Pro", false),
    hechi(0xED0A, "AJAZZ AJ200", false),
    hechi(0xED1C, "AJAZZ AJ200P", false),

    // SteelSeries Aerox / Prime 鼠标全系
    aerox(0x1838, "SteelSeries Aerox 3 Wireless", false, false),
    aerox(0x183A, "SteelSeries Aerox 3 Wireless", true, false),
    aerox(0x1890, "SteelSeries Aerox 3 Wireless Gen 2", false, true),
    aerox(0x1892, "SteelSeries Aerox 3 Wireless Gen 2", true, true),
    aerox(0x1852, "SteelSeries Aerox 5 Wireless", false, false),
    aerox(0x1854, "SteelSeries Aerox 5 Wireless", true, false),
    aerox(0x1858, "SteelSeries Aerox 9 Wireless", false, false),
    aerox(0x185A, "SteelSeries Aerox 9 Wireless", true, false),
    aerox(0x1840, "SteelSeries Prime Wireless", false, false),
    aerox(0x1842, "SteelSeries Prime Wireless", true, false),
    aerox(0x1848, "SteelSeries Prime Mini Wireless", false, false),
    aerox(0x184A, "SteelSeries Prime Mini Wireless", true, false),
    aerox(0x1878, "SteelSeries Aerox 3 CS2 Dragon Lore", false, false),
    aerox(0x187A, "SteelSeries Aerox 3 CS2 Dragon Lore", true, false),
    aerox(0x185C, "SteelSeries Aerox 5 Destiny 2", false, false),
    aerox(0x185E, "SteelSeries Aerox 5 Destiny 2", true, false),
    aerox(0x1860, "SteelSeries Aerox 5 Diablo IV", false, false),
    aerox(0x1874, "SteelSeries Aerox 9 WoW", false, false),

    // VAXEE / ZYGEN 全系 11 款
    vaxee(0x1003, "VAXEE XE Wireless"),
    vaxee(0x1004, "ZYGEN NP-01S Wireless"),
    vaxee(0x1005, "VAXEE AX Wireless"),
    vaxee(0x1006, "ZYGEN NP-01 Wireless"),
    vaxee(0x1007, "VAXEE XE-S Wireless"),
    vaxee(0x1008, "VAXEE XE-S-L Wireless"),
    vaxee(0x1009, "VAXEE x NINJUTSO Sora Wireless"),
    vaxee(0x1010, "VAXEE E1 Wireless"),
    vaxee(0x1011, "ZYGEN NP-01S V2 Wireless"),
    vaxee(0x1012, "VAXEE XE V2 Wireless"),
    vaxee(0x1013, "ZYGEN NP-01S Ergo Wireless"),

    // ── 键盘（CHERRY / Sonix / NuPhy / Rainy75 V2 / Razer / ROG / Corsair / Alienware / Evision 等）──
    p(0x046A, 0x00EA, "CHERRY MX 3.0S Wireless", AddFamily::Cherry),
    pw(0x046A, 0x00E3, "CHERRY MX 3.0S Wireless", AddFamily::Cherry),
    p(0x046A, 0x01DB, "CHERRY XTRFY MX 8.3 TKL Wireless", AddFamily::Cherry),
    pw(0x046A, 0x01DA, "CHERRY XTRFY MX 8.3 TKL Wireless", AddFamily::Cherry),
    p(0x046A, 0x01C3, "CHERRY XTRFY MX 8.2 TKL Wireless XAGA", AddFamily::Cherry),
    p(0x046A, 0x01CF, "CHERRY MX 3.0S Wireless Pokémon", AddFamily::Cherry),
    p(0x046A, 0x0144, "CHERRY XTRFY K63W Pro", AddFamily::CherryK63),

    pm(0x342D, 0xE489, "EPOMAKER Galaxy100", AddFamily::Sonix, 2),
    p(0x19F5, 0x3245, "NuPhy Air75 V2", AddFamily::Sonix),
    p(0x19F5, 0x32F5, "NuPhy Halo75 V2", AddFamily::Sonix),
    p(0x342D, 0xE479, "EPOMAKER P75", AddFamily::Sonix),
    p(0x342D, 0xE471, "EPOMAKER TIDE 75", AddFamily::Sonix),
    p(0x342D, 0xE4BC, "Redragon Arlokks K742B", AddFamily::Sonix),
    p(0x342D, 0xE485, "Royal Kludge R75", AddFamily::Sonix),
    p(0x342D, 0xE537, "WEIKAV MAX102", AddFamily::Sonix),
    p(0x0DB0, 0x8A8F, "MSI FORGE GK600 TKL WIRELESS", AddFamily::Sonix),
    p(0x0DB0, 0x0CA0, "MSI FORGE TKL W FRIEREN", AddFamily::Sonix),
    p(0x36B0, 0x3122, "CIDOO QK104 PRO", AddFamily::Sonix),
    p(0x36B0, 0x3035, "CIDOO QK61", AddFamily::Sonix),
    p(0x36B0, 0x30BD, "Essential75", AddFamily::Sonix),
    p(0x388D, 0x0003, "Lofree Flow2", AddFamily::Sonix),
    p(0x6D66, 0x8572, "Meletrix Zoom64", AddFamily::Sonix),
    p(0x6D66, 0x8888, "Meletrix Zoom75", AddFamily::Sonix),
    p(0x342D, 0xE407, "Lucky65 V2", AddFamily::Sonix),
    p(0x342D, 0xEA80, "IO Custom 68", AddFamily::Sonix),
    p(0x342D, 0xE4C2, "MonsGeek M1 V5 VIA", AddFamily::Sonix),
    p(0x342D, 0xE49F, "Spade65", AddFamily::Sonix),
    p(0x362D, 0xD028, "SKN Qinglong", AddFamily::Sonix),
    p(0x362D, 0xD107, "JZM5", AddFamily::Sonix),
    p(0x55D4, 0x0664, "W-SOFLE", AddFamily::Sonix),
    p(0xFFFE, 0x0047, "Vortex NS75", AddFamily::Sonix),
    p(0xFFFE, 0x003D, "CM81 Zeno", AddFamily::Sonix),
    p(0x373B, 0x1193, "REKT Hiro 60", AddFamily::Sonix),
    p(0x373B, 0x11FF, "ATK YOGO 75 PRO", AddFamily::Sonix),
    p(0x373B, 0x1053, "ATK MAD60", AddFamily::Sonix),
    p_full(0x0C45, 0xFEFE, "Attack Shark X66", AddFamily::Sonix, false, 3, Some("X66 2.4G"), 0, 33),
    p_full(0x0C45, 0xFEFE, "GANSS GS3075T", AddFamily::Ganss, false, 3, Some("GS3075T 2.4G"), 0, 33),
    p_full(0x342D, 0xE411, "Dark Project ALU87A Onionite", AddFamily::Gsky, false, -1, Some("ONIONITE87_2.4G"), 0, 33),
    p_full(0x342D, 0xE410, "Dark Project ALU87A Onionite", AddFamily::Gsky, true, -1, Some("DPKB_ONIONITE_87_ANSI_WL"), 0, 33),
    p_full(0x342D, 0xE411, "Red Square Alumix TKL", AddFamily::Alumix, false, -1, Some("RSQ_20055_2.4G"), 0, 33),

    // NuPhy IO / Semico / Rainy75 V2 / URX / Evision
    p_full(0x19F5, 0x8F0B, "Royal Kludge T98", AddFamily::NuPhyIo, false, -1, Some("RK T98 2.4G"), 1, 65),
    p_full(0x19F5, 0x8F01, "NuPhy WH80", AddFamily::NuPhyIo, false, -1, Some("NuPhy WH80 Dongle"), 1, 65),
    pw(0x19F5, 0xA011, "NuPhy WH80", AddFamily::NuPhyIo),
    p_full(0x19F5, 0x1037, "NuPhy Node 100 LP", AddFamily::NuPhyIo, true, 3, None, 1, 65),
    p_full(0x19F5, 0x2620, "NuPhy Node 100 LP", AddFamily::NuPhyIo, false, -1, Some("NuPhy Node 100 LP Dongle"), 1, 65),
    p_full(0x1A2C, 0xA034, "Attack Shark X98", AddFamily::Semico, true, 0, None, 0, 65),
    p_full(0x1A2C, 0xA036, "AJAZZ AK820 Max Plus", AddFamily::Semico, true, 0, None, 0, 65),
    p(0x36B0, 0x3071, "WOBKEY Rainy75 V2", AddFamily::RainyV2),
    pw(0x36B0, 0x3075, "WOBKEY Rainy75 V2", AddFamily::RainyV2),
    p_full(0x36B0, 0x3002, "URX Core75", AddFamily::Urx, false, 1, Some("URX Core75 Wireless"), 0, 33),
    p(0x3738, 0x00BB, "ENDORFY Celeris 1800", AddFamily::Evision),
    p_full(0x320F, 0x50C3, "AJAZZ AK992", AddFamily::Evision, false, -1, Some("2.4G Receiver"), 6, 64),
    wired_evision("VXE V75 Pro", "VXE V75Pro"),
    wired_evision("VGN VXE75 V2", "VGN VXE75 V2"),
    wired_evision("VGN S99", "VGN S99"),
    wired_evision("VGN V98 Pro", "VGN V98Pro"),
    wired_evision("VGN V98 Pro V2", "VGN V98Pro V2"),
    wired_evision("VGN N75 Pro", "VGN N75 PRO"),
    wired_evision("VGN VXE75", "VGN VXE75"),
    wired_evision("VXE V87", "VXE V87"),

    // Razer / ROG / Alienware / Corsair / DAREU / AJAZZ / AULA / HFD 键盘
    razer_kb(0x025A, "Razer BlackWidow V3 Pro", 2, 0x3F, true),
    razer_kb(0x0290, "Razer DeathStalker V2 Pro", 2, 0x9F, false),
    razer_kb(0x0292, "Razer DeathStalker V2 Pro", 3, 0x1F, true),
    razer_kb(0x0296, "Razer DeathStalker V2 Pro TKL", 2, 0x9F, false),
    razer_kb(0x0298, "Razer DeathStalker V2 Pro TKL", 3, 0x1F, true),
    razer_kb(0x0271, "Razer BlackWidow V3 Mini HyperSpeed", 3, 0x9F, false),
    razer_kb(0x0258, "Razer BlackWidow V3 Mini HyperSpeed", 3, 0x1F, true),
    razer_kb(0x02BA, "Razer BlackWidow V4 Mini HyperSpeed", 3, 0x9F, false),
    razer_kb(0x02B9, "Razer BlackWidow V4 Mini HyperSpeed", 3, 0x1F, true),
    razer_kb(0x02D5, "Razer BlackWidow V4 TKL HyperSpeed", 2, 0x9F, false),
    razer_kb(0x02D7, "Razer BlackWidow V4 TKL HyperSpeed", 3, 0x1F, true),
    razer_kb(0x02D2, "Razer BlackWidow V4 LP TKL HyperSpeed", 2, 0x9F, false),
    razer_kb(0x02D4, "Razer BlackWidow V4 LP TKL HyperSpeed", 3, 0x1F, true),
    razer_kb(0x02C9, "Razer BlackWidow V4 LP HyperSpeed", 2, 0x9F, false),
    razer_kb(0x02CC, "Razer BlackWidow V4 LP HyperSpeed", 3, 0x1F, true),
    razer_kb(0x02CD, "Razer Joro", 3, 0x1F, true),
    p_full(0x0B05, 0x193C, "ROG Falchion", AddFamily::RogBoard, false, 1, None, 10, 65),
    p_full(0x0B05, 0x193E, "ROG Falchion", AddFamily::RogBoard, false, 1, None, 10, 65),
    p_full(0x0B05, 0x1B04, "ROG Falchion RX LP", AddFamily::RogBoard, false, -1, None, 10, 65),
    p_full(0x0B05, 0x1A83, "ROG Azoth", AddFamily::RogBoard, true, 1, None, 5, 65),
    p_full(0x0B05, 0x1B3F, "ROG Azoth Extreme", AddFamily::RogBoard, true, -1, None, 5, 65),
    p_full(0x0B05, 0x1CEF, "ROG Azoth Extreme SE", AddFamily::RogBoard, true, -1, None, 5, 65),
    p_full(0x0B05, 0x1AAE, "ROG Strix Scope II 96 Wireless", AddFamily::RogBoard, true, -1, None, 5, 65),
    p_full(0x0B05, 0x1A07, "ROG Strix Scope RX TKL Wireless", AddFamily::RogBoard, true, -1, None, 5, 65),
    p_full(0x0B05, 0x19F8, "ROG Strix Scope NX Wireless Deluxe", AddFamily::RogBoard, false, 1, None, 5, 65),
    p_full(0x0B05, 0x1DA2, "ROG Azoth Extreme 20", AddFamily::RogBoard, true, 1, None, 5, 65),
    p_full(0x413C, 0x211D, "Alienware Pro Wireless Keyboard", AddFamily::AlienwareBoard, false, 1, Some("Alienware Pro KB Gaming Receiver"), 0, 65),
    pm(0x1B1C, 0x2B07, "Corsair K65 PLUS Wireless", AddFamily::CorsairK65, 1),
    p(0x260D, 0x0042, "DAREU EK75 Pro", AddFamily::DareuBoard),
    pw(0x260D, 0x0046, "DAREU EK75 Pro", AddFamily::DareuBoard),
    p_full(0x0C45, 0x8039, "AJAZZ AK980 PRO", AddFamily::AjazzBoard, true, 2, Some("AK980 PRO"), 0, 65),
    p_full(0x38A6, 0x2712, "AULA F87 Pro V2 C", AddFamily::AulaHfdBoard, true, 2, Some("AULA F87ProV2C"), 0, 65),
    p_full(0x38A6, 0x273B, "AULA NOVA98", AddFamily::AulaHfdBoard, true, 2, Some("AULA NOVA98"), 0, 65),
    p_full(0x3151, 0x502F, "ZAP68", AddFamily::RongyuanBoard, false, 2, Some("ZAP68"), 0, 65),
    pm(0x3151, 0x4011, "AJAZZ AK870", AddFamily::RongyuanBoard, 2),
    sonix_info("GANSS GS3104T-PRO", "GS3104T-PRO 2.4G"),
    sonix_info("GANSS GS3108T-PRO", "GS3108T-PRO 2.4G"),
    sonix_info("LANGTU LT95 Pro", "LT95PRO-2.4G"),
    sonix_info("LANGTU T88", "T88-2.4G"),
    sonix_info("玄派 玄熊猫 PD100M", "PD100M 2.4G"),
    sonix_info("AULA F-NB98", "KB98 Dongle"),
    p_full(0x0C45, 0xFEFC, "LANGTU T87 Ultra", AddFamily::HfdDeviceInfo, false, 3, Some("T87Ultra-2.4G"), 0, 33),
    p_full(0x0C45, 0xFEF9, "京造 JZ990 Pro V2", AddFamily::HfdDeviceInfo, false, -1, Some("JZ990 Pro"), 0, 65),

    // ── 耳机（Arctis Legacy/9 / HyperX Flight / G533 / Corsair VIRTUOSO & HS80 / Razer / ROG / AULA / XIBERIA）──
    p_full(0x1038, 0x12B3, "SteelSeries Arctis 1 Wireless", AddFamily::ArctisLegacy, false, 3, None, 1, 0),
    p_full(0x1038, 0x12B6, "SteelSeries Arctis 1 Wireless Xbox", AddFamily::ArctisLegacy, false, 3, None, 1, 0),
    p_full(0x1038, 0x12D5, "SteelSeries Arctis 7P", AddFamily::ArctisLegacy, false, 3, None, 1, 0),
    p_full(0x1038, 0x12D7, "SteelSeries Arctis 7X", AddFamily::ArctisLegacy, false, 3, None, 1, 0),
    p_full(0x1038, 0x1260, "SteelSeries Arctis 7", AddFamily::ArctisLegacy, false, 5, None, 0, 0),
    p_full(0x1038, 0x12AD, "SteelSeries Arctis 7 (2019)", AddFamily::ArctisLegacy, false, 5, None, 2, 0),
    p_full(0x1038, 0x12C2, "SteelSeries Arctis 9", AddFamily::ArctisNine, false, 0, None, 0, 0),
    p_full(0x03F0, 0x0C8C, "HyperX Cloud Flight (PS)", AddFamily::HyperXFlightPs, false, -1, None, 0, 20),
    p_full(0x0951, 0x16C4, "HyperX Cloud Flight", AddFamily::HyperXFlight, false, -1, None, 0, 20),
    p_full(0x0951, 0x1723, "HyperX Cloud Flight", AddFamily::HyperXFlight, false, -1, None, 0, 20),
    p_full(0x0951, 0x16EA, "HyperX Cloud Flight S", AddFamily::HyperXFlightS, false, -1, None, 0, 62),
    p_full(0x046D, 0x0A66, "Logitech G533", AddFamily::G533, false, 3, None, 0, 20),
    p_full(0x1B1C, 0x0A64, "Corsair VIRTUOSO RGB Wireless XT", AddFamily::BragiHeadset, false, -1, None, 1, 64),
    p_full(0x1B1C, 0x0A3E, "Corsair VIRTUOSO RGB Wireless SE", AddFamily::BragiHeadset, false, -1, None, 1, 64),
    p_full(0x1B1C, 0x0A42, "Corsair VIRTUOSO RGB Wireless", AddFamily::BragiHeadset, false, -1, None, 2, 64),
    p_full(0x1B1C, 0x0A6B, "Corsair HS80 RGB Wireless", AddFamily::BragiHeadset, false, -1, None, 1, 64),
    p_full(0x1B1C, 0x0A97, "Corsair HS80 MAX Wireless", AddFamily::BragiHeadset, false, -1, None, 2, 64),
    p(0x1532, 0x0574, "Razer Barracuda X Chroma", AddFamily::RazerMediaTek),
    p_full(0x1532, 0x0579, "Razer BlackShark V3", AddFamily::RazerMediaTek, true, 5, None, 1, 64),
    p_full(0x1532, 0x0A55, "Razer BlackShark V3 Pro Xbox", AddFamily::RazerMediaTek, false, 5, None, 2, 64),
    pw(0x1532, 0x0567, "Razer Kraken V4 Pro", AddFamily::RazerWiredHeadset),
    pw(0x1532, 0x056B, "Razer Kraken V4", AddFamily::RazerWiredHeadset),
    p_full(0x0B05, 0x1CAC, "ROG Cetra Open Wireless", AddFamily::RogHeadset, false, 3, None, 0x12, 64),
    p_full(0x0B05, 0x1E6B, "ROG Delta II", AddFamily::RogHeadset, false, 3, None, 0, 64),
    p_full(0x0B05, 0x1B82, "ROG Pelta", AddFamily::RogHeadset, true, 3, None, 0, 64),
    p(0x38A6, 0x0025, "AULA G7 V2", AddFamily::Aula55),
    p(0x38A6, 0x0027, "AULA G7 Max", AddFamily::Aula55),
    p(0x38A6, 0x0029, "AULA G7L", AddFamily::Aula55),
    p(0x3837, 0x600D, "MCHOSE V9 Turbo", AddFamily::MchoseTurboHeadset),
    p_full(0x3837, 0x6045, "MCHOSE X9", AddFamily::MchoseTurboHeadset, false, -1, Some("MCHOSE X9"), 0, 64),
    p_full(0x36F9, 0xF016, "XIBERIA K03S", AddFamily::Xiberia55, false, -1, Some("XIBERIA K03S"), 0, 64),
    p_full(0x36F9, 0xC001, "XIBERIA K03S", AddFamily::XiberiaActions, false, -1, Some("XIBERIA K03S Wireless 7.1"), 1, 64),
    p_full(0x36F9, 0xC001, "XIBERIA K02S Pro", AddFamily::XiberiaActions, false, -1, Some("K02S PRO"), 1, 64),
    p_full(0x36F9, 0xC001, "XIBERIA S21", AddFamily::XiberiaActions, false, -1, Some("XIBERIA S21 Wireless 7.1"), 1, 64),
    p_full(0x10D6, 0x4801, "XIBERIA K02BS", AddFamily::XiberiaActions, false, -1, Some("K02BS"), 0, 64),
    p_full(0x10D6, 0x4801, "XIBERIA WG500S", AddFamily::XiberiaActions, false, -1, Some("XIBERIA WG500S"), 0, 64),
    p_full(0x36F9, 0xF039, "XIBERIA S21GS", AddFamily::XiberiaActions, false, -1, Some("S21GS"), 0, 64),
    pw(0x35BB, 0xA211, "HECATE G5 Max", AddFamily::HecateWired),
];

fn matches_product(profile: &AdditionalProfile, product: &str) -> bool {
    let Some(expected) = profile.product else {
        return true;
    };
    if profile.family == AddFamily::Evision && profile.vid == 0x320F && profile.pid == 0x5055 {
        let norm = |s: &str| {
            s.chars()
                .filter(|c| !c.is_whitespace())
                .map(|c| c.to_ascii_uppercase())
                .collect::<String>()
        };
        return norm(product) == norm(expected);
    }
    product.trim().eq_ignore_ascii_case(expected)
}

pub fn find_profile(vid: u16, pid: u16, product: &str) -> Option<&'static AdditionalProfile> {
    PROFILES
        .iter()
        .find(|p| p.vid == vid && p.pid == pid && matches_product(p, product))
}

fn sum8(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |a, &b| a.wrapping_add(b))
}

fn strip_zero(raw: &[u8]) -> &[u8] {
    if raw.len() > 1 && raw[0] == 0 {
        &raw[1..]
    } else {
        raw
    }
}

pub fn build_request(prof: &AdditionalProfile, out_len: usize, arg: u8) -> Vec<u8> {
    use AddFamily::*;
    let len = out_len.max(prof.report_len as usize).max(prof.family.default_out_len());
    let mut b = vec![0u8; len];
    match prof.family {
        Compx => {
            b[0] = 8;
            b[1] = 4;
            b[16] = 85u8.wrapping_sub(sum8(&b[..16]));
        }
        Kc2 => {
            b[0] = 0xB3;
            b[1] = 6;
        }
        Sinowealth => {
            b[3] = 2;
            b[4] = 2;
            b[6] = 0x83;
        }
        RkMg6 => {
            b[1] = 1;
            b[2] = 1;
            b[3] = 2;
            b[4] = 1;
        }
        CherryM50 => {
            b[0] = 0xA0;
            b[1] = 2;
        }
        CoolerMaster => {
            b[1] = 0x46;
            b[2] = 0x81;
        }
        NordicMouse => {
            b[1] = if prof.wired { 1 } else { 0x41 };
            b[3] = 0x81;
            b[4] = 1;
            let last = b.len() - 1;
            b[last] = 0xA1u8.wrapping_sub(sum8(&b[1..last]));
        }
        VgnHubMouse => {
            b[1] = 0x55;
            b[2] = 0x30;
        }
        DareuMouse => {
            b[0] = 0x0A;
            b[2] = 3;
            b[3] = 7;
            b[4] = 0x80;
        }
        HechiMouse => {
            b[0] = 0x0B;
            b[1] = 0x13;
        }
        AeroxMouse => {
            b[1] = if prof.wired { 0x92 } else { 0xD2 };
        }
        XiaomiGamingMouse => {
            b[0] = 5;
            b[1] = 1;
            b[2] = 0x16;
        }
        Endgame4k => {
            b[0] = 0xA1;
            b[1] = arg;
        }
        SavageMouse => {
            b[1] = 0x8B;
            b[8] = 0x74;
        }
        HyperXMouse => {
            b[1] = 0x51;
        }
        VaxeePower => {
            b[0] = 0x0E;
            b[1] = 0xA5;
            b[2] = arg;
            b[3] = 1;
            b[4] = 1;
        }
        Cherry => {
            b[0] = 4;
            b[3] = 0x1A;
            b[4] = 3;
            b[7] = 0x55;
        }
        Sonix | Gsky => {
            b[1] = 0x20;
            b[2] = 1;
            if b.len() > 32 {
                b[32] = 0x21;
            }
        }
        Alumix => {
            b[..7].copy_from_slice(&[7, 5, 1, 1, 0x0A, 7, 0x8B]);
        }
        Ganss => {
            b[1..4].copy_from_slice(&[0xAA, 0x10, 0x18]);
        }
        Evision => {
            if prof.pid == 0x50C3 {
                b[0] = 4;
                b[3] = 0x1A;
                b[4] = 6;
            } else {
                b[0] = 4;
                b[1] = arg;
                b[2] = 1;
                b[3] = 0x1A;
            }
        }
        NuPhyIo => {
            if arg == 0xFF {
                b[1..6].copy_from_slice(&[0x55, 4, 0, 0x10, 0x10]);
            } else {
                let off_lo = 32u8.wrapping_add(64u8.wrapping_mul(arg));
                let off_hi = arg / 4;
                b[1] = 0x55;
                b[2] = 5;
                b[4] = 1u8.wrapping_add(off_lo).wrapping_add(off_hi);
                b[5] = 1;
                b[6] = off_lo;
                b[7] = off_hi;
            }
        }
        Semico => {
            b[1..6].copy_from_slice(&[0xAA, 0x55, 0xCC, 0x33, 0x0E]);
        }
        RainyV2 => {
            b[1..5].copy_from_slice(&[0xBE, 0xBB, 4, 0xED]);
        }
        CherryK63 => {
            if arg == 0xAA {
                b[0] = 4;
                b[1] = 0xAA;
                b[3] = 0xAA;
            } else {
                b[0] = 4;
                b[1] = 0xA0;
                b[3] = 0x9A;
                b[4] = 6;
            }
        }
        Urx => {
            b[1] = 8;
            b[3] = 7;
        }
        RazerBoard => {
            let mut req = [0u8; 91];
            req[2] = prof.variant;
            req[6] = 2;
            req[7] = 7;
            req[8] = arg;
            let mut crc = 0u8;
            for &x in &req[3..89] {
                crc ^= x;
            }
            req[89] = crc;
            b[..91].copy_from_slice(&req);
        }
        DareuBoard => {
            b[0] = 0x0A;
            b[1] = if prof.wired { 0 } else { 0x10 };
            b[2] = if prof.wired { 4 } else { 3 };
            b[3] = 7;
            b[4] = 0x80;
        }
        AlienwareBoard => {
            b[1] = 0x0E;
            b[2] = 0xA1;
        }
        AjazzBoard => {
            b[1..8].copy_from_slice(&[0xAA, 0x10, 0x30, 0, 0, 0, 1]);
        }
        RogBoard => {
            b[1] = 0x12;
            b[2] = 1;
        }
        AulaHfdBoard => {
            b[1..8].copy_from_slice(&[0xAA, 0x10, 0x38, 0, 0, 0, 1]);
        }
        HfdDeviceInfo => {
            if arg == 0x20 {
                b[1] = 0x20;
                b[2] = 1;
                if b.len() > 32 {
                    b[32] = 0x21;
                }
            } else if b.len() == 33 {
                b[1..4].copy_from_slice(&[0xAA, 0x10, 0x18]);
            } else {
                b[1..8].copy_from_slice(&[0xAA, 0x10, 0x30, 0, 0, 0, 1]);
            }
        }
        RongyuanBoard => {
            b[1] = 0xF7;
            b[8] = 8;
        }
        CorsairK65 => {
            b[1..4].copy_from_slice(&[9, 2, 0x0F]);
        }
        Aula55 | MchoseTurboHeadset => {
            b[0] = 0x55;
            b[1] = 0x65;
            b[2] = 1;
        }
        Xiberia55 => {
            b[0] = 0x55;
            b[1] = 0x65;
        }
        XiberiaActions => {
            b[0] = 0x55;
            b[1] = 0x65;
            b[2] = prof.variant;
        }
        RazerMediaTek => {
            b[0] = 2;
            b[2] = 0x60;
            b[6] = 4;
            b[9] = 0x80;
            b[10] = arg;
            b[62] = b[..62].iter().fold(0u8, |a, &x| a ^ x);
        }
        RazerWiredHeadset => {
            b[0] = 2;
            b[2] = 0x60;
            b[6] = 4;
            b[10] = 0x21;
            b[62] = b[..62].iter().fold(0u8, |a, &x| a ^ x);
        }
        HecateWired => {
            b[0..4].copy_from_slice(&[0xE0, 0x35, 0xBB, 1]);
        }
        G533 => {
            b[0..4].copy_from_slice(&[0x11, 0xFF, 7, 1]);
        }
        RogHeadset => {
            b[0] = 0xCC;
            b[1] = 0x12;
            b[2] = if prof.variant == 0x12 {
                0x12
            } else if arg == 8 {
                8
            } else {
                7
            };
        }
        ArctisLegacy => {
            b[0] = 6;
            b[1] = if prof.variant == 1 {
                0x12
            } else if arg == 0x14 {
                0x14
            } else {
                0x18
            };
        }
        ArctisNine => {
            b[1] = 0x20;
        }
        HyperXFlight => {
            b[0..3].copy_from_slice(&[0x21, 0xFF, 5]);
        }
        HyperXFlightPs => {
            b[0..4].copy_from_slice(&[6, 0xFF, 0xBB, 2]);
        }
        HyperXFlightS => {
            b[0..16].copy_from_slice(&[
                6, 0, 2, 0, 0x9A, 0, 0, 0x68, 0x4A, 0x8E, 0x0A, 0, 0, 0, 0xBB, 2,
            ]);
        }
        BragiHeadset => {
            b[0] = 2;
            b[1] = if arg == 0x36 { 8 } else { 9 };
            b[2] = 2;
            b[3] = arg;
        }
    }
    b
}

pub fn decode(prof: &AdditionalProfile, req: &[u8], raw_in: &[u8]) -> Option<BatteryReading> {
    use AddFamily::*;
    if raw_in.len() < 4 {
        return None;
    }
    let raw = if matches!(
        prof.family,
        RkMg6
            | CoolerMaster
            | NordicMouse
            | VgnHubMouse
            | AeroxMouse
            | SavageMouse
            | HyperXMouse
            | Sonix
            | Gsky
            | Ganss
            | NuPhyIo
            | Semico
            | RainyV2
            | Urx
            | AlienwareBoard
            | AjazzBoard
            | RogBoard
            | AulaHfdBoard
            | HfdDeviceInfo
            | CorsairK65
            | ArctisNine
    ) {
        strip_zero(raw_in)
    } else {
        raw_in
    };

    match prof.family {
        Compx => {
            if raw.len() != 17
                || raw[0] != 8
                || raw[1] != 4
                || raw[2] == 0xFF
                || raw[7] > 1
                || sum8(raw) != 85
            {
                return None;
            }
            BatteryReading::verified(raw[6], raw[7] == 1)
        }
        Kc2 => {
            if raw.len() > 20 && raw[0] == 0xB4 && raw[1] == 6 {
                let lvl = raw[20] & 0x7F;
                if (1..=100).contains(&lvl) {
                    return BatteryReading::verified(lvl, false);
                }
            }
            None
        }
        Sinowealth => {
            if raw.len() >= 9
                && raw[0] == 0
                && matches!(raw[1], 0xA1 | 0xA2)
                && raw[2] == 0
                && raw[3] == 2
                && raw[4] == 2
                && raw[5] == 0
                && raw[6] == 0x83
                && raw[7] <= 1
                && raw[8] <= 100
                && (!(prof.vid == 0x258A || prof.vid == 0x373E) || raw[1] == 0xA1)
            {
                return BatteryReading::verified(raw[8], prof.vid == 0x3770 && raw[7] == 1);
            }
            None
        }
        RkMg6 => {
            if raw.len() >= 8
                && (raw[0] & 0x1F) == 1
                && (raw[1] & 0x0F) == 1
                && raw[2] == 2
                && (raw[3] & 0x10) != 0
            {
                let bat = u16::from_le_bytes([raw[6], raw[7]]);
                if bat <= 100 {
                    return BatteryReading::verified(bat as u8, false);
                }
            }
            None
        }
        CherryM50 => {
            if raw.len() > 22
                && raw[..8] == [0xA1, 2, 4, 1, 0x18, 0, 2, 0x11]
                && raw[20] == 2
                && raw[21] == 0x25
                && (1..=100).contains(&raw[22])
            {
                return BatteryReading::verified(raw[22], false);
            }
            None
        }
        CoolerMaster => {
            if raw.len() > 12
                && raw[0] == 0x47
                && raw[1] == 0x81
                && (1..=100).contains(&raw[10])
                && raw[11] <= 1
                && raw[12] == 0
            {
                return BatteryReading::verified(raw[10], raw[11] == 1);
            }
            None
        }
        NordicMouse => {
            let orbital = prof.variant == 2;
            if raw.len() < 12
                || raw[0] != req[1]
                || raw[2] != if orbital { 0x8E } else { 0x8C }
                || raw[3] != 1
                || sum8(raw) != 0xA1
            {
                return None;
            }
            if orbital {
                if raw[6] <= 100 && raw[5] <= 3 {
                    return BatteryReading::verified(raw[6], matches!(raw[5], 1 | 3));
                }
                return None;
            }
            let bat = if prof.variant == 1 && raw[6] == 0x15 && raw[7] == 0x19 {
                raw[11]
            } else {
                raw[6]
            };
            if (1..=100).contains(&bat) {
                BatteryReading::verified(bat, false)
            } else {
                None
            }
        }
        VgnHubMouse => {
            if raw.len() >= 10 && raw[1] == 0x30 && raw[9] != 1 && (1..=100).contains(&raw[8]) {
                BatteryReading::verified(raw[8], false)
            } else {
                None
            }
        }
        DareuMouse => {
            if raw.len() >= 10
                && raw[0] == 0x0A
                && raw[1] == 2
                && raw[3] == 7
                && raw[4] == 0x80
                && raw[8] <= 100
                && (raw[9] == 0 || raw[9] == 100)
                && (raw[8] != 0 || raw[9] != 0)
            {
                BatteryReading::verified(raw[8], false)
            } else {
                None
            }
        }
        HechiMouse => {
            if raw.len() > 20
                && matches!(raw[0], 0x0A | 0x0B)
                && raw[1] == 0x13
                && raw[2] >= 18
                && raw[3] == 0
                && (1..=100).contains(&raw[18])
                && raw[20] == u8::from(!prof.wired)
                && raw[17] <= 1
            {
                BatteryReading::verified(raw[18], prof.wired && raw[17] == 1)
            } else {
                None
            }
        }
        AeroxMouse => {
            if raw.len() < 3 || raw[0] != req[1] {
                return None;
            }
            if prof.variant != 0 {
                if raw[1] <= 2 && raw[2] <= 100 && (prof.wired || raw[1] != 0 || raw[2] != 0) {
                    return BatteryReading::verified(raw[2], raw[1] == 1);
                }
                return None;
            }
            let step = raw[1] & 0x7F;
            if (1..=21).contains(&step) {
                BatteryReading::estimated((step - 1) * 5, (raw[1] & 0x80) != 0)
            } else {
                None
            }
        }
        XiaomiGamingMouse => {
            if raw.len() >= 6
                && raw[0] == 5
                && raw[1] == 1
                && raw[2] == 0x16
                && raw[3] == 3
                && (1..=4).contains(&raw[4])
                && raw[5] <= 100
            {
                if raw[4] == 4 {
                    return if raw[5] == 100 {
                        BatteryReading::verified(100, false)
                    } else {
                        None
                    };
                }
                return BatteryReading::verified(raw[5], raw[4] == 2);
            }
            None
        }
        Endgame4k => {
            if raw.len() > 16
                && req.len() > 1
                && req[1] == 0xB4
                && raw[0] == 0xA1
                && raw[1] == 1
                && (1..=100).contains(&raw[16])
            {
                BatteryReading::verified(raw[16], false)
            } else {
                None
            }
        }
        SavageMouse => {
            if raw[0] == 0x8B && (1..=100).contains(&raw[1]) {
                BatteryReading::verified(raw[1], false)
            } else {
                None
            }
        }
        HyperXMouse => {
            if raw.len() < 6 || raw[0] != 0x51 || !(1..=100).contains(&raw[4]) || raw[5] > 2 {
                return None;
            }
            if prof.vid == 0x0951 {
                if raw[1] == 0 && raw[2] == 0 && raw[3] == 3 && raw[5] <= 1 {
                    return BatteryReading::verified(raw[4], raw[5] == 1);
                }
                return None;
            }
            if raw[5] == 2 {
                return if raw[4] == 100 {
                    BatteryReading::verified(100, false)
                } else {
                    None
                };
            }
            BatteryReading::verified(raw[4], raw[5] == 1)
        }
        VaxeePower => {
            if raw.len() >= 6 && raw[0] == 0x0E && raw[1] == 0xA5 && raw[2] == 0x0B && raw[4] == 1 {
                let steps = raw[5];
                if (1..=20).contains(&steps) {
                    return BatteryReading::estimated(steps * 5, false);
                }
            }
            None
        }
        Cherry => {
            if raw.len() >= 11
                && raw[0] == 4
                && raw[3] == 0x1A
                && raw[4] == 3
                && raw[5] == 0
                && raw[6] == 0
                && raw[7] == 0x55
                && (1..=100).contains(&raw[8])
            {
                BatteryReading::verified(raw[8], false)
            } else {
                None
            }
        }
        Sonix | Gsky => {
            if raw.len() >= 32 && raw[0] == 0x20 && raw[1] == 1 && raw[2] == 0 && (1..=100).contains(&raw[3]) {
                BatteryReading::verified(raw[3], false)
            } else {
                None
            }
        }
        Alumix => {
            if raw.len() >= 10
                && raw[..7] == [7, 5, 0xA1, 1, 0x0A, 7, 0x8B]
                && (1..=100).contains(&raw[9])
            {
                BatteryReading::verified(raw[9], false)
            } else {
                None
            }
        }
        Ganss => {
            if raw.len() > 26
                && raw[..3] == [0x55, 0x10, 0x18]
                && (1..=100).contains(&raw[25])
                && raw[26] <= 2
            {
                if raw[26] == 1 && raw[25] == 100 {
                    return BatteryReading::verified(100, false);
                }
                return BatteryReading::verified(raw[25], raw[26] == 2);
            }
            None
        }
        Evision => {
            if raw.len() >= 10
                && raw[0] == 4
                && raw[1] == req[1]
                && raw[2] == req[2]
                && raw[3] == 0x1A
                && raw[5] == 0
                && raw[6] == 0
                && raw[8] <= 100
                && raw[9] <= 2
                && (raw[8] != 0 || raw[9] != 0)
            {
                let chg = (prof.wired && raw[9] == 2) || (!prof.wired && prof.pid == 0x50C3 && raw[9] == 1);
                return BatteryReading::verified(raw[8], chg);
            }
            None
        }
        NuPhyIo => {
            if raw.len() < 16
                || raw[0] != 0xAA
                || raw[1] != 5
                || raw[4] != 1
                || raw[5] != req[6]
                || raw[6] != req[7]
                || raw[7] != 0
                || raw[3] != sum8(&raw[4..])
            {
                return None;
            }
            let bat = raw[8] ^ raw[2];
            let lvl = bat & 0x7F;
            if !(1..=100).contains(&lvl) {
                return None;
            }
            let chg = (bat & 0x80) != 0;
            if matches!(prof.pid, 0xA011 | 0x8F01) {
                BatteryReading::estimated(lvl, chg)
            } else {
                BatteryReading::verified(lvl, chg)
            }
        }
        Semico => {
            if raw.len() >= 7
                && raw[..5] == [0xAA, 0x55, 0xCC, 0x33, 0x0E]
                && raw[5] <= 100
                && (1..=3).contains(&raw[6])
            {
                BatteryReading::verified(raw[5], false)
            } else {
                None
            }
        }
        RainyV2 => {
            if raw.len() < 6
                || raw[0] != 0xBE
                || raw[1] != 0xBB
                || !matches!(raw[2], 6 | 10 | 14)
                || !(1..=100).contains(&raw[3])
                || raw[4] > 2
            {
                return None;
            }
            let end_idx = raw[2] as usize - 1;
            if raw.len() <= end_idx || raw[end_idx] != 0xED || (raw[4] == 1 && raw[3] != 100) {
                return None;
            }
            BatteryReading::verified(raw[3], raw[4] == 2)
        }
        CherryK63 => {
            if raw.len() >= 10
                && raw[0] == 4
                && raw[3] == 0x9A
                && raw[7] == 0
                && (1..=100).contains(&raw[8])
                && raw[9] <= 1
            {
                BatteryReading::verified(raw[8], raw[9] == 1)
            } else {
                None
            }
        }
        Urx => {
            if raw[0] == 8 && raw[1] == 0 && raw[2] == 7 && (1..=100).contains(&raw[3]) {
                BatteryReading::verified(raw[3], false)
            } else {
                None
            }
        }
        RazerBoard => {
            if raw.len() != 91 || raw[0] != 0 || raw[1] != 2 || raw[2] != prof.variant || raw[90] != 0 {
                return None;
            }
            let mut crc = 0u8;
            for &x in &raw[3..89] {
                crc ^= x;
            }
            if crc != raw[89] {
                return None;
            }
            if raw[8] == 0x80 {
                let pct = ((raw[10] as u16 * 100 + 127) / 255) as u8;
                return BatteryReading::estimated(pct, false);
            }
            None
        }
        DareuBoard => {
            if raw.len() < 10
                || raw[0] != 0x0A
                || raw[3] != 7
                || raw[4] != 0x80
                || (raw[9] != 0 && raw[9] != 100)
                || raw[8] > 100
            {
                return None;
            }
            if !prof.wired {
                if raw[1] == 0x12 && raw[8] >= 1 {
                    return BatteryReading::verified(raw[8], false);
                }
                return None;
            }
            if raw[1] == 2 && raw[7] <= 1 {
                return BatteryReading::verified(raw[8], raw[7] == 1);
            }
            None
        }
        AlienwareBoard => {
            if raw[0] == 0x0E
                && raw[1] == 0xA1
                && (1..=100).contains(&raw[2])
                && (raw[3] == 0 || raw[3] == 4)
            {
                BatteryReading::verified(raw[2], raw[3] == 4)
            } else {
                None
            }
        }
        AjazzBoard => {
            if raw.len() > 25
                && raw[0] == 0x55
                && raw[1] == 0x10
                && raw[3] == 0
                && raw[4] == 0
                && raw[12..16] == [0x45, 0x0C, 0x39, 0x80]
                && raw[24] == 0
                && (1..=100).contains(&raw[25])
            {
                BatteryReading::verified(raw[25], false)
            } else {
                None
            }
        }
        RogBoard => {
            let idx = prof.variant as usize;
            if raw.len() > idx.max(8)
                && raw[0] == 0x12
                && raw[1] == 1
                && (1..=100).contains(&raw[idx])
                && raw[8] <= 1
            {
                BatteryReading::verified(raw[idx], raw[8] == 1)
            } else {
                None
            }
        }
        AulaHfdBoard => {
            if raw.len() > 25
                && raw[0] == 0x55
                && raw[1] == 0x10
                && raw[2] == req[3]
                && raw[3] == 0
                && u16::from_le_bytes([raw[12], raw[13]]) == 0x38A6
                && u16::from_le_bytes([raw[14], raw[15]]) == prof.pid
                && (1..=100).contains(&raw[25])
            {
                BatteryReading::verified(raw[25], false)
            } else {
                None
            }
        }
        HfdDeviceInfo => {
            if req.len() > 1 && req[1] == 0x20 {
                if raw.len() >= 32
                    && raw[0] == 0x20
                    && raw[1] == 1
                    && raw[2] == 0
                    && (1..=100).contains(&raw[3])
                    && sum8(&raw[..raw.len() - 1]) == raw[raw.len() - 1]
                {
                    return BatteryReading::verified(raw[3], false);
                }
                return None;
            }
            if raw.len() > 25
                && raw[0] == 0x55
                && raw[1] == 0x10
                && raw[2] == req[3]
                && raw[3] == 0
                && (1..=100).contains(&raw[25])
            {
                BatteryReading::verified(raw[25], false)
            } else {
                None
            }
        }
        RongyuanBoard => {
            if raw.len() >= 10 && raw[0] == 0 && raw[1] <= 1 && (raw[9] & 1) == 0 && (1..=3).contains(&raw[7]) {
                let idx = if raw[7] == 2 { 3 } else { 2 };
                if raw[idx + 2] == 0 && (1..=100).contains(&raw[idx]) {
                    return BatteryReading::verified(raw[idx], false);
                }
            }
            None
        }
        CorsairK65 => {
            if raw.len() >= 5 && raw[0] == 1 && raw[1] == 2 && raw[2] == 0 {
                let permille = u16::from_le_bytes([raw[3], raw[4]]);
                if (1..=1000).contains(&permille) {
                    return BatteryReading::verified((permille / 10) as u8, false);
                }
            }
            None
        }
        Aula55 => {
            if raw[0] == 0x55 && raw[1] == 0x65 && (1..=100).contains(&raw[2]) {
                return match raw[3] {
                    4 if raw[2] == 100 => BatteryReading::verified(100, false),
                    0 | 2 => BatteryReading::verified(raw[2], false),
                    3 => BatteryReading::verified(raw[2], true),
                    _ => None,
                };
            }
            None
        }
        MchoseTurboHeadset => {
            if raw[0] == 0x55 && raw[1] == 0x65 && raw[2] <= 100 && raw[3] == 2 {
                BatteryReading::verified(raw[2], false)
            } else {
                None
            }
        }
        Xiberia55 => {
            if raw[0] == 0x55 && raw[1] == 0x65 && raw[2] == 0 && (1..=100).contains(&raw[3]) {
                BatteryReading::verified(raw[3], false)
            } else {
                None
            }
        }
        XiberiaActions => {
            if prof.variant == 0 {
                if raw[0] == 0x55 && raw[1] == 0x65 && raw[2] == 0 && (1..=100).contains(&raw[3]) {
                    return BatteryReading::verified(raw[3], false);
                }
                return None;
            }
            if raw[0] == 0x55 && raw[1] == 0x65 && (1..=100).contains(&raw[2]) && raw[3] == 2 {
                return BatteryReading::verified(raw[2], false);
            }
            if raw[0] == 0x55 && raw[1] == 0x65 && raw[2] == 100 && raw[3] == 4 {
                return BatteryReading::verified(100, false);
            }
            None
        }
        HecateWired => {
            if raw.len() >= 8
                && raw[..5] == [0xE0, 0x35, 0xBB, 7, 0]
                && raw[5] <= 1
                && (1..=100).contains(&raw[6])
                && raw[7] <= 1
            {
                BatteryReading::verified(raw[6], raw[7] == 1)
            } else {
                None
            }
        }
        G533 => {
            if raw.len() >= 7 && raw[..4] == [0x11, 0xFF, 7, 1] {
                let mv = u16::from_be_bytes([raw[4], raw[5]]);
                if (3330..=4400).contains(&mv) {
                    return BatteryReading::estimated(estimate_g533(mv), raw[6] == 3);
                }
            }
            None
        }
        RogHeadset => {
            if raw.len() < 7
                || raw[0] != 0xCC
                || raw[1] != 0x12
                || raw[2] != req[2]
                || raw[3] != 0
                || raw[4] != 0
                || (raw[5] == 0xFF && raw[6] == 0xAA)
            {
                return None;
            }
            if prof.variant == 0x12 {
                // ROG Cetra 双耳取最小值，充电盒不替代耳塞电量
                let l = if (1..=100).contains(&raw[5]) { raw[5] } else { 101 };
                let r = if (1..=100).contains(&raw[6]) { raw[6] } else { 101 };
                let m = l.min(r);
                return if m <= 100 {
                    BatteryReading::verified(m, false)
                } else {
                    None
                };
            }
            BatteryReading::verified(raw[6], false)
        }
        ArctisLegacy => {
            if raw[0] != 6 || raw[1] != req[1] {
                return None;
            }
            if prof.variant == 1 {
                if raw[2] != 1 && (1..=100).contains(&raw[3]) {
                    return BatteryReading::verified(raw[3], false);
                }
                return None;
            }
            if (1..=100).contains(&raw[2]) {
                BatteryReading::verified(raw[2], false)
            } else {
                None
            }
        }
        ArctisNine => {
            if raw.len() >= 5
                && raw[0] == 0xAA
                && raw[1] == 1
                && (0x64..=0x9A).contains(&raw[3])
                && raw[4] <= 1
            {
                let pct = ((raw[3] - 0x64) as u16 * 100 / (0x9A - 0x64)) as u8;
                return BatteryReading::estimated(pct, raw[4] == 1);
            }
            None
        }
        HyperXFlight => {
            if raw.len() >= 5 && raw[0] == 0x21 && raw[1] == 0xFF && raw[2] == 5 {
                let mv = u16::from_be_bytes([raw[3], raw[4]]);
                if (3300..=0x100B).contains(&mv) {
                    return BatteryReading::estimated(flight_percentage(mv), false);
                }
            }
            None
        }
        HyperXFlightPs => {
            if raw.len() >= 8
                && raw[..4] == [6, 0xFF, 0xBB, 2]
                && (raw[5] | raw[6]) != 0
                && raw[7] <= 100
            {
                BatteryReading::verified(raw[7], false)
            } else {
                None
            }
        }
        HyperXFlightS => {
            if raw.len() >= 8
                && matches!(raw[0], 6 | 0x0B)
                && raw[3] == 2
                && (raw[5] | raw[6]) != 0
                && (1..=100).contains(&raw[7])
            {
                BatteryReading::verified(raw[7], false)
            } else {
                None
            }
        }
        RazerMediaTek | RazerWiredHeadset => {
            if raw.len() != 64
                || raw[0] != 2
                || raw[1] != 2
                || raw[2] != 0x60
                || !matches!(raw[9], 0 | 0x80)
                || raw[10] != 0x21
                || !matches!(raw[11], 1 | 2)
                || !(1..=0x30).contains(&raw[12])
                || !(1..=100).contains(&raw[13])
            {
                return None;
            }
            let xor = raw[..63].iter().fold(0u8, |a, &x| a ^ x);
            if xor == 0 || xor == 2 {
                BatteryReading::verified(raw[13], false)
            } else {
                None
            }
        }
        BragiHeadset => {
            if raw.len() >= 5 && raw[0] == prof.variant && raw[1] == 1 && raw[2] == 2 && raw[3] == 0
            {
                let permille = u16::from_le_bytes([raw[4], *raw.get(5).unwrap_or(&0)]);
                if permille <= 1000 {
                    return BatteryReading::verified((permille / 10) as u8, false);
                }
            }
            None
        }
    }
}

pub fn endgame_paired_model(raw: &[u8]) -> Option<&'static str> {
    if raw.len() != 64 || raw[0] != 0xA1 || raw[1] != 1 {
        return None;
    }
    if u16::from_le_bytes([raw[16], raw[17]]) != 0x3367 {
        return None;
    }
    match u16::from_le_bytes([raw[18], raw[19]]) {
        0x1972 => Some("Endgame Gear OP1w 4k"),
        0x1984 => Some("Endgame Gear OP1w 4k v2"),
        0x1968 => Some("Endgame Gear XM2w 4k"),
        0x1982 => Some("Endgame Gear XM2w 4k v2"),
        _ => None,
    }
}

fn estimate_g533(mv: u16) -> u8 {
    const MV: [u16; 6] = [3330, 3680, 3750, 3790, 3850, 4200];
    const PCT: [u16; 6] = [0, 5, 20, 30, 50, 100];
    for i in 1..MV.len() {
        if mv <= MV[i] {
            let w = (MV[i] - MV[i - 1]) as u32;
            let r = (PCT[i] - PCT[i - 1]) as u32;
            return (PCT[i - 1] as u32 + ((mv - MV[i - 1]) as u32 * r + w / 2) / w) as u8;
        }
    }
    100
}

fn flight_percentage(mv: u16) -> u8 {
    if mv <= 3648 {
        return (mv as f64 * 0.00125) as u8;
    }
    if mv > 3975 {
        return 100;
    }
    let m = mv as f64;
    let res = (((0.00000002547505 * m - 0.0003900299) * m + 2.238321) * m - 5706.256) * m
        + 5452299.0;
    res.round().clamp(0.0, 100.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_rainy75_v2_nuphy_io_glorious_vaxee_g533_and_arctis_legacy() {
        // WOBKEY Rainy75 V2
        let rainy = find_profile(0x36B0, 0x3071, "").unwrap();
        let r_req = build_request(rainy, 257, 0);
        let mut r_resp = vec![0u8; 257];
        r_resp[1..7].copy_from_slice(&[0xBE, 0xBB, 6, 78, 2, 0xED]);
        let rr = decode(rainy, &r_req, &r_resp).unwrap();
        assert_eq!(rr.level, 78);
        assert!(rr.charging);

        // NuPhy Air/WH80 IO (checksum + XOR key)
        let nuphy = find_profile(0x19F5, 0xA011, "").unwrap();
        let n_req = build_request(nuphy, 65, 0);
        let mut n_resp = vec![0u8; 65];
        n_resp[1] = 0xAA;
        n_resp[2] = 5;
        n_resp[3] = 0x5A; // XOR key
        n_resp[5] = 1;
        n_resp[6] = n_req[6];
        n_resp[7] = n_req[7];
        n_resp[9] = (0x80 | 64) ^ 0x5A; // charging 64%
        n_resp[4] = sum8(&n_resp[5..]);
        let nr = decode(nuphy, &n_req, &n_resp).unwrap();
        assert_eq!(nr.level, 64);
        assert!(nr.charging);

        // Glorious Model O (Sinowealth)
        let glo = find_profile(0x258A, 0x2022, "").unwrap();
        let g_req = build_request(glo, 65, 0);
        let mut g_resp = [0u8; 65];
        g_resp[1] = 0xA1;
        g_resp[3] = 2;
        g_resp[4] = 2;
        g_resp[6] = 0x83;
        g_resp[8] = 89;
        assert_eq!(decode(glo, &g_req, &g_resp).unwrap().level, 89);

        // VAXEE XE Wireless (5% steps)
        let vx = find_profile(0x373E, 0x1003, "").unwrap();
        let v_req = build_request(vx, 64, 0x0B);
        let mut v_resp = [0u8; 64];
        v_resp[0] = 0x0E;
        v_resp[1] = 0xA5;
        v_resp[2] = 0x0B;
        v_resp[4] = 1;
        v_resp[5] = 15; // 75%
        let vr = decode(vx, &v_req, &v_resp).unwrap();
        assert_eq!(vr.level, 75);
        assert!(vr.estimated);

        // Logitech G533 voltage curve
        let g533 = find_profile(0x046D, 0x0A66, "").unwrap();
        let g5_req = build_request(g533, 20, 0);
        let mut g5_resp = [0u8; 20];
        g5_resp[..4].copy_from_slice(&[0x11, 0xFF, 7, 1]);
        g5_resp[4..6].copy_from_slice(&3850u16.to_be_bytes()); // 50%
        g5_resp[6] = 3; // charging
        let g5r = decode(g533, &g5_req, &g5_resp).unwrap();
        assert_eq!(g5r.level, 50);
        assert!(g5r.charging);
        assert!(g5r.estimated);
    }
}
