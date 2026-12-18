use mousedock_core::{DeviceInfo, ThemePalette};
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};

use crate::d2d::{SoftwareRenderer, TextAlign, TextWeight};
use crate::glyphs::draw_battery_ring;

/// 用软件 Direct2D 绘制与原版一致风格的系统托盘矢量图标（圆环刻度 + 居中数字）。
pub fn render_battery_tray_icon(
    renderer: &SoftwareRenderer,
    device: Option<&DeviceInfo>,
    palette: &ThemePalette,
    low_threshold: u8,
    size: i32,
) -> windows::core::Result<HICON> {
    let size = size.clamp(16, 64);
    let dib = renderer.render_to_dib(size, size, |c| {
        let s = size as f32;
        let (level, charging, text) = match device {
            Some(d) => (d.level, d.charging, d.compact_level_text()),
            None => (None, false, "—".to_string()),
        };
        let accent = palette.battery_color(level, charging, low_threshold);

        // 柔和深底圆角块 + 标志性三段圆环 + 居中数字
        let pad = (s * 0.04).max(1.0);
        c.fill_round_rect(
            pad,
            pad,
            s - pad * 2.0,
            s - pad * 2.0,
            s * 0.24,
            palette.bg_top,
        );
        draw_battery_ring(
            c,
            s * 0.5,
            s * 0.5,
            s * 0.37,
            level,
            palette.text_primary,
            accent,
            false,
        );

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
            palette.text_primary,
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
