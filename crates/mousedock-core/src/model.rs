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
}
