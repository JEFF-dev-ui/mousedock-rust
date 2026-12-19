use mousedock_core::theme::Color;
use mousedock_core::{DeviceInfo, ThemePalette};
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};

use crate::d2d::{SoftwareRenderer, TextAlign, TextWeight};
use crate::glyphs::draw_battery_ring;

/// 用软件 Direct2D 绘制系统托盘矢量图标（圆环刻度 + 居中数字），
/// 自动根据 Windows 任务栏浅色/深色模式切换高对比度配色，避免白底泛白或黑底沉暗。
pub fn render_battery_tray_icon(
    renderer: &SoftwareRenderer,
    device: Option<&DeviceInfo>,
    _palette: &ThemePalette,
    low_threshold: u8,
    size: i32,
    light_taskbar: bool,
) -> windows::core::Result<HICON> {
    let size = size.clamp(16, 64);
    let dib = renderer.render_to_dib(size, size, |c| {
        let s = size as f32;
        let (level, charging, text) = match device {
            Some(d) => (d.level, d.charging, d.compact_level_text()),
            None => (None, false, "—".to_string()),
        };

        let (bg, border, fg, accent) = if light_taskbar {
            let acc = if charging {
                Color::rgb(0, 136, 208)
            } else if level.map(|v| low_threshold > 0 && v <= low_threshold).unwrap_or(false) {
                Color::rgb(214, 48, 49)
            } else if level.is_some() {
                Color::rgb(12, 166, 120)
            } else {
                Color::rgb(100, 112, 128)
            };
            (
                Color::rgba(255, 255, 255, 224),
                Color::rgba(15, 23, 42, 46),
                Color::rgb(20, 24, 34),
                acc,
            )
        } else {
            let acc = if charging {
                Color::rgb(79, 209, 255)
            } else if level.map(|v| low_threshold > 0 && v <= low_threshold).unwrap_or(false) {
                Color::rgb(255, 107, 107)
            } else if level.is_some() {
                Color::rgb(62, 230, 168)
            } else {
                Color::rgb(148, 163, 184)
            };
            (
                Color::rgba(22, 26, 36, 232),
                Color::rgba(255, 255, 255, 44),
                Color::rgb(246, 248, 252),
                acc,
            )
        };

        let pad = (s * 0.04).max(1.0);
        let radius = s * 0.24;
        c.fill_round_rect(pad, pad, s - pad * 2.0, s - pad * 2.0, radius, bg);
        c.stroke_round_rect(
            pad + 0.5,
            pad + 0.5,
            s - pad * 2.0 - 1.0,
            s - pad * 2.0 - 1.0,
            radius,
            (s * 0.032).max(1.0),
            border,
        );
        draw_battery_ring(c, s * 0.5, s * 0.5, s * 0.37, level, fg, accent, false);

        let font_size = if text.len() >= 3 {
            s * 0.36
        } else {
            s * 0.44
        };
        c.draw_text(
            &text,
            0.0,
            0.0,
            s,
            s,
            font_size,
            TextWeight::Bold,
            TextAlign::Center,
            fg,
        );
    })?;

    unsafe {
        let mask = CreateBitmap(size, size, 1, 1, None);
        let info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: dib.hbitmap,
        };
        let icon = CreateIconIndirect(&info);
        let _ = DeleteObject(mask);
        icon
    }
}
