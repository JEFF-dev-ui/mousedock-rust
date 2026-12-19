use mousedock_core::DeviceKind;

use crate::{
    additional, compx, controllers, f75, headset_expansion, headsets, inphic, keyboard_expansion,
    mchose_kb, mouse_expansion, rapoo, rk,
};

/// 最终接管设备的读取器标识（与原版 HandledBy 语义一致）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HandledBy {
    None,
    StandardHid,
    BleGatt,
    BtSystem,
    XInputController,
    LogitechHidpp,
    Razer,
    Rog,
    SteelSeries,
    Finalmouse,
    VgnF1,
    AulaF75,
    RkKeyboard,
    MchoseK87,
    RapooStatus,
    HyperXHeadset,
    CorsairHeadset,
    SteelSeriesHeadset,
    HeadsetExpansion,
    KeyboardExpansion,
    ControllerHid,
    Inphic,
    MouseExpansion,
    AdditionalPeripheral,
    Compx,
    RealTek,
    StatusFfff,
    Receiver33,
}

impl HandledBy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::StandardHid => "StandardHid",
            Self::BleGatt => "BleGatt",
            Self::BtSystem => "BtSystem",
            Self::XInputController => "XInputController",
            Self::LogitechHidpp => "LogitechHidpp",
            Self::Razer => "Razer",
            Self::Rog => "ROG",
            Self::SteelSeries => "SteelSeries",
            Self::Finalmouse => "Finalmouse",
            Self::VgnF1 => "VgnF1",
            Self::AulaF75 => "AulaF75",
            Self::RkKeyboard => "RkKeyboard",
            Self::MchoseK87 => "MchoseK87",
            Self::RapooStatus => "RapooStatus",
            Self::HyperXHeadset => "HyperXHeadset",
            Self::CorsairHeadset => "CorsairHeadset",
            Self::SteelSeriesHeadset => "SteelSeriesHeadset",
            Self::HeadsetExpansion => "HeadsetExpansion",
            Self::KeyboardExpansion => "KeyboardExpansion",
            Self::ControllerHid => "ControllerHid",
            Self::Inphic => "Inphic",
            Self::MouseExpansion => "MouseExpansion",
            Self::AdditionalPeripheral => "AdditionalPeripheral",
            Self::Compx => "Compx",
            Self::RealTek => "RealTek",
            Self::StatusFfff => "StatusFfff",
            Self::Receiver33 => "Receiver33",
        }
    }

    pub fn from_hint(name: &str) -> Option<Self> {
        match name {
            "LogitechHidpp" => Some(Self::LogitechHidpp),
            "Razer" => Some(Self::Razer),
            "ROG" => Some(Self::Rog),
            "SteelSeries" => Some(Self::SteelSeries),
            "Finalmouse" => Some(Self::Finalmouse),
            "VgnF1" => Some(Self::VgnF1),
            "AulaF75" => Some(Self::AulaF75),
            "RkKeyboard" => Some(Self::RkKeyboard),
            "MchoseK87" => Some(Self::MchoseK87),
            "RapooStatus" => Some(Self::RapooStatus),
            "HyperXHeadset" => Some(Self::HyperXHeadset),
            "CorsairHeadset" => Some(Self::CorsairHeadset),
            "SteelSeriesHeadset" => Some(Self::SteelSeriesHeadset),
            "HeadsetExpansion" => Some(Self::HeadsetExpansion),
            "KeyboardExpansion" => Some(Self::KeyboardExpansion),
            "ControllerHid" => Some(Self::ControllerHid),
            "Inphic" => Some(Self::Inphic),
            "MouseExpansion" => Some(Self::MouseExpansion),
            "AdditionalPeripheral" => Some(Self::AdditionalPeripheral),
            "Compx" => Some(Self::Compx),
            "RealTek" => Some(Self::RealTek),
            "StatusFfff" => Some(Self::StatusFfff),
            "Receiver33" => Some(Self::Receiver33),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceRoute {
    pub reader: HandledBy,
    pub kind: DeviceKind,
    pub transport: Option<&'static str>,
}

/// 严守 ARCHITECTURE.md 约定：
/// `is_known` 仅决定「是否允许向该设备发送厂商主动查询帧」，
/// `find` 用于确定设备分类与通道，二者语义分离，绝不合并。
pub fn is_known(vid: u16, pid: u16, product: &str) -> bool {
    if vid == 0 || pid == 0 || is_internal_non_peripheral(vid, pid, product) {
        return false;
    }
    if compx::is_vgn_f1_candidate(vid, pid, product)
        || f75::is_candidate(vid, pid, product)
        || rk::is_candidate(vid, pid)
        || mchose_kb::is_supported_device(vid, pid, product)
        || rapoo::find_profile(vid, pid).is_some()
        || headsets::find_hyperx(vid, pid).is_some()
        || headsets::find_corsair(vid, pid).is_some()
        || headset_expansion::find_arctis(vid, pid).is_some()
        || headset_expansion::find_extra_headset(vid, pid, product).is_some()
        || keyboard_expansion::find_family(vid, pid, product).is_some()
        || controllers::find_family(vid, pid).is_some()
        || mouse_expansion::find_family(vid, pid, product).is_some()
        || inphic::is_device(vid, pid, product)
        || additional::find_profile(vid, pid, product).is_some()
    {
        return true;
    }
    match vid {
        0x046D => true, // Logitech HID++
        0x1532 => true, // Razer
        0x0B05 => true, // ASUS ROG
        0x1038 => true, // SteelSeries
        0x361D => true, // Finalmouse
        0x373B | 0x3554 | 0x33E4 => true, // COMPX / VGN / ATK / VXE / Lamzu
        0x5253 | 0x3837 => true, // 迈从 MCHOSE / RealTek
        0x391D if pid == 0x2A05 => true, // VGN Neon75 Air (0xFFFF:0x0002 只读)
        0x248A | 0x249A => true, // 公版 33B 接收器
        _ => is_aula_sc630(product),
    }
}

/// 已知路由表：命中时直接确定设备类型与传输方式，避免被驱动独占接口误判为键盘。
pub fn find(vid: u16, pid: u16, product: &str) -> Option<DeviceRoute> {
    if vid == 0 || pid == 0 || is_internal_non_peripheral(vid, pid, product) {
        return None;
    }
    // 3554:F503 / 3554:FA09 精确路由必须排在通用 COMPX 与 33B 之前
    if compx::is_vgn_f1_candidate(vid, pid, product) {
        return Some(DeviceRoute {
            reader: HandledBy::VgnF1,
            kind: DeviceKind::Mouse,
            transport: Some("2.4G"),
        });
    }
    if f75::is_candidate(vid, pid, product) {
        return Some(DeviceRoute {
            reader: HandledBy::AulaF75,
            kind: DeviceKind::Keyboard,
            transport: Some("2.4G"),
        });
    }
    if rk::is_candidate(vid, pid) {
        return Some(DeviceRoute {
            reader: HandledBy::RkKeyboard,
            kind: DeviceKind::Keyboard,
            transport: Some(if pid == 0x0233 { "有线" } else { "2.4G" }),
        });
    }
    if mchose_kb::is_supported_device(vid, pid, product) {
        return Some(DeviceRoute {
            reader: HandledBy::MchoseK87,
            kind: DeviceKind::Keyboard,
            transport: Some("2.4G"),
        });
    }
    if rapoo::find_profile(vid, pid).is_some() {
        return Some(DeviceRoute {
            reader: HandledBy::RapooStatus,
            kind: DeviceKind::Mouse,
            transport: Some("2.4G"),
        });
    }
    if headsets::find_hyperx(vid, pid).is_some() {
        return Some(DeviceRoute {
            reader: HandledBy::HyperXHeadset,
            kind: DeviceKind::Headset,
            transport: Some("2.4G"),
        });
    }
    if headsets::find_corsair(vid, pid).is_some() {
        return Some(DeviceRoute {
            reader: HandledBy::CorsairHeadset,
            kind: DeviceKind::Headset,
            transport: Some("2.4G"),
        });
    }
    if headset_expansion::find_arctis(vid, pid).is_some() {
        return Some(DeviceRoute {
            reader: HandledBy::SteelSeriesHeadset,
            kind: DeviceKind::Headset,
            transport: Some("2.4G"),
        });
    }
    if headset_expansion::find_extra_headset(vid, pid, product).is_some() {
        return Some(DeviceRoute {
            reader: HandledBy::HeadsetExpansion,
            kind: DeviceKind::Headset,
            transport: Some("2.4G"),
        });
    }
    if let Some(kb_fam) = keyboard_expansion::find_family(vid, pid, product) {
        return Some(DeviceRoute {
            reader: HandledBy::KeyboardExpansion,
            kind: DeviceKind::Keyboard,
            transport: Some(
                if matches!(kb_fam, keyboard_expansion::KeyboardFamily::PmoCable) {
                    "有线"
                } else {
                    "2.4G"
                },
            ),
        });
    }
    if controllers::find_family(vid, pid).is_some() {
        return Some(DeviceRoute {
            reader: HandledBy::ControllerHid,
            kind: DeviceKind::Controller,
            transport: None,
        });
    }
    if mouse_expansion::find_family(vid, pid, product).is_some() {
        return Some(DeviceRoute {
            reader: HandledBy::MouseExpansion,
            kind: DeviceKind::Mouse,
            transport: Some("2.4G"),
        });
    }
    if inphic::is_device(vid, pid, product) {
        return Some(DeviceRoute {
            reader: HandledBy::Inphic,
            kind: DeviceKind::Mouse,
            transport: Some(if matches!(pid, 0x5C2E | 0x5D2E | 0x5E2E) {
                "有线"
            } else {
                "2.4G"
            }),
        });
    }
    if let Some(add) = additional::find_profile(vid, pid, product) {
        return Some(DeviceRoute {
            reader: HandledBy::AdditionalPeripheral,
            kind: add.family.kind(),
            transport: Some(if add.wired { "有线" } else { "2.4G" }),
        });
    }
    if vid == 0x391D && pid == 0x2A05 {
        return Some(DeviceRoute {
            reader: HandledBy::StatusFfff,
            kind: DeviceKind::Keyboard,
            transport: Some("2.4G"),
        });
    }

    match vid {
        0x046D => Some(DeviceRoute {
            reader: HandledBy::LogitechHidpp,
            kind: infer_logitech_kind(pid, product),
            transport: infer_logitech_transport(pid, product),
        }),
        0x1532 => Some(DeviceRoute {
            reader: HandledBy::Razer,
            kind: infer_kind_from_product(product, DeviceKind::Mouse),
            transport: infer_transport_from_product(product),
        }),
        0x0B05 => Some(DeviceRoute {
            reader: HandledBy::Rog,
            kind: infer_kind_from_product(product, DeviceKind::Mouse),
            transport: infer_transport_from_product(product),
        }),
        0x1038 => Some(DeviceRoute {
            reader: HandledBy::SteelSeries,
            kind: infer_kind_from_product(product, DeviceKind::Mouse),
            transport: infer_transport_from_product(product),
        }),
        0x361D => Some(DeviceRoute {
            reader: HandledBy::Finalmouse,
            kind: DeviceKind::Mouse,
            transport: Some("2.4G"),
        }),
        0x373B | 0x3554 | 0x33E4 => Some(DeviceRoute {
            reader: HandledBy::Compx,
            kind: infer_kind_from_product(product, DeviceKind::Mouse),
            transport: infer_transport_from_product(product).or(Some("2.4G")),
        }),
        0x5253 | 0x3837 => Some(DeviceRoute {
            reader: HandledBy::RealTek,
            kind: infer_kind_from_product(product, DeviceKind::Mouse),
            transport: infer_transport_from_product(product).or(Some("2.4G")),
        }),
        0x248A | 0x249A => Some(DeviceRoute {
            reader: HandledBy::Receiver33,
            kind: infer_kind_from_product(product, DeviceKind::Mouse),
            transport: Some("2.4G"),
        }),
        _ if is_aula_sc630(product) => Some(DeviceRoute {
            reader: HandledBy::Receiver33,
            kind: DeviceKind::Mouse,
            transport: Some("2.4G"),
        }),
        _ => None,
    }
}

/// 过滤纯磁吸充电底座等不提供电池读数的非外设节点（如 MCHOSE MagDock 3837:1012），
/// 避免浪费轮询周期并在设备列表中生成无效 `—` 占位卡片。
pub fn is_non_battery_dock(vid: u16, pid: u16, product: &str) -> bool {
    if vid == 0x3837 && pid == 0x1012 {
        return true;
    }
    product.to_ascii_uppercase().contains("MAGDOCK")
}

fn is_internal_non_peripheral(vid: u16, pid: u16, product: &str) -> bool {
    if is_non_battery_dock(vid, pid, product) {
        return true;
    }
    let up = product.to_ascii_uppercase();
    if up.contains("HIDI2C") || up.contains("TOUCHPAD") {
        return true;
    }
    // 华硕笔记本内置 ITE Aura / 键盘背光控制器（非外设鼠标/键盘）
    vid == 0x0B05 && matches!(pid, 0x1866 | 0x19B6 | 0x1A30)
}

fn is_aula_sc630(product: &str) -> bool {
    let up = product.to_ascii_uppercase();
    up.contains("SC630") || up.contains("SC580")
}

fn infer_logitech_kind(pid: u16, product: &str) -> DeviceKind {
    match pid {
        0xC53F | 0xC547 | 0xC54D | 0xC088 | 0xC094 => DeviceKind::Mouse,
        _ => infer_kind_from_product(product, DeviceKind::Mouse),
    }
}

fn infer_logitech_transport(pid: u16, product: &str) -> Option<&'static str> {
    if matches!(
        pid,
        0xC52B | 0xC539 | 0xC53F | 0xC545 | 0xC547 | 0xC548 | 0xC54D
    ) {
        return Some("2.4G");
    }
    infer_transport_from_product(product)
}

pub fn infer_kind_from_product(product: &str, fallback: DeviceKind) -> DeviceKind {
    let up = product.to_ascii_uppercase();
    if up.contains("HEADSET")
        || up.contains("HEADPHONE")
        || up.contains("ARCTIS")
        || up.contains("BLACKSHARK")
        || up.contains("AIRPODS")
        || up.contains("EARBUD")
        || up.contains("WH-1000")
        || up.contains("WF-1000")
        || up.contains("BUDS")
        || up.contains("耳机")
    {
        DeviceKind::Headset
    } else if up.contains("KEYBOARD")
        || up.contains("KEYCHRON")
        || up.contains("K87")
        || up.contains("F75")
        || up.contains("R98")
        || up.contains("VARMILO")
        || up.contains("NEON75")
        || up.contains("RAINY75")
        || up.contains("键盘")
    {
        DeviceKind::Keyboard
    } else if up.contains("CONTROLLER")
        || up.contains("GAMEPAD")
        || up.contains("XBOX")
        || up.contains("DUALSENSE")
        || up.contains("PRO CONTROLLER")
        || up.contains("手柄")
    {
        DeviceKind::Controller
    } else if up.contains("MOUSE")
        || up.contains("SUPERLIGHT")
        || up.contains("DEATHADDER")
        || up.contains("VIPER")
        || up.contains("AEROX")
        || up.contains("FINALMOUSE")
        || up.contains("MCHOSE")
        || up.contains("鼠标")
    {
        DeviceKind::Mouse
    } else {
        fallback
    }
}

fn infer_transport_from_product(product: &str) -> Option<&'static str> {
    let up = product.to_ascii_uppercase();
    if up.contains("2.4G")
        || up.contains("RECEIVER")
        || up.contains("DONGLE")
        || up.contains("LIGHTSPEED")
    {
        Some("2.4G")
    } else if up.contains("BT") || up.contains("BLUETOOTH") {
        Some("蓝牙")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_and_route_match_priority_devices() {
        assert!(is_known(0x046D, 0xC547, "USB Receiver"));
        let r = find(0x046D, 0xC547, "USB Receiver").unwrap();
        assert_eq!(r.reader, HandledBy::LogitechHidpp);
        assert_eq!(r.kind, DeviceKind::Mouse);
        assert_eq!(r.transport, Some("2.4G"));

        assert_eq!(
            find(0x3554, 0xF503, "VGN Mouse 2.4G Receiver").unwrap().reader,
            HandledBy::VgnF1
        );
        assert_eq!(
            find(0x3554, 0xFA09, "2.4G Wireless Receiver").unwrap().reader,
            HandledBy::AulaF75
        );
        assert_eq!(
            find(0x5253, 0x1021, "MCHOSE A7").unwrap().reader,
            HandledBy::RealTek
        );
        assert_eq!(
            find(0x361D, 0x0100, "Finalmouse ULX").unwrap().reader,
            HandledBy::Finalmouse
        );
        assert!(!is_known(0x0B05, 0x19B6, "HIDI2C Device"));
        assert!(find(0x0B05, 0x19B6, "HIDI2C Device").is_none());
    }

    #[test]
    fn routes_expansion_families_and_respects_collision_guards() {
        // 耳机不能落入通用鼠标 VID 路由
        assert_eq!(
            find(0x1038, 0x227E, "Arctis Nova 7 Gen 2").unwrap().reader,
            HandledBy::SteelSeriesHeadset
        );
        assert_eq!(
            find(0x1532, 0x0577, "Razer BlackShark V3 Pro").unwrap().reader,
            HandledBy::HeadsetExpansion
        );
        assert_eq!(
            find(0x03F0, 0x05B7, "HyperX Cloud III").unwrap().reader,
            HandledBy::HyperXHeadset
        );
        assert_eq!(
            find(0x1B1C, 0x0A51, "Corsair VOID ELITE").unwrap().reader,
            HandledBy::CorsairHeadset
        );

        // 键盘精确区分同 VID:PID 型号
        assert_eq!(
            find(0x3837, 0x1015, "MCHOSE K87 V3 2.4G").unwrap().reader,
            HandledBy::MchoseK87
        );
        assert_eq!(
            find(0x3837, 0x1015, "MCHOSE G98 V3 2.4G").unwrap().reader,
            HandledBy::KeyboardExpansion
        );
        assert_eq!(
            find(0x0B05, 0x1A85, "ROG Azoth").unwrap().reader,
            HandledBy::KeyboardExpansion
        );

        // 鼠标防撞号：DELUX vs Inphic、AJ159 vs Inphic
        assert_eq!(
            find(0x1D57, 0xFA65, "DELUX M800 Pro").unwrap().reader,
            HandledBy::MouseExpansion
        );
        assert_eq!(
            find(0x1D57, 0xFA65, "Wireless Receiver").unwrap().reader,
            HandledBy::Inphic
        );
        assert_eq!(
            find(0x248A, 0x5C2F, "AJAZZ AJ159 Pro").unwrap().reader,
            HandledBy::Receiver33
        );
        assert_eq!(
            find(0x248A, 0x5C2F, "Wireless Receiver").unwrap().reader,
            HandledBy::Inphic
        );

        // 手柄全家族
        for (vid, pid) in [
            (0x054C, 0x0CE6),
            (0x057E, 0x2009),
            (0x2DC8, 0x6001),
            (0x37D7, 0x2501),
            (0x4131, 0x3519),
        ] {
            let route = find(vid, pid, "Controller").unwrap();
            assert_eq!(route.reader, HandledBy::ControllerHid);
            assert_eq!(route.kind, DeviceKind::Controller);
        }

        // 过滤纯磁吸充电底座与协议提示解析
        assert!(is_non_battery_dock(0x3837, 0x1012, "MCHOSE MagDock"));
        assert!(is_non_battery_dock(0x1234, 0x5678, "Custom MagDock Base"));
        assert!(!is_non_battery_dock(0x3837, 0x1015, "MCHOSE K87 V3"));
        assert!(is_internal_non_peripheral(0x3837, 0x1012, "MCHOSE MagDock"));
        assert_eq!(HandledBy::from_hint("MchoseK87"), Some(HandledBy::MchoseK87));
        assert_eq!(
            HandledBy::from_hint("MouseExpansion"),
            Some(HandledBy::MouseExpansion)
        );
        assert_eq!(HandledBy::from_hint("UnknownReader"), None);
    }
}
