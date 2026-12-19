/// 纯矢量 RGBA 颜色（无需任何图片资源）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    pub fn to_f32_rgba(self) -> (f32, f32, f32, f32) {
        (
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
            self.a as f32 / 255.0,
        )
    }

    /// 解析 `#RRGGBB` 或 `RRGGBB` 十六进制颜色字符串。
    pub fn from_hex(raw: &str) -> Option<Self> {
        let s = raw.trim().trim_start_matches('#');
        if s.len() != 6 {
            return None;
        }
        let r = u8::from_str_radix(&s[0..2], 16).ok()?;
        let g = u8::from_str_radix(&s[2..4], 16).ok()?;
        let b = u8::from_str_radix(&s[4..6], 16).ok()?;
        Some(Self::rgb(r, g, b))
    }
}

/// 1:1 复刻原版 MouseDock.Models.ThemePreset（渐变底色 + 双强调色 + 文字层级）。
#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub id: &'static str,
    pub name_zh: &'static str,
    pub is_light: bool,
    pub bg_top: Color,
    pub bg_bottom: Color,
    pub surface: Color,
    pub border: Color,
    pub accent: Color,
    pub accent2: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub bar_track: Color,
    pub ring_fill: Color,
    pub accent_low: Color,
    pub accent_charging: Color,
}

impl ThemePalette {
    /// 暮色蓝紫（原版默认主题 dusk）
    pub const DUSK: Self = Self {
        id: "dusk",
        name_zh: "暮色蓝紫",
        is_light: false,
        bg_top: Color::rgba(0x22, 0x1B, 0x3B, 244),
        bg_bottom: Color::rgba(0x12, 0x0F, 0x22, 248),
        surface: Color::rgba(0x1B, 0x17, 0x30, 235),
        border: Color::rgba(255, 255, 255, 26),
        accent: Color::rgb(0xB4, 0x9C, 0xFF),
        accent2: Color::rgb(0xF0, 0xA6, 0xD0),
        text_primary: Color::rgb(0xEC, 0xE7, 0xFA),
        text_secondary: Color::rgb(0x9A, 0x92, 0xB8),
        bar_track: Color::rgba(255, 255, 255, 32),
        ring_fill: Color::rgb(52, 211, 153),
        accent_low: Color::rgb(248, 113, 113),
        accent_charging: Color::rgb(56, 189, 248),
    };

    /// 深色薄荷（原版 mint）
    pub const MINT: Self = Self {
        id: "mint",
        name_zh: "深色薄荷",
        is_light: false,
        bg_top: Color::rgba(0x13, 0x21, 0x1D, 244),
        bg_bottom: Color::rgba(0x0A, 0x14, 0x11, 248),
        surface: Color::rgba(0x16, 0x22, 0x1F, 235),
        border: Color::rgba(255, 255, 255, 26),
        accent: Color::rgb(0x7F, 0xE7, 0xC4),
        accent2: Color::rgb(0x3F, 0xB8, 0x94),
        text_primary: Color::rgb(0xE7, 0xF4, 0xEF),
        text_secondary: Color::rgb(0x8F, 0xA8, 0xA0),
        bar_track: Color::rgba(255, 255, 255, 30),
        ring_fill: Color::rgb(52, 211, 153),
        accent_low: Color::rgb(248, 113, 113),
        accent_charging: Color::rgb(56, 189, 248),
    };

    /// 云雾浅色（原版 cloud）
    pub const CLOUD: Self = Self {
        id: "cloud",
        name_zh: "云雾浅色",
        is_light: true,
        bg_top: Color::rgba(0xFB, 0xFC, 0xFE, 246),
        bg_bottom: Color::rgba(0xE9, 0xED, 0xF5, 248),
        surface: Color::rgba(0xFF, 0xFF, 0xFF, 245),
        border: Color::rgba(0x1E, 0x22, 0x30, 26),
        accent: Color::rgb(0x7C, 0x8C, 0xF8),
        accent2: Color::rgb(0xA9, 0xB4, 0xFF),
        text_primary: Color::rgb(0x1E, 0x22, 0x30),
        text_secondary: Color::rgb(0x7C, 0x84, 0x96),
        bar_track: Color::rgba(0x1E, 0x22, 0x30, 24),
        ring_fill: Color::rgb(22, 163, 74),
        accent_low: Color::rgb(220, 38, 38),
        accent_charging: Color::rgb(2, 132, 199),
    };

    /// 冰雾磨砂（原版 frost）
    pub const FROST: Self = Self {
        id: "frost",
        name_zh: "冰雾磨砂",
        is_light: false,
        bg_top: Color::rgba(0x21, 0x2A, 0x3B, 244),
        bg_bottom: Color::rgba(0x13, 0x1A, 0x27, 248),
        surface: Color::rgba(0x1A, 0x21, 0x30, 235),
        border: Color::rgba(255, 255, 255, 28),
        accent: Color::rgb(0xA8, 0xD8, 0xFF),
        accent2: Color::rgb(0x8F, 0xE8, 0xDA),
        text_primary: Color::rgb(0xE8, 0xF1, 0xFA),
        text_secondary: Color::rgb(0x8E, 0x9C, 0xB0),
        bar_track: Color::rgba(255, 255, 255, 30),
        ring_fill: Color::rgb(52, 211, 153),
        accent_low: Color::rgb(248, 113, 113),
        accent_charging: Color::rgb(56, 189, 248),
    };

    pub fn by_id(id: &str) -> Self {
        match id.trim().to_ascii_lowercase().as_str() {
            "mint" | "emerald" | "reference-mint" | "pine" => Self::MINT,
            "cloud" | "light" => Self::CLOUD,
            "frost" | "ocean" => Self::FROST,
            _ => Self::DUSK,
        }
    }

    pub fn battery_color(&self, level: Option<u8>, charging: bool, low_threshold: u8) -> Color {
        if charging {
            return self.accent_charging;
        }
        match level {
            Some(v) if low_threshold > 0 && v <= low_threshold => self.accent_low,
            Some(_) => self.ring_fill,
            None => self.text_secondary,
        }
    }

    /// 叠加用户自定义的低电告警色与充电高亮色（空串或无效格式自动沿用主题默认）。
    pub fn with_custom_colors(mut self, low_hex: &str, charging_hex: &str) -> Self {
        if let Some(c) = Color::from_hex(low_hex) {
            self.accent_low = c;
        }
        if let Some(c) = Color::from_hex(charging_hex) {
            self.accent_charging = c;
        }
        self
    }
}
