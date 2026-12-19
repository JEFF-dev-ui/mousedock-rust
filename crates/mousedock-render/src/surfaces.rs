use mousedock_core::theme::Color;
use mousedock_core::{DeviceInfo, DeviceKind, SurfaceMode, TaskbarStyle, ThemePalette};

use crate::d2d::{DibSurface, SoftwareRenderer, TextAlign, TextWeight};
use crate::glyphs::{draw_battery_ring, draw_device_glyph, draw_filled_battery_glyph};

#[derive(Debug, Clone, Copy, Default)]
pub struct TaskbarAnimState {
    /// 胶囊悬停平滑过渡进度 `0.0..=1.0`。
    pub hover_t: f32,
    /// 左键按压微回弹进度 `0.0..=1.0`。
    pub press_t: f32,
    /// 滑动槽位高光索引（在设备槽位间平滑插值跟随鼠标）。
    pub slot_pos: f32,
    /// 槽位高光透明度 `0.0..=1.0`。
    pub slot_alpha: f32,
    /// 充电流光相位 `0.0..1.0`。
    pub charge_phase: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct SurfaceRenderOptions {
    pub low_threshold: u8,
    pub scale: f32,
    pub taskbar_style: TaskbarStyle,
    pub taskbar_bg_opacity: u8,
    pub taskbar_item_gap: i8,
    pub taskbar_anim: TaskbarAnimState,
    pub continuous_ring: bool,
    pub taskbar_light_theme: bool,
    pub taskbar_text_color: Option<Color>,
    pub taskbar_size_percent: f32,
    pub always_on_top: bool,
}

/// 计算任务栏现代胶囊在给定图文间距（`-6..=4`）下的逻辑尺寸：
/// 返回 `(item_w, sep_w, text_offset_x, text_w)`，供窗口尺寸、点击槽位与渲染三处共享对齐。
fn capsule_item_metrics(item_gap: i8) -> (f32, f32, f32, f32) {
    let g = item_gap.clamp(-6, 4) as f32;
    let item_w = (59.0 + g).clamp(51.0, 65.0);
    let sep_w = (6.0 + g * 0.35).clamp(3.5, 8.0);
    let text_x = (20.0 + g).clamp(14.0, 24.0);
    let text_w = (item_w - text_x - 0.5).max(34.0);
    (item_w, sep_w, text_x, text_w)
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    let t = t.clamp(0.0, 1.0);
    (a as f32 + (b as f32 - a as f32) * t).round().clamp(0.0, 255.0) as u8
}

fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    Color::rgba(
        lerp_u8(a.r, b.r, t),
        lerp_u8(a.g, b.g, t),
        lerp_u8(a.b, b.b, t),
        lerp_u8(a.a, b.a, t),
    )
}

/// 根据鼠标在任务栏胶囊中的 X 像素坐标计算命中的设备槽位索引（用于滑动高光跟随）。
pub fn taskbar_slot_from_x(
    x: i32,
    device_count: usize,
    style: TaskbarStyle,
    scale: f32,
    size_percent: f32,
    item_gap: i8,
) -> Option<usize> {
    let shown = device_count.clamp(1, 4);
    let s = scale * (size_percent.clamp(50.0, 150.0) / 100.0);
    let xf = x as f32;
    let idx = match style {
        TaskbarStyle::Capsule => {
            let (item_w, sep_w, _, _) = capsule_item_metrics(item_gap);
            let start = 8.0 * s;
            let stride = (item_w + sep_w) * s;
            ((xf - start) / stride).floor() as isize
        }
        TaskbarStyle::Card => {
            let start = 5.0 * s;
            let stride = 72.0 * s;
            ((xf - start) / stride).floor() as isize
        }
        TaskbarStyle::Ring => {
            let start = 6.0 * s;
            let stride = 74.0 * s;
            ((xf - start) / stride).floor() as isize
        }
    };
    if idx < 0 {
        Some(0)
    } else if (idx as usize) >= shown {
        Some(shown - 1)
    } else {
        Some(idx as usize)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockHeaderAction {
    Refresh,
    Pin,
    Settings,
    Hide,
}

/// 命中测试主悬浮卡片标题栏右上角 4 个快捷矢量按钮。
pub fn dock_header_hit_test(x: i32, y: i32, width: i32, scale: f32) -> Option<DockHeaderAction> {
    let xf = x as f32;
    let yf = y as f32;
    let wf = width as f32;
    let top = 12.0 * scale;
    let bottom = 39.0 * scale;
    if yf < top || yf > bottom {
        return None;
    }
    let btn_w = 27.0 * scale;
    let right_pad = 14.0 * scale;
    let actions = [
        DockHeaderAction::Refresh,
        DockHeaderAction::Pin,
        DockHeaderAction::Settings,
        DockHeaderAction::Hide,
    ];
    for (idx, act) in actions.iter().enumerate() {
        let rev = (actions.len() - idx) as f32;
        let bx0 = wf - right_pad - rev * btn_w;
        let bx1 = bx0 + btn_w;
        if xf >= bx0 && xf <= bx1 {
            return Some(*act);
        }
    }
    None
}

/// 根据原版 WPF 尺寸精确计算窗口像素宽高。
pub fn compute_surface_size(
    mode: SurfaceMode,
    devices: &[&DeviceInfo],
    opts: SurfaceRenderOptions,
) -> (i32, i32) {
    let s = opts.scale;
    let tb_scale = (opts.taskbar_size_percent.clamp(50.0, 150.0) / 100.0) * s;
    let count = devices.len().clamp(1, 6);
    let (w, h) = match mode {
        SurfaceMode::Taskbar => {
            let shown = devices.len().clamp(1, 4) as f32;
            let (bw, bh) = match opts.taskbar_style {
                TaskbarStyle::Capsule => {
                    let (item_w, sep_w, _, _) = capsule_item_metrics(opts.taskbar_item_gap);
                    let sep = (shown - 1.0).max(0.0) * sep_w;
                    (14.0 + shown * item_w + sep + 4.0, 36.0)
                }
                TaskbarStyle::Card => (shown * 72.0 + 10.0, 38.0),
                TaskbarStyle::Ring => (shown * 74.0 + 12.0, 38.0),
            };
            return ((bw * tb_scale).round() as i32, (bh * tb_scale).round() as i32);
        }
        SurfaceMode::Dock => {
            // 1:1 复刻 DockWindow.xaml: Width=316, 标题+设备卡片+底栏
            let rows_h = if devices.is_empty() {
                54.0
            } else {
                count as f32 * 80.0
            };
            (316.0, 12.0 + 34.0 + rows_h + 28.0 + 10.0)
        }
        SurfaceMode::Mini => {
            // 1:1 复刻 MiniWindow.xaml: 2 列网格卡片
            let shown = devices.len().clamp(1, 4);
            let cols = if shown == 1 { 1 } else { 2 };
            let rows = ((shown + 1) / 2).max(1);
            (cols as f32 * 96.0 + 24.0, rows as f32 * 66.0 + 20.0)
        }
        SurfaceMode::Edge => {
            // 1:1 复刻 ScreenEdgeWindow.cs: 垂直排列 40x56 DeviceBatteryBadge
            let shown = devices.len().clamp(1, 5) as f32;
            (48.0, shown * 60.0 + 8.0)
        }
        SurfaceMode::TrayOnly => (1.0, 1.0),
    };
    ((w * s).round() as i32, (h * s).round() as i32)
}

/// 1:1 复刻原版 MouseDock 的 4 种纯矢量常驻界面。
pub fn render_surface(
    renderer: &SoftwareRenderer,
    mode: SurfaceMode,
    devices: &[&DeviceInfo],
    palette: &ThemePalette,
    opts: SurfaceRenderOptions,
) -> windows::core::Result<DibSurface> {
    let (w, h) = compute_surface_size(mode, devices, opts);
    match mode {
        SurfaceMode::Taskbar => render_taskbar(renderer, w, h, devices, palette, opts),
        SurfaceMode::Dock => render_dock(renderer, w, h, devices, palette, opts),
        SurfaceMode::Mini => render_mini(renderer, w, h, devices, palette, opts),
        SurfaceMode::Edge => render_edge(renderer, w, h, devices, palette, opts),
        SurfaceMode::TrayOnly => renderer.render_to_dib(1, 1, |_| {}),
    }
}

fn render_taskbar(
    renderer: &SoftwareRenderer,
    w: i32,
    h: i32,
    devices: &[&DeviceInfo],
    palette: &ThemePalette,
    opts: SurfaceRenderOptions,
) -> windows::core::Result<DibSurface> {
    let s = opts.scale * (opts.taskbar_size_percent.clamp(50.0, 150.0) / 100.0);
    let fg = opts.taskbar_text_color.unwrap_or_else(|| {
        if opts.taskbar_light_theme {
            Color::rgb(22, 26, 34)
        } else {
            Color::rgb(244, 246, 250)
        }
    });
    let anim = opts.taskbar_anim;
    let hover_t = anim.hover_t.clamp(0.0, 1.0);
    let press_t = anim.press_t.clamp(0.0, 1.0);
    let bg_factor = (opts.taskbar_bg_opacity.min(100) as f32) / 100.0;
    let scale_bg = |c: Color, f: f32| -> Color {
        c.with_alpha((c.a as f32 * f.clamp(0.0, 1.0)).round() as u8)
    };

    renderer.render_to_dib(w, h, |c| {
        let wf = w as f32;
        let hf = h as f32;

        // 整个窗口范围铺一层极低透明度命中保护底（alpha >= 2），
        // 彻底杜绝 WS_EX_LAYERED 在透明缝隙/边缘像素点击穿透到下层任务栏！
        let hit_guard = if opts.taskbar_light_theme {
            Color::rgba(0, 0, 0, 2)
        } else {
            Color::rgba(255, 255, 255, 2)
        };
        c.fill_round_rect(0.0, 0.0, wf, hf, 10.0 * s, hit_guard);

        match opts.taskbar_style {
            TaskbarStyle::Capsule => {
                // 一体化现代任务栏胶囊：平滑悬停渐变 + 滑动槽位高光 + 按压微回弹 + 充电流光
                let inset = press_t * 0.85 * s;
                let pad = 2.0 * s + inset;
                let cx0 = pad;
                let cy0 = pad;
                let cw = (wf - pad * 2.0).max(1.0);
                let ch = (hf - pad * 2.0).max(1.0);
                let radius = (10.0 * s - inset * 0.5).max(4.0);

                let (bg_n_raw, bg_h_raw, bd_n_raw, bd_h_raw, sep_color, slot_hl_color) =
                    if opts.taskbar_light_theme {
                        (
                            Color::rgba(255, 255, 255, 235),
                            Color::rgba(255, 255, 255, 250),
                            Color::rgba(15, 23, 42, 42),
                            Color::rgba(15, 23, 42, 74),
                            Color::rgba(15, 23, 42, 26),
                            Color::rgba(15, 23, 42, 16),
                        )
                    } else {
                        (
                            Color::rgba(28, 32, 40, 232),
                            Color::rgba(46, 52, 66, 246),
                            Color::rgba(255, 255, 255, 52),
                            Color::rgba(255, 255, 255, 92),
                            Color::rgba(255, 255, 255, 30),
                            Color::rgba(255, 255, 255, 24),
                        )
                    };

                // 底板透明度可从 0%（全透明融入）到 100%（实心胶囊）自由调节；
                // 0% 透明时常态隐藏底板与边框，悬停时仍温柔浮现柔和底框，且外层 hit_guard 保证永不点穿。
                let bg_n = scale_bg(bg_n_raw, bg_factor);
                let bg_h = scale_bg(bg_h_raw, (bg_factor + 0.22).min(1.0));
                let bd_n = scale_bg(bd_n_raw, bg_factor);
                let bd_h = scale_bg(bd_h_raw, (bg_factor + 0.35).min(1.0));

                let bg = lerp_color(bg_n, bg_h, hover_t);
                let mut border = lerp_color(bd_n, bd_h, hover_t);
                if press_t > 0.01 {
                    border = lerp_color(border, palette.accent.with_alpha(190), press_t * 0.7);
                }

                if bg.a > 0 {
                    c.fill_round_rect(cx0, cy0, cw, ch, radius, bg);
                }
                if border.a > 0 {
                    c.stroke_round_rect(
                        cx0 + 0.5,
                        cy0 + 0.5,
                        cw - 1.0,
                        ch - 1.0,
                        radius,
                        1.0 * s,
                        border,
                    );
                }

                let (item_w_base, sep_w_base, text_x_base, text_w_base) =
                    capsule_item_metrics(opts.taskbar_item_gap);
                let inner_left = cx0 + 7.0 * s;
                let item_w = item_w_base * s;
                let sep_w = sep_w_base * s;

                // 滑动槽位高光块（鼠标在不同设备格之间移动时丝滑跟随）
                if anim.slot_alpha > 0.01 {
                    let max_idx = devices.len().clamp(1, 4).saturating_sub(1) as f32;
                    let clamped_slot = anim.slot_pos.clamp(0.0, max_idx);
                    let hl_x = inner_left + clamped_slot * (item_w + sep_w) - 2.5 * s;
                    let hl_y = cy0 + 2.5 * s;
                    let hl_w = item_w + 5.0 * s;
                    let hl_h = (ch - 5.0 * s).max(1.0);
                    let hl_alpha = (slot_hl_color.a as f32 * anim.slot_alpha.clamp(0.0, 1.0)).round() as u8;
                    if hl_alpha > 0 {
                        c.fill_round_rect(
                            hl_x,
                            hl_y,
                            hl_w,
                            hl_h,
                            7.5 * s,
                            slot_hl_color.with_alpha(hl_alpha),
                        );
                    }
                }

                if devices.is_empty() {
                    let gsize = 18.0 * s;
                    let gx = inner_left + 1.0 * s;
                    let gy = cy0 + (ch - gsize) * 0.5;
                    draw_filled_battery_glyph(
                        c,
                        DeviceKind::Mouse,
                        gx,
                        gy,
                        gsize,
                        None,
                        false,
                        false,
                        opts.taskbar_light_theme,
                        185,
                        0.0,
                    );
                    c.draw_text(
                        "—",
                        inner_left + text_x_base * s,
                        cy0,
                        text_w_base * s,
                        ch,
                        12.5 * s,
                        TextWeight::SemiBold,
                        TextAlign::Center,
                        fg.with_alpha(185),
                    );
                    return;
                }

                for (i, dev) in devices.iter().take(4).enumerate() {
                    let ix = inner_left + i as f32 * (item_w + sep_w);
                    if i > 0 {
                        let sx = ix - sep_w * 0.5;
                        c.draw_line(
                            sx,
                            cy0 + 8.0 * s,
                            sx,
                            cy0 + ch - 8.0 * s,
                            1.0 * s,
                            sep_color,
                        );
                    }

                    let opacity = if dev.stale { 130u8 } else { 255u8 };
                    let fg_dev = fg.with_alpha(opacity);
                    let is_low = dev.is_low_battery(opts.low_threshold);
                    let num_color = if is_low {
                        palette.accent_low.with_alpha(opacity)
                    } else if dev.charging {
                        palette.accent_charging.with_alpha(opacity)
                    } else {
                        fg_dev
                    };

                    // 左侧：18x18 图标内自底向上液位填充（无外部冗余电量条，简洁直观）
                    let gsize = 18.0 * s;
                    let gx = ix + 1.0 * s;
                    let gy = cy0 + (ch - gsize) * 0.5;
                    draw_filled_battery_glyph(
                        c,
                        dev.kind,
                        gx,
                        gy,
                        gsize,
                        dev.level,
                        dev.charging,
                        is_low,
                        opts.taskbar_light_theme,
                        opacity,
                        anim.charge_phase,
                    );

                    // 右侧：垂直居中清晰百分比文字
                    let txt = if let Some(lvl) = dev.level {
                        format!("{lvl}%")
                    } else if !dev.battery_band.is_empty() {
                        dev.battery_band.clone()
                    } else {
                        "—".to_string()
                    };
                    c.draw_text(
                        &txt,
                        ix + text_x_base * s,
                        cy0,
                        text_w_base * s,
                        ch,
                        12.5 * s,
                        TextWeight::SemiBold,
                        TextAlign::Center,
                        num_color,
                    );
                }
            }
            TaskbarStyle::Card => {
                // 独立微卡片样式：平滑悬停高亮 + 按压微缩 + 连续防穿透底框
                let (bg_n_raw, bg_h_raw, bd_n_raw, bd_h_raw) = if opts.taskbar_light_theme {
                    (
                        Color::rgba(255, 255, 255, 230),
                        Color::rgba(255, 255, 255, 246),
                        Color::rgba(15, 23, 42, 38),
                        Color::rgba(15, 23, 42, 68),
                    )
                } else {
                    (
                        Color::rgba(0x14, 0x16, 0x1C, 215),
                        Color::rgba(38, 44, 56, 235),
                        Color::rgba(255, 255, 255, 56),
                        Color::rgba(255, 255, 255, 90),
                    )
                };
                let card_bg = lerp_color(
                    scale_bg(bg_n_raw, bg_factor),
                    scale_bg(bg_h_raw, (bg_factor + 0.22).min(1.0)),
                    hover_t,
                );
                let card_border = lerp_color(
                    scale_bg(bd_n_raw, bg_factor),
                    scale_bg(bd_h_raw, (bg_factor + 0.35).min(1.0)),
                    hover_t,
                );
                let inset = press_t * 0.7 * s;

                if devices.is_empty() {
                    c.fill_round_rect(4.0 * s + inset, 2.0 * s + inset, wf - 8.0 * s - inset * 2.0, hf - 4.0 * s - inset * 2.0, 8.0 * s, card_bg);
                    c.stroke_round_rect(4.0 * s + inset, 2.0 * s + inset, wf - 8.0 * s - inset * 2.0, hf - 4.0 * s - inset * 2.0, 8.0 * s, 1.0 * s, card_border);
                    draw_device_glyph(c, DeviceKind::Mouse, 12.0 * s, 10.5 * s, 17.0 * s, 2.0, fg.with_alpha(170));
                    c.draw_text("—", 32.0 * s, 0.0, 34.0 * s, hf, 13.0 * s, TextWeight::Bold, TextAlign::Center, fg.with_alpha(180));
                    return;
                }

                for (i, dev) in devices.iter().take(4).enumerate() {
                    let opacity = if dev.stale { 120u8 } else { 255u8 };
                    let fg_dev = fg.with_alpha(opacity);
                    let num_color = if dev.is_low_battery(opts.low_threshold) {
                        palette.accent_low.with_alpha(opacity)
                    } else if dev.charging {
                        palette.accent_charging.with_alpha(opacity)
                    } else {
                        fg_dev
                    };
                    let x0 = (5.0 + i as f32 * 72.0) * s + inset;
                    let cw = 66.0 * s - inset * 2.0;
                    let ch = hf - 4.0 * s - inset * 2.0;
                    let y0 = 2.0 * s + inset;
                    c.fill_round_rect(x0, y0, cw, ch, 8.0 * s, card_bg);
                    c.stroke_round_rect(x0, y0, cw, ch, 8.0 * s, 1.0 * s, card_border);
                    draw_filled_battery_glyph(
                        c,
                        dev.kind,
                        x0 + 6.5 * s,
                        y0 + (ch - 18.0 * s) * 0.5,
                        18.0 * s,
                        dev.level,
                        dev.charging,
                        dev.is_low_battery(opts.low_threshold),
                        opts.taskbar_light_theme,
                        opacity,
                        anim.charge_phase,
                    );
                    c.draw_text(
                        &dev.compact_level_text(),
                        x0 + 26.0 * s,
                        y0,
                        36.0 * s,
                        ch,
                        13.0 * s,
                        TextWeight::Bold,
                        TextAlign::Center,
                        num_color,
                    );
                }
            }
            TaskbarStyle::Ring => {
                // 环内数字样式：平滑悬停胶囊渐变底框 + 完整防穿透范围
                let inset = press_t * 0.7 * s;
                let pad = 2.0 * s + inset;
                let (bg_n_raw, bg_h_raw, bd_n_raw, bd_h_raw) = if opts.taskbar_light_theme {
                    (
                        Color::rgba(255, 255, 255, 185),
                        Color::rgba(255, 255, 255, 226),
                        Color::rgba(15, 23, 42, 32),
                        Color::rgba(15, 23, 42, 58),
                    )
                } else {
                    (
                        Color::rgba(34, 38, 48, 175),
                        Color::rgba(50, 56, 70, 218),
                        Color::rgba(255, 255, 255, 40),
                        Color::rgba(255, 255, 255, 80),
                    )
                };
                let bg = lerp_color(
                    scale_bg(bg_n_raw, bg_factor),
                    scale_bg(bg_h_raw, (bg_factor + 0.20).min(1.0)),
                    hover_t,
                );
                let border = lerp_color(
                    scale_bg(bd_n_raw, bg_factor),
                    scale_bg(bd_h_raw, (bg_factor + 0.30).min(1.0)),
                    hover_t,
                );
                if bg.a > 0 {
                    c.fill_round_rect(pad, pad, wf - pad * 2.0, hf - pad * 2.0, 9.0 * s, bg);
                }
                if border.a > 0 {
                    c.stroke_round_rect(pad + 0.5, pad + 0.5, wf - pad * 2.0 - 1.0, hf - pad * 2.0 - 1.0, 9.0 * s, 1.0 * s, border);
                }

                let cy = hf * 0.5;
                if devices.is_empty() {
                    let cx = 25.0 * s;
                    draw_battery_ring(c, cx, cy, 12.5 * s, None, fg, palette.ring_fill, opts.continuous_ring);
                    draw_device_glyph(c, DeviceKind::Mouse, cx - 8.0 * s, cy - 8.0 * s, 16.0 * s, 1.8, fg.with_alpha(175));
                    c.draw_text("—", 43.0 * s, 0.0, 32.0 * s, hf, 12.0 * s, TextWeight::SemiBold, TextAlign::Center, fg.with_alpha(185));
                    return;
                }

                for (i, dev) in devices.iter().take(4).enumerate() {
                    let opacity = if dev.stale { 120u8 } else { 255u8 };
                    let accent = palette
                        .battery_color(dev.level, dev.charging, opts.low_threshold)
                        .with_alpha(opacity);
                    let fg_dev = fg.with_alpha(opacity);
                    let num_color = if dev.is_low_battery(opts.low_threshold) {
                        palette.accent_low.with_alpha(opacity)
                    } else if dev.charging {
                        palette.accent_charging.with_alpha(opacity)
                    } else {
                        fg_dev
                    };

                    let x0 = (6.0 + i as f32 * 74.0) * s;
                    let cx = x0 + 19.0 * s;
                    let radius = 12.5 * s;
                    draw_battery_ring(c, cx, cy, radius, dev.level, fg_dev, accent, opts.continuous_ring);
                    let gsize = if dev.kind == DeviceKind::Headset {
                        radius * 1.3
                    } else {
                        radius * 1.52
                    };
                    draw_device_glyph(c, dev.kind, cx - gsize * 0.5, cy - gsize * 0.5, gsize, 1.8, fg_dev);
                    c.draw_text(
                        &dev.compact_level_text(),
                        x0 + 38.0 * s,
                        0.0,
                        33.0 * s,
                        hf,
                        12.0 * s,
                        TextWeight::SemiBold,
                        TextAlign::Center,
                        num_color,
                    );
                }
            }
        }
    })
}

/// 1:1 复刻 DockWindow.xaml：316px 渐变主卡片 + Logo 方块 + 设备卡片行 + MeterBar + 底栏文案。
fn render_dock(
    renderer: &SoftwareRenderer,
    w: i32,
    h: i32,
    devices: &[&DeviceInfo],
    palette: &ThemePalette,
    opts: SurfaceRenderOptions,
) -> windows::core::Result<DibSurface> {
    let s = opts.scale;
    renderer.render_to_dib(w, h, |c| {
        let wf = w as f32;
        let hf = h as f32;
        // 渐变主卡片背景（StartPoint 0.1,0 -> EndPoint 0.9,1）
        c.fill_round_rect_gradient(
            0.5,
            0.5,
            wf - 1.0,
            hf - 1.0,
            16.0 * s,
            (0.1, 0.0),
            (0.9, 1.0),
            palette.bg_top,
            palette.bg_bottom,
        );
        c.stroke_round_rect(0.5, 0.5, wf - 1.0, hf - 1.0, 16.0 * s, 1.0 * s, palette.border);

        // 标题行：14x14 圆角 5 渐变 Logo 方块 + MouseDock 14 SemiBold
        let header_y = 14.0 * s;
        c.fill_round_rect_gradient(
            22.0 * s,
            header_y + 5.0 * s,
            14.0 * s,
            14.0 * s,
            5.0 * s,
            (0.0, 0.0),
            (1.0, 1.0),
            palette.accent,
            palette.accent2,
        );
        c.draw_text(
            "MouseDock",
            42.0 * s,
            header_y,
            130.0 * s,
            24.0 * s,
            14.0 * s,
            TextWeight::SemiBold,
            TextAlign::Left,
            palette.text_primary,
        );

        // 右上角 4 个原版线性快捷按钮：刷新 / 置顶 / 设置 / 收起
        let btn_w = 27.0 * s;
        let btn_y = header_y;
        let btn_c = palette.text_primary.with_alpha(205);
        let right_pad = 14.0 * s;
        // 1) 刷新
        let rx = wf - right_pad - 4.0 * btn_w + btn_w * 0.5;
        let ry = btn_y + 12.0 * s;
        c.stroke_arc(rx, ry, 5.2 * s, 30.0, 290.0, 1.35 * s, btn_c);
        c.draw_line(rx + 2.8 * s, ry - 4.5 * s, rx + 5.2 * s, ry - 2.0 * s, 1.35 * s, btn_c);
        c.draw_line(rx + 5.2 * s, ry - 2.0 * s, rx + 2.2 * s, ry - 1.5 * s, 1.35 * s, btn_c);
        // 2) 置顶（开启时高亮强调色）
        let px = wf - right_pad - 3.0 * btn_w + btn_w * 0.5;
        let pin_c = if opts.always_on_top { palette.accent } else { btn_c };
        c.draw_line(px - 3.0 * s, ry - 5.0 * s, px + 3.0 * s, ry - 5.0 * s, 1.35 * s, pin_c);
        c.stroke_polyline(
            &[
                (px - 2.0 * s, ry - 5.0 * s),
                (px - 2.0 * s, ry - 1.0 * s),
                (px - 4.5 * s, ry + 2.0 * s),
                (px + 4.5 * s, ry + 2.0 * s),
                (px + 2.0 * s, ry - 1.0 * s),
                (px + 2.0 * s, ry - 5.0 * s),
            ],
            false,
            1.35 * s,
            pin_c,
        );
        c.draw_line(px, ry + 2.0 * s, px, ry + 6.0 * s, 1.35 * s, pin_c);
        // 3) 设置（齿轮）
        let sx = wf - right_pad - 2.0 * btn_w + btn_w * 0.5;
        c.stroke_circle(sx, ry, 4.4 * s, 1.35 * s, btn_c);
        c.fill_circle(sx, ry, 1.6 * s, btn_c);
        for deg in (0..360).step_by(60) {
            let rad = (deg as f32).to_radians();
            c.draw_line(
                sx + 4.4 * s * rad.cos(),
                ry + 4.4 * s * rad.sin(),
                sx + 6.2 * s * rad.cos(),
                ry + 6.2 * s * rad.sin(),
                1.3 * s,
                btn_c,
            );
        }
        // 4) 收起（横线）
        let hx = wf - right_pad - 1.0 * btn_w + btn_w * 0.5;
        c.draw_line(hx - 5.0 * s, ry, hx + 5.0 * s, ry, 1.45 * s, btn_c);

        let list_top = 46.0 * s;
        if devices.is_empty() {
            c.draw_text(
                "未发现无线外设，右键可切换模式",
                15.0 * s,
                list_top + 6.0 * s,
                wf - 30.0 * s,
                38.0 * s,
                12.0 * s,
                TextWeight::Normal,
                TextAlign::Center,
                palette.text_secondary,
            );
        } else {
            for (i, dev) in devices.iter().take(6).enumerate() {
                let row_y = list_top + i as f32 * 80.0 * s;
                let row_h = 74.0 * s;
                let row_x = 15.0 * s;
                let row_w = wf - 30.0 * s;

                // 设备行圆角 10 描边卡片
                c.stroke_round_rect(row_x, row_y, row_w, row_h, 10.0 * s, 1.0 * s, palette.bar_track);

                // 左侧 20x20 线性设备图标
                draw_device_glyph(
                    c,
                    dev.kind,
                    row_x + 10.0 * s,
                    row_y + (row_h - 20.0 * s) * 0.5,
                    20.0 * s,
                    1.6,
                    palette.text_primary,
                );

                // 中间三行文字：MetaLabel / DisplayName / StatusText
                let tx = row_x + 40.0 * s;
                let tw = 156.0 * s;
                let meta = format!("{} · {}", dev.kind.label_zh(), dev.transport);
                c.draw_text(
                    &meta,
                    tx,
                    row_y + 8.0 * s,
                    tw,
                    16.0 * s,
                    11.5 * s,
                    TextWeight::Normal,
                    TextAlign::Left,
                    palette.text_secondary,
                );
                c.draw_text(
                    dev.display_name(),
                    tx,
                    row_y + 26.0 * s,
                    tw,
                    20.0 * s,
                    14.0 * s,
                    TextWeight::Medium,
                    TextAlign::Left,
                    palette.text_primary,
                );
                let status_owned;
                let status = if let Some(tws) = dev.tws_summary() {
                    status_owned = tws;
                    status_owned.as_str()
                } else if !dev.connected {
                    "待机"
                } else if dev.stale {
                    "已过期 · 上次读数待刷新"
                } else if !dev.battery_band.is_empty() && dev.level.is_none() {
                    "系统电量档位 · 非精确百分比"
                } else if dev.charging {
                    "已连接 · 充电中"
                } else if dev.level.is_none() {
                    "电量暂不可用"
                } else {
                    "已连接"
                };
                c.draw_text(
                    status,
                    tx,
                    row_y + 48.0 * s,
                    tw,
                    16.0 * s,
                    11.5 * s,
                    TextWeight::Normal,
                    TextAlign::Left,
                    palette.text_secondary,
                );

                // 右侧：24pt SemiBold 百分比 + 56x4 渐变 MeterBar（Stale 时降低透明度）
                let val_alpha = if dev.stale { 120u8 } else { 255u8 };
                let pct_color = if dev.is_low_battery(opts.low_threshold) {
                    palette.accent_low.with_alpha(val_alpha)
                } else if dev.charging {
                    palette.accent_charging.with_alpha(val_alpha)
                } else {
                    palette.text_primary.with_alpha(val_alpha)
                };
                c.draw_text(
                    &dev.level_text(),
                    row_x + row_w - 86.0 * s,
                    row_y + 12.0 * s,
                    76.0 * s,
                    32.0 * s,
                    22.0 * s,
                    TextWeight::SemiBold,
                    TextAlign::Right,
                    pct_color,
                );

                let bar_w = 56.0 * s;
                let bar_h = 4.0 * s;
                let bar_x = row_x + row_w - bar_w - 10.0 * s;
                let bar_y = row_y + 52.0 * s;
                c.fill_round_rect(bar_x, bar_y, bar_w, bar_h, 2.0 * s, palette.bar_track);
                if let Some(pct) = dev.level {
                    let fill_w = (bar_w * (pct as f32 / 100.0)).max(bar_h);
                    c.fill_round_rect_gradient(
                        bar_x,
                        bar_y,
                        fill_w.min(bar_w),
                        bar_h,
                        2.0 * s,
                        (0.0, 0.5),
                        (1.0, 0.5),
                        palette.accent,
                        palette.accent2,
                    );
                }
            }
        }

        // 底栏
        c.draw_text(
            "安静常驻，抬眼即见。",
            21.0 * s,
            hf - 30.0 * s,
            wf - 42.0 * s,
            20.0 * s,
            11.5 * s,
            TextWeight::Normal,
            TextAlign::Left,
            palette.text_secondary,
        );
    })
}

/// 1:1 复刻 MiniWindow.xaml：圆角 18 渐变底 + 2 列圆角 12 子卡片（图标 + 18pt 粗体数字 + 型号）。
fn render_mini(
    renderer: &SoftwareRenderer,
    w: i32,
    h: i32,
    devices: &[&DeviceInfo],
    palette: &ThemePalette,
    opts: SurfaceRenderOptions,
) -> windows::core::Result<DibSurface> {
    let s = opts.scale;
    renderer.render_to_dib(w, h, |c| {
        let wf = w as f32;
        let hf = h as f32;
        c.fill_round_rect_gradient(
            0.5,
            0.5,
            wf - 1.0,
            hf - 1.0,
            18.0 * s,
            (0.1, 0.0),
            (0.9, 1.0),
            palette.bg_top,
            palette.bg_bottom,
        );
        c.stroke_round_rect(0.5, 0.5, wf - 1.0, hf - 1.0, 18.0 * s, 1.0 * s, palette.border);

        if devices.is_empty() {
            c.draw_text(
                "未选择显示设备",
                10.0 * s,
                0.0,
                wf - 20.0 * s,
                hf,
                11.0 * s,
                TextWeight::Normal,
                TextAlign::Center,
                palette.text_secondary,
            );
            return;
        }

        let cell_bg = if palette.is_light {
            Color::rgba(15, 23, 42, 14)
        } else {
            Color::rgba(255, 255, 255, 16)
        };
        let shown = &devices[..devices.len().min(4)];
        for (i, dev) in shown.iter().enumerate() {
            let col = (i % 2) as f32;
            let row = (i / 2) as f32;
            let cx = (12.0 + col * 96.0 + 3.0) * s;
            let cy = (10.0 + row * 66.0 + 3.0) * s;
            let cw = 90.0 * s;
            let ch = 60.0 * s;
            c.fill_round_rect(cx, cy, cw, ch, 12.0 * s, cell_bg);

            draw_device_glyph(
                c,
                dev.kind,
                cx + 9.0 * s,
                cy + 6.0 * s,
                13.0 * s,
                1.6,
                palette.text_primary.with_alpha(170),
            );

            let pct_color = if dev.is_low_battery(opts.low_threshold) {
                palette.accent_low
            } else if dev.charging {
                palette.accent_charging
            } else {
                palette.text_primary
            };
            let mini_txt = if !dev.connected {
                "离线".to_string()
            } else if dev.level.is_some() {
                dev.level_text()
            } else {
                "未知".to_string()
            };
            c.draw_text(
                &mini_txt,
                cx + 9.0 * s,
                cy + 20.0 * s,
                cw - 18.0 * s,
                22.0 * s,
                17.5 * s,
                TextWeight::Bold,
                TextAlign::Left,
                pct_color,
            );
            c.draw_text(
                dev.display_name(),
                cx + 9.0 * s,
                cy + 43.0 * s,
                cw - 18.0 * s,
                13.0 * s,
                9.5 * s,
                TextWeight::SemiBold,
                TextAlign::Left,
                palette.text_secondary,
            );
        }
    })
}

/// 1:1 复刻 ScreenEdgeWindow.cs：全透明底垂直三段电量环 + 环内图标 + 下方数字。
fn render_edge(
    renderer: &SoftwareRenderer,
    w: i32,
    h: i32,
    devices: &[&DeviceInfo],
    palette: &ThemePalette,
    opts: SurfaceRenderOptions,
) -> windows::core::Result<DibSurface> {
    let s = opts.scale;
    let fg = Color::rgb(0xF5, 0xF5, 0xF5);
    renderer.render_to_dib(w, h, |c| {
        if devices.is_empty() {
            let cx = 24.0 * s;
            let cy = 24.0 * s;
            draw_battery_ring(c, cx, cy, 13.0 * s, None, fg, palette.ring_fill, opts.continuous_ring);
            draw_device_glyph(c, DeviceKind::Mouse, cx - 8.5 * s, cy - 8.5 * s, 17.0 * s, 1.8, fg.with_alpha(180));
            c.draw_text("—", 0.0, 40.0 * s, 48.0 * s, 16.0 * s, 11.0 * s, TextWeight::SemiBold, TextAlign::Center, fg.with_alpha(190));
            return;
        }
        for (i, dev) in devices.iter().take(5).enumerate() {
            let y0 = (4.0 + i as f32 * 60.0) * s;
            let cx = 24.0 * s;
            let cy = y0 + 20.0 * s;
            let radius = 13.0 * s;
            let accent = palette.battery_color(dev.level, dev.charging, opts.low_threshold);
            draw_battery_ring(c, cx, cy, radius, dev.level, fg, accent, opts.continuous_ring);
            let gsize = if dev.kind == DeviceKind::Headset {
                radius * 1.3
            } else {
                radius * 1.55
            };
            draw_device_glyph(c, dev.kind, cx - gsize * 0.5, cy - gsize * 0.5, gsize, 1.8, fg);
            let num_color = if dev.is_low_battery(opts.low_threshold) {
                palette.accent_low
            } else if dev.charging {
                palette.accent_charging
            } else {
                fg
            };
            c.draw_text(
                &dev.compact_level_text(),
                0.0,
                y0 + 40.0 * s,
                48.0 * s,
                16.0 * s,
                11.0 * s,
                TextWeight::SemiBold,
                TextAlign::Center,
                num_color,
            );
        }
    })
}
