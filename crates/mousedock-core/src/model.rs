use serde::{Deserialize, Serialize};

/// 外设类别（与 C# MouseDock.Models.DeviceKind 保持对齐）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DeviceKind {
    Mouse,
    Headset,
    Keyboard,
    Controller,
    Other,
}

impl DeviceKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mouse => "鼠标",
            Self::Headset => "耳机",
            Self::Keyboard => "键盘",
            Self::Controller => "手柄",
            Self::Other => "外设",
        }
    }

    pub fn short_tag(self) -> &'static str {
        match self {
            Self::Mouse => "M",
            Self::Headset => "H",
            Self::Keyboard => "K",
            Self::Controller => "C",
            Self::Other => "D",
        }
    }
}

/// 纯矢量显示形态（砍掉桌宠与大图相册模式）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SurfaceMode {
    Taskbar,
    Dock,
    Mini,
    Edge,
    TrayOnly,
}

impl SurfaceMode {
    pub fn from_setting(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "dock" => Self::Dock,
            "mini" => Self::Mini,
            "edge" => Self::Edge,
            "tray" | "trayonly" | "tray_only" | "icon" => Self::TrayOnly,
            _ => Self::Taskbar,
        }
    }

    pub fn as_setting(self) -> &'static str {
        match self {
            Self::Taskbar => "taskbar",
            Self::Dock => "dock",
            Self::Mini => "mini",
            Self::Edge => "edge",
            Self::TrayOnly => "tray",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Taskbar => "任务栏胶囊",
            Self::Dock => "悬浮卡片",
            Self::Mini => "迷你条",
            Self::Edge => "屏幕边缘",
            Self::TrayOnly => "仅系统托盘",
        }
    }
}

/// 任务栏电量展示样式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskbarStyle {
    /// 现代一体化圆角胶囊（完整点击范围 + 设备图标 + 百分比 + 电量条 + 悬停高亮）。
    Capsule,
    /// 原版三段电量环 + 环内图标 + 右侧数字（自带完整点击底框与悬停高亮）。
    Ring,
    /// 多设备独立圆角微卡片（外层连贯点击范围 + 悬停高亮）。
    Card,
}

impl TaskbarStyle {
    pub fn from_setting(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "ring" => Self::Ring,
            "card" => Self::Card,
            _ => Self::Capsule,
        }
    }

    pub fn as_setting(self) -> &'static str {
        match self {
            Self::Capsule => "capsule",
            Self::Ring => "ring",
            Self::Card => "card",
        }
    }
}

/// 任务栏电量胶囊停靠位置模式（全区域覆盖 + 自由拖动）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskbarAnchor {
    /// 停靠在任务栏最左侧空位（Win11 居中任务栏左侧空白区）。
    Left,
    /// 紧靠任务栏应用图标组左侧。
    IconsLeft,
    /// 紧靠任务栏应用图标组右侧。
    IconsRight,
    /// 停靠在系统托盘左侧。
    Tray,
    /// 自由拖动定位（记住用户按住拖拽后的自定义水平坐标）。
    Custom,
}

impl TaskbarAnchor {
    pub fn from_setting(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "left" => Self::Left,
            "icons_left" | "iconsleft" => Self::IconsLeft,
            "icons_right" | "iconsright" => Self::IconsRight,
            "custom" => Self::Custom,
            _ => Self::Tray,
        }
    }

    pub fn as_setting(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::IconsLeft => "icons_left",
            Self::IconsRight => "icons_right",
            Self::Tray => "tray",
            Self::Custom => "custom",
        }
    }
}

/// 多显示器任务栏显示策略。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskbarMonitorMode {
    /// 仅在主显示器任务栏显示（默认）。
    Primary,
    /// 在主显示器与全部副显示器任务栏同步显示。
    All,
    /// 仅在副显示器任务栏显示（无副屏时自动安全回退主屏）。
    Secondary,
}

impl TaskbarMonitorMode {
    pub fn from_setting(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "all" => Self::All,
            "secondary" => Self::Secondary,
            _ => Self::Primary,
        }
    }

    pub fn as_setting(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::All => "all",
            Self::Secondary => "secondary",
        }
    }
}

/// 真无线（TWS）分项电量模型（左耳 / 右耳 / 充电仓，各项均需来自已验证协议字节）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TwsBattery {
    pub left: Option<u8>,
    pub right: Option<u8>,
    pub case: Option<u8>,
}

impl TwsBattery {
    pub fn summary(&self) -> Option<String> {
        let mut parts = Vec::with_capacity(3);
        if let Some(l) = self.left.filter(|&v| v <= 100) {
            parts.push(format!("L {l}%"));
        }
        if let Some(r) = self.right.filter(|&v| v <= 100) {
            parts.push(format!("R {r}%"));
        }
        if let Some(c) = self.case.filter(|&v| v <= 100) {
            parts.push(format!("仓 {c}%"));
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(" · "))
        }
    }
}

/// 一次经过协议校验后的电量读数。
///
/// 严守项目红线：`level` 必须是经过已验证帧解析的 `0..=100` 值，绝不从未验证字节推断。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatteryReading {
    pub level: u8,
    pub charging: bool,
    pub stale: bool,
    pub estimated: bool,
}

impl BatteryReading {
    pub fn verified(level: u8, charging: bool) -> Option<Self> {
        if level <= 100 {
            Some(Self {
                level,
                charging,
                stale: false,
                estimated: false,
            })
        } else {
            None
        }
    }

    pub fn estimated(level: u8, charging: bool) -> Option<Self> {
        if level <= 100 {
            Some(Self {
                level,
                charging,
                stale: false,
                estimated: true,
            })
        } else {
            None
        }
    }
}

/// 一台被监视的外设快照。
///
/// `level` 为 `None`（兼容旧版 `-1`）表示未知，界面显示 `—`，绝不拿 0 冒充 100% 或伪造数值。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceInfo {
    /// 物理实例隔离键（不按 VID:PID 合并同型号多设备）。
    pub id: String,
    pub vid: u16,
    pub pid: u16,
    pub name: String,
    pub custom_name: String,
    pub kind: DeviceKind,
    pub transport: String,
    pub handled_by: String,
    /// `None` 表示未知（对应旧版 `-1`）。
    pub level: Option<u8>,
    /// 仅提供系统/手柄档位而非精确百分比时的文字（如 `"高"` / `"中"` / `"低"` / `"耗尽"`）。
    #[serde(default)]
    pub battery_band: String,
    pub charging: bool,
    pub stale: bool,
    pub estimated: bool,
    pub connected: bool,
    pub selected: bool,
    pub hidden: bool,
    pub recognition_enabled: bool,
    /// 硬件 DPI；`None` 表示未知或不支持。
    pub dpi: Option<u32>,
    /// 真无线耳机分项电量（左耳/右耳/充电仓）；普通外设为 `None`。
    #[serde(default)]
    pub tws_battery: Option<TwsBattery>,
    pub note: String,
    pub diagnostic: String,
}

impl DeviceInfo {
    pub fn display_name(&self) -> &str {
        if !self.custom_name.trim().is_empty() {
            self.custom_name.trim()
        } else if !self.name.trim().is_empty() {
            self.name.trim()
        } else {
            self.kind.label_zh()
        }
    }

    pub fn level_compat(&self) -> i32 {
        match self.level {
            Some(v) if v <= 100 => v as i32,
            _ => -1,
        }
    }

    pub fn level_text(&self) -> String {
        if !self.connected {
            return "离线".to_string();
        }
        match self.level {
            Some(v) if v <= 100 => {
                if self.estimated {
                    format!("≈{v}%")
                } else {
                    format!("{v}%")
                }
            }
            _ if !self.battery_band.is_empty() => self.battery_band.clone(),
            _ => "—".to_string(),
        }
    }

    pub fn compact_level_text(&self) -> String {
        if !self.connected {
            return "--".to_string();
        }
        match self.level {
            Some(v) if v <= 100 => v.to_string(),
            _ if !self.battery_band.is_empty() => self.battery_band.clone(),
            _ => "—".to_string(),
        }
    }

    pub fn is_display_eligible(&self) -> bool {
        self.connected && self.selected && !self.hidden && self.recognition_enabled
    }

    pub fn is_low_battery(&self, threshold: u8) -> bool {
        if threshold == 0 || !self.connected || self.charging {
            return false;
        }
        matches!(self.level, Some(v) if v <= threshold)
    }

    pub fn tws_summary(&self) -> Option<String> {
        self.tws_battery.as_ref().and_then(TwsBattery::summary)
    }
}

/// 归一化外设型号名用于双模连接（有线 + 2.4G / 蓝牙）去重，剥离连接方式后缀但保留型号本体。
fn normalize_dual_mode_key(name: &str) -> String {
    let lower = name.trim().to_ascii_lowercase();
    let mut tokens: Vec<&str> = Vec::new();
    for raw in lower.split(|c: char| !c.is_ascii_alphanumeric()) {
        if raw.is_empty() {
            continue;
        }
        if matches!(
            raw,
            "2" | "4g"
                | "24g"
                | "2g"
                | "4ghz"
                | "24ghz"
                | "wireless"
                | "wired"
                | "usb"
                | "bt"
                | "ble"
                | "bluetooth"
                | "receiver"
                | "dongle"
                | "gaming"
                | "mouse"
                | "keyboard"
                | "headset"
                | "mode"
                | "rf"
        ) {
            continue;
        }
        tokens.push(raw);
    }
    tokens.join("")
}

fn transport_priority(transport: &str) -> u8 {
    match transport {
        "有线" => 3,
        "2.4G" => 2,
        "蓝牙" => 1,
        _ => 0,
    }
}

fn device_freshness_rank(d: &DeviceInfo) -> (u8, u8, u8, u8, u8) {
    (
        u8::from(d.level.is_some() && !d.stale),
        u8::from(d.charging),
        transport_priority(&d.transport),
        u8::from(d.level.is_some() || !d.battery_band.is_empty()),
        u8::from(!d.estimated),
    )
}

/// 双模连接自动去重：
/// 当同一型号无线外设同时通过不同通道在线（如插着 USB 线充 + 2.4G 接收器，或 2.4G + 蓝牙）时，
/// 合并为单张卡片（优先保留实时读数/充电中/有线通道）；同通道内的多台同款物理设备严守隔离不合并。
pub fn deduplicate_dual_mode_devices(devices: Vec<DeviceInfo>) -> Vec<DeviceInfo> {
    let mut out: Vec<DeviceInfo> = Vec::with_capacity(devices.len());
    for dev in devices {
        let key = normalize_dual_mode_key(&dev.name);
        // 名称太短或过于泛化时不参与跨通道合并，避免误伤不同设备
        if key.len() < 4 {
            out.push(dev);
            continue;
        }
        let dup_idx = out.iter().position(|existing| {
            existing.kind == dev.kind
                && existing.transport != dev.transport
                && normalize_dual_mode_key(&existing.name) == key
        });
        if let Some(idx) = dup_idx {
            let incoming_better = device_freshness_rank(&dev) > device_freshness_rank(&out[idx]);
            if incoming_better {
                let old = std::mem::replace(&mut out[idx], dev);
                if out[idx].level.is_none() && old.level.is_some() {
                    out[idx].level = old.level;
                    out[idx].stale = old.stale;
                    out[idx].estimated = old.estimated;
                }
                if out[idx].tws_battery.is_none() {
                    out[idx].tws_battery = old.tws_battery;
                }
                if out[idx].custom_name.is_empty() && !old.custom_name.is_empty() {
                    out[idx].custom_name = old.custom_name;
                }
            } else {
                if out[idx].level.is_none() && dev.level.is_some() {
                    out[idx].level = dev.level;
                    out[idx].stale = dev.stale;
                    out[idx].estimated = dev.estimated;
                }
                if out[idx].tws_battery.is_none() {
                    out[idx].tws_battery = dev.tws_battery;
                }
                if out[idx].custom_name.is_empty() && !dev.custom_name.is_empty() {
                    out[idx].custom_name = dev.custom_name;
                }
            }
        } else {
            out.push(dev);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_level_renders_dash_and_compat_minus_one() {
        let dev = DeviceInfo {
            id: "HID\\VID_046D&PID_C547\\1".into(),
            vid: 0x046D,
            pid: 0xC547,
            name: "PRO X SUPERLIGHT".into(),
            custom_name: String::new(),
            kind: DeviceKind::Mouse,
            transport: "2.4G".into(),
            handled_by: "LogitechHidpp".into(),
            level: None,
            battery_band: String::new(),
            charging: false,
            stale: false,
            estimated: false,
            connected: true,
            selected: true,
            hidden: false,
            recognition_enabled: true,
            dpi: None,
            tws_battery: None,
            note: String::new(),
            diagnostic: String::new(),
        };
        assert_eq!(dev.level_compat(), -1);
        assert_eq!(dev.level_text(), "—");
        assert!(!dev.is_low_battery(20));
    }

    #[test]
    fn battery_reading_rejects_out_of_range() {
        assert!(BatteryReading::verified(101, false).is_none());
        let ok = BatteryReading::verified(85, true).unwrap();
        assert_eq!(ok.level, 85);
        assert!(ok.charging);
    }

    #[test]
    fn deduplicates_dual_mode_wired_and_24g_but_keeps_same_transport_siblings() {
        let make = |id: &str, name: &str, transport: &str, level: Option<u8>, charging: bool, stale: bool| DeviceInfo {
            id: id.into(),
            vid: 0x3837,
            pid: 0x100B,
            name: name.into(),
            custom_name: String::new(),
            kind: DeviceKind::Mouse,
            transport: transport.into(),
            handled_by: "MouseExpansion".into(),
            level,
            battery_band: String::new(),
            charging,
            stale,
            estimated: false,
            connected: true,
            selected: true,
            hidden: false,
            recognition_enabled: true,
            dpi: None,
            tws_battery: None,
            note: String::new(),
            diagnostic: String::new(),
        };

        // 同型号 2.4G（休眠缓存）+ 有线（实时充电）应合并为 1 条并保留有线充电态
        let deduped = deduplicate_dual_mode_devices(vec![
            make("id-24g", "MCHOSE A7 V2 Ultra+ 2.4G", "2.4G", Some(85), false, true),
            make("id-usb", "MCHOSE A7 V2 Ultra+ Wired", "有线", Some(88), true, false),
        ]);
        assert_eq!(deduped.len(), 1);
        assert_eq!(deduped[0].transport, "有线");
        assert_eq!(deduped[0].level, Some(88));
        assert!(deduped[0].charging);

        // 同通道两台不同物理实例绝不合并
        let siblings = deduplicate_dual_mode_devices(vec![
            make("id-1", "MCHOSE A7 V2 Ultra+", "2.4G", Some(85), false, false),
            make("id-2", "MCHOSE A7 V2 Ultra+", "2.4G", Some(62), false, false),
        ]);
        assert_eq!(siblings.len(), 2);
    }

    #[test]
    fn formats_tws_battery_summary_truthfully() {
        let tws = TwsBattery {
            left: Some(90),
            right: Some(85),
            case: Some(70),
        };
        assert_eq!(tws.summary().as_deref(), Some("L 90% · R 85% · 仓 70%"));
        let partial = TwsBattery {
            left: Some(100),
            right: None,
            case: Some(150), // 超界丢弃不伪造
        };
        assert_eq!(partial.summary().as_deref(), Some("L 100%"));
    }
}
