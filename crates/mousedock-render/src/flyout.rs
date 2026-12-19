use mousedock_core::theme::Color;
use mousedock_core::{DeviceInfo, DeviceKind, TaskbarAnchor, TaskbarStyle, ThemePalette};

use crate::d2d::{DibSurface, SoftwareRenderer, TextAlign, TextWeight};
use crate::glyphs::draw_filled_battery_glyph;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlyoutAction {
    Refresh,
    OpenSettings,
    OpenMoreMenu,
    SetDpi(u16),
    AudioVolDown,
    AudioVolUp,
    AudioToggleMute,
    AudioToggleMicMute,
    StyleCapsule,
    StyleRing,
    StyleCard,
    AnchorLeft,
    AnchorIconsLeft,
    AnchorIconsRight,
    AnchorTray,
    BgOpacity(u8),
    ThemeDusk,
    ThemeMint,
    ThemeCloud,
    ThemeFrost,
    SwitchToDock,
    ExitApp,
    DeviceRow(usize),
}

#[derive(Debug, Clone, Copy)]
pub struct FlyoutHitZone {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub action: FlyoutAction,
}

#[derive(Debug, Clone, Copy)]
pub struct FlyoutRenderOptions {
    pub scale: f32,
    pub low_threshold: u8,
    pub taskbar_style: TaskbarStyle,
    pub taskbar_anchor: TaskbarAnchor,
    pub taskbar_bg_opacity: u8,
    pub hovered: Option<FlyoutAction>,
    pub charge_phase: f32,
    pub refresh_spin_deg: f32,
    pub refreshing: bool,
    pub current_dpi: Option<u32>,
    pub audio_volume: Option<u8>,
    pub audio_muted: bool,
    pub mic_muted: Option<bool>,
}

fn has_mouse_device(devices: &[&DeviceInfo]) -> bool {
    devices.iter().any(|d| d.kind == DeviceKind::Mouse)
}

pub fn compute_flyout_size(devices: &[&DeviceInfo], scale: f32) -> (i32, i32) {
    let shown = devices.len().min(6);
    let rows_h = if shown == 0 {
        56.0
    } else {
        shown as f32 * 64.0
    };
    // 快捷外设操作栏：有鼠标时显示 DPI + 音频两行 (62)，否则显示音频一行 (32)
    let quick_h = if has_mouse_device(devices) { 64.0 } else { 34.0 };
    // 顶部栏 42 + 列表 + 快捷操作区 + 分隔线 10 + 底部四行控制栏 136 + 边距 12
    let w = 312.0;
    let h = 42.0 + rows_h + quick_h + 10.0 + 136.0 + 12.0;
    ((w * scale).round() as i32, (h * scale).round() as i32)
}

/// 渲染左键点击任务栏胶囊弹出的现代纯矢量浮层面板，并返回全部可点击热区。
pub fn render_flyout(
    renderer: &SoftwareRenderer,
    devices: &[&DeviceInfo],
    palette: &ThemePalette,
    opts: FlyoutRenderOptions,
) -> windows::core::Result<(DibSurface, Vec<FlyoutHitZone>)> {
    let s = opts.scale;
    let (w, h) = compute_flyout_size(devices, s);
    let mut hits = Vec::with_capacity(20);

    let dib = renderer.render_to_dib(w, h, |c| {
        let wf = w as f32;
        let hf = h as f32;

        // 外层柔和微阴影边框 + 渐变圆角主面板
        c.fill_round_rect_gradient(
            1.0,
            1.0,
            wf - 2.0,
            hf - 2.0,
            14.0 * s,
            (0.08, 0.0),
            (0.92, 1.0),
            palette.bg_top,
            palette.bg_bottom,
        );
        c.stroke_round_rect(
            1.0,
            1.0,
            wf - 2.0,
            hf - 2.0,
            14.0 * s,
            1.0 * s,
            palette.border,
        );

        let pad = 14.0 * s;
        let hover_fill = if palette.is_light {
            Color::rgba(15, 23, 42, 18)
        } else {
            Color::rgba(255, 255, 255, 24)
        };
        let card_bg = if palette.is_light {
            Color::rgba(15, 23, 42, 10)
        } else {
            Color::rgba(255, 255, 255, 13)
        };
        let card_hover_bg = if palette.is_light {
            Color::rgba(15, 23, 42, 20)
        } else {
            Color::rgba(255, 255, 255, 25)
        };

        // ── 顶部标题栏 ──
        let top_y = 11.0 * s;
        c.fill_round_rect_gradient(
            pad,
            top_y + 4.0 * s,
            13.0 * s,
            13.0 * s,
            4.5 * s,
            (0.0, 0.0),
            (1.0, 1.0),
            palette.accent,
            palette.accent2,
        );
        c.draw_text(
            "MouseDock",
            pad + 19.0 * s,
            top_y,
            96.0 * s,
            21.0 * s,
            13.5 * s,
            TextWeight::SemiBold,
            TextAlign::Left,
            palette.text_primary,
        );

        // 设备数量小徽章
        let count_txt = if devices.is_empty() {
            "等待连接".to_string()
        } else {
            format!("{} 台外设", devices.len())
        };
        let badge_x = pad + 106.0 * s;
        c.fill_round_rect(badge_x, top_y + 2.5 * s, 56.0 * s, 16.0 * s, 8.0 * s, card_bg);
        c.draw_text(
            &count_txt,
            badge_x,
            top_y + 2.0 * s,
            56.0 * s,
            17.0 * s,
            9.5 * s,
            TextWeight::Medium,
            TextAlign::Center,
            palette.text_secondary,
        );

        // 右上角 3 个矢量图标按钮：刷新 / 设置 / 更多菜单
        let btn_s = 24.0 * s;
        let btn_gap = 4.0 * s;
        let header_btns = [
            (FlyoutAction::Refresh, 0),
            (FlyoutAction::OpenSettings, 1),
            (FlyoutAction::OpenMoreMenu, 2),
        ];
        for (act, idx) in header_btns {
            let rev = (3 - idx) as f32;
            let bx = wf - pad - rev * btn_s - (2 - idx) as f32 * btn_gap;
            let by = top_y - 1.5 * s;
            if opts.hovered == Some(act) {
                c.fill_round_rect(bx, by, btn_s, btn_s, 7.0 * s, hover_fill);
            }
            let cx = bx + btn_s * 0.5;
            let cy = by + btn_s * 0.5;
            let ic = if opts.hovered == Some(act) {
                palette.text_primary
            } else {
                palette.text_primary.with_alpha(195)
            };
            match act {
                FlyoutAction::Refresh => {
                    let r = 4.9 * s;
                    let start_deg = 95.0 + opts.refresh_spin_deg;
                    let sweep_deg = 275.0;
                    let end_rad = (start_deg + sweep_deg).to_radians();
                    c.stroke_arc(cx, cy, r, start_deg, sweep_deg, 1.45 * s, ic);
                    // 精确绑定在圆弧末端并随旋转同步转动的顺时针 V 形箭头
                    let ex = cx + r * end_rad.sin();
                    let ey = cy - r * end_rad.cos();
                    let tx = end_rad.cos();
                    let ty = end_rad.sin();
                    let nx = end_rad.sin();
                    let ny = -end_rad.cos();
                    c.draw_line(
                        ex - 2.3 * s * tx + 1.5 * s * nx,
                        ey - 2.3 * s * ty + 1.5 * s * ny,
                        ex,
                        ey,
                        1.45 * s,
                        ic,
                    );
                    c.draw_line(
                        ex - 2.3 * s * tx - 1.7 * s * nx,
                        ey - 2.3 * s * ty - 1.7 * s * ny,
                        ex,
                        ey,
                        1.45 * s,
                        ic,
                    );
                }
                FlyoutAction::OpenSettings => {
                    c.stroke_circle(cx, cy, 4.1 * s, 1.3 * s, ic);
                    c.fill_circle(cx, cy, 1.5 * s, ic);
                    for deg in (0..360).step_by(60) {
                        let rad = (deg as f32).to_radians();
                        c.draw_line(
                            cx + 4.1 * s * rad.cos(),
                            cy + 4.1 * s * rad.sin(),
                            cx + 5.8 * s * rad.cos(),
                            cy + 5.8 * s * rad.sin(),
                            1.25 * s,
                            ic,
                        );
                    }
                }
                FlyoutAction::OpenMoreMenu => {
                    for dx in [-4.5f32, 0.0, 4.5] {
                        c.fill_circle(cx + dx * s, cy, 1.35 * s, ic);
                    }
                }
                _ => {}
            }
            hits.push(FlyoutHitZone {
                x: bx,
                y: by,
                w: btn_s,
                h: btn_s,
                action: act,
            });
        }

        // ── 外设列表区 ──
        let list_y = 42.0 * s;
        if devices.is_empty() {
            c.fill_round_rect(pad, list_y, wf - pad * 2.0, 50.0 * s, 10.0 * s, card_bg);
            c.draw_text(
                "未发现无线外设，点击右上角刷新",
                pad,
                list_y,
                wf - pad * 2.0,
                50.0 * s,
                11.5 * s,
                TextWeight::Normal,
                TextAlign::Center,
                palette.text_secondary,
            );
        } else {
            for (i, dev) in devices.iter().take(6).enumerate() {
                let ry = list_y + i as f32 * 64.0 * s;
                let rh = 58.0 * s;
                let rw = wf - pad * 2.0;
                let is_hov = opts.hovered == Some(FlyoutAction::DeviceRow(i));

                c.fill_round_rect(
                    pad,
                    ry,
                    rw,
                    rh,
                    10.0 * s,
                    if is_hov { card_hover_bg } else { card_bg },
                );
                if is_hov {
                    c.stroke_round_rect(
                        pad + 0.5,
                        ry + 0.5,
                        rw - 1.0,
                        rh - 1.0,
                        10.0 * s,
                        1.0 * s,
                        palette.border,
                    );
                }

                let val_alpha = if dev.stale { 130u8 } else { 255u8 };
                let is_low = dev.is_low_battery(opts.low_threshold);

                // 图标胶囊底 + 图标内液位填充设备图标
                let icon_box_x = pad + 9.0 * s;
                let icon_box_y = ry + (rh - 34.0 * s) * 0.5;
                c.fill_round_rect(
                    icon_box_x,
                    icon_box_y,
                    34.0 * s,
                    34.0 * s,
                    9.0 * s,
                    if palette.is_light {
                        Color::rgba(15, 23, 42, 12)
                    } else {
                        Color::rgba(255, 255, 255, 16)
                    },
                );
                draw_filled_battery_glyph(
                    c,
                    dev.kind,
                    icon_box_x + 6.0 * s,
                    icon_box_y + 6.0 * s,
                    22.0 * s,
                    dev.level,
                    dev.charging,
                    is_low,
                    palette.is_light,
                    val_alpha,
                    opts.charge_phase,
                );

                // 名称 + 状态副标题
                let tx = pad + 51.0 * s;
                let tw = rw - 134.0 * s;
                c.draw_text(
                    dev.display_name(),
                    tx,
                    ry + 10.0 * s,
                    tw,
                    19.0 * s,
                    13.0 * s,
                    TextWeight::SemiBold,
                    TextAlign::Left,
                    palette.text_primary.with_alpha(val_alpha),
                );
                let sub = if let Some(tws) = dev.tws_summary() {
                    if dev.charging {
                        format!("{tws} · 充电中")
                    } else {
                        tws
                    }
                } else if dev.charging {
                    format!("{} · {} · 充电中", dev.kind.label_zh(), dev.transport)
                } else if dev.stale {
                    format!("{} · {} · 上次读数", dev.kind.label_zh(), dev.transport)
                } else if !dev.battery_band.is_empty() && dev.level.is_none() {
                    format!("{} · 系统档位", dev.kind.label_zh())
                } else {
                    format!("{} · {}", dev.kind.label_zh(), dev.transport)
                };
                c.draw_text(
                    &sub,
                    tx,
                    ry + 31.0 * s,
                    tw,
                    16.0 * s,
                    10.5 * s,
                    TextWeight::Normal,
                    TextAlign::Left,
                    palette.text_secondary,
                );

                // 右侧清晰大号百分比（电量直观体现在左侧液位图标中，视觉更干净）
                let pct_color = if is_low {
                    palette.accent_low.with_alpha(val_alpha)
                } else if dev.charging {
                    palette.accent_charging.with_alpha(val_alpha)
                } else {
                    palette.text_primary.with_alpha(val_alpha)
                };
                c.draw_text(
                    &dev.level_text(),
                    pad + rw - 82.0 * s,
                    ry,
                    72.0 * s,
                    rh,
                    19.0 * s,
                    TextWeight::Bold,
                    TextAlign::Right,
                    pct_color,
                );

                hits.push(FlyoutHitZone {
                    x: pad,
                    y: ry,
                    w: rw,
                    h: rh,
                    action: FlyoutAction::DeviceRow(i),
                });
            }
        }

        // ── 外设快捷控制区（DPI 快捷切档 + 纯 Win32 WASAPI 音量/麦静音）──
        let inner_w = wf - pad * 2.0;
        let gap = 5.0 * s;
        let chip_h = 24.0 * s;
        let div_y = hf - 146.0 * s;
        let show_dpi = has_mouse_device(devices);
        let quick_top = div_y - (if show_dpi { 62.0 } else { 32.0 }) * s;

        let mut cur_y = quick_top;
        if show_dpi {
            let lbl_w = 54.0 * s;
            let dpi_lbl = opts
                .current_dpi
                .map(|d| format!("{d}"))
                .unwrap_or_else(|| "DPI".to_string());
            c.draw_text(
                &dpi_lbl,
                pad,
                cur_y,
                lbl_w,
                chip_h,
                10.5 * s,
                TextWeight::SemiBold,
                TextAlign::Left,
                palette.text_secondary,
            );
            let presets = [800u16, 1600, 2400, 3200];
            let bw = (inner_w - lbl_w - gap * 3.0) / 4.0;
            for (i, &val) in presets.iter().enumerate() {
                let bx = pad + lbl_w + i as f32 * (bw + gap);
                let act = FlyoutAction::SetDpi(val);
                let active = opts.current_dpi == Some(val as u32);
                let hov = opts.hovered == Some(act);
                let bg = if active {
                    palette.accent.with_alpha(if palette.is_light { 42 } else { 56 })
                } else if hov {
                    card_hover_bg
                } else {
                    card_bg
                };
                c.fill_round_rect(bx, cur_y, bw, chip_h, 6.5 * s, bg);
                if active {
                    c.stroke_round_rect(bx + 0.5, cur_y + 0.5, bw - 1.0, chip_h - 1.0, 6.5 * s, 1.1 * s, palette.accent);
                }
                c.draw_text(
                    &val.to_string(),
                    bx,
                    cur_y,
                    bw,
                    chip_h,
                    10.2 * s,
                    if active { TextWeight::SemiBold } else { TextWeight::Normal },
                    TextAlign::Center,
                    palette.text_primary,
                );
                hits.push(FlyoutHitZone {
                    x: bx,
                    y: cur_y,
                    w: bw,
                    h: chip_h,
                    action: act,
                });
            }
            cur_y += chip_h + 6.0 * s;
        }

        // 音频与麦克风快捷行：音量 − / 静音(XX%) / +  +  麦克风静音一键切换
        let vol_lbl_w = 54.0 * s;
        let vol_txt = match (opts.audio_volume, opts.audio_muted) {
            (_, true) => "已静音".to_string(),
            (Some(v), false) => format!("音量 {v}%"),
            (None, false) => "音频".to_string(),
        };
        c.draw_text(
            &vol_txt,
            pad,
            cur_y,
            vol_lbl_w,
            chip_h,
            10.2 * s,
            TextWeight::Medium,
            TextAlign::Left,
            if opts.audio_muted {
                palette.accent_low
            } else {
                palette.text_secondary
            },
        );
        let btn_area_x = pad + vol_lbl_w;
        let btn_area_w = inner_w - vol_lbl_w;
        let step_w = 34.0 * s;
        let mute_w = 54.0 * s;
        let mic_w = (btn_area_w - step_w * 2.0 - mute_w - gap * 3.0).max(58.0 * s);
        let audio_btns = [
            (btn_area_x, step_w, "−", FlyoutAction::AudioVolDown, false),
            (
                btn_area_x + step_w + gap,
                mute_w,
                if opts.audio_muted { "取消静音" } else { "静音" },
                FlyoutAction::AudioToggleMute,
                opts.audio_muted,
            ),
            (
                btn_area_x + step_w + mute_w + gap * 2.0,
                step_w,
                "+",
                FlyoutAction::AudioVolUp,
                false,
            ),
            (
                btn_area_x + step_w * 2.0 + mute_w + gap * 3.0,
                mic_w,
                match opts.mic_muted {
                    Some(true) => "麦已静音",
                    Some(false) => "关麦克风",
                    None => "切麦静音",
                },
                FlyoutAction::AudioToggleMicMute,
                opts.mic_muted == Some(true),
            ),
        ];
        for (bx, bw, label, act, active) in audio_btns {
            let hov = opts.hovered == Some(act);
            let bg = if active {
                palette.accent_low.with_alpha(if palette.is_light { 42 } else { 58 })
            } else if hov {
                card_hover_bg
            } else {
                card_bg
            };
            c.fill_round_rect(bx, cur_y, bw, chip_h, 6.5 * s, bg);
            if active {
                c.stroke_round_rect(bx + 0.5, cur_y + 0.5, bw - 1.0, chip_h - 1.0, 6.5 * s, 1.1 * s, palette.accent_low);
            }
            c.draw_text(
                label,
                bx,
                cur_y,
                bw,
                chip_h,
                10.0 * s,
                if active { TextWeight::SemiBold } else { TextWeight::Normal },
                TextAlign::Center,
                if active { palette.accent_low } else { palette.text_primary },
            );
            hits.push(FlyoutHitZone {
                x: bx,
                y: cur_y,
                w: bw,
                h: chip_h,
                action: act,
            });
        }

        // ── 底部快捷控制栏 ──
        c.draw_line(
            pad,
            div_y,
            wf - pad,
            div_y,
            1.0 * s,
            palette.border.with_alpha(140),
        );

        // 第一行：任务栏样式一键切换（现代胶囊 / 环内数字 / 迷你卡片）
        let row1_y = div_y + 8.0 * s;
        let chip_w = (inner_w - gap * 2.0) / 3.0;
        let style_btns = [
            ("现代胶囊", TaskbarStyle::Capsule, FlyoutAction::StyleCapsule),
            ("环内数字", TaskbarStyle::Ring, FlyoutAction::StyleRing),
            ("迷你卡片", TaskbarStyle::Card, FlyoutAction::StyleCard),
        ];
        for (i, (label, st, act)) in style_btns.iter().enumerate() {
            let bx = pad + i as f32 * (chip_w + gap);
            let active = opts.taskbar_style == *st;
            let hov = opts.hovered == Some(*act);
            let bg = if active {
                palette.accent.with_alpha(if palette.is_light { 42 } else { 56 })
            } else if hov {
                card_hover_bg
            } else {
                card_bg
            };
            c.fill_round_rect(bx, row1_y, chip_w, chip_h, 7.0 * s, bg);
            if active {
                c.stroke_round_rect(bx + 0.5, row1_y + 0.5, chip_w - 1.0, chip_h - 1.0, 7.0 * s, 1.2 * s, palette.accent);
            }
            c.draw_text(
                label,
                bx,
                row1_y,
                chip_w,
                chip_h,
                10.8 * s,
                if active { TextWeight::SemiBold } else { TextWeight::Normal },
                TextAlign::Center,
                palette.text_primary,
            );
            hits.push(FlyoutHitZone {
                x: bx,
                y: row1_y,
                w: chip_w,
                h: chip_h,
                action: *act,
            });
        }

        // 第二行：4 大预设停靠位置（最左 / 图标左 / 图标右 / 托盘左，另支持按住胶囊任意拖动）
        let row_pos_y = row1_y + chip_h + 6.0 * s;
        let pos_w = (inner_w - gap * 3.0) / 4.0;
        let pos_btns = [
            ("最左侧", TaskbarAnchor::Left, FlyoutAction::AnchorLeft),
            ("图标左", TaskbarAnchor::IconsLeft, FlyoutAction::AnchorIconsLeft),
            ("图标右", TaskbarAnchor::IconsRight, FlyoutAction::AnchorIconsRight),
            ("托盘左", TaskbarAnchor::Tray, FlyoutAction::AnchorTray),
        ];
        for (i, (label, anc, act)) in pos_btns.iter().enumerate() {
            let bx = pad + i as f32 * (pos_w + gap);
            let active = opts.taskbar_anchor == *anc;
            let hov = opts.hovered == Some(*act);
            let bg = if active {
                palette.accent.with_alpha(if palette.is_light { 42 } else { 56 })
            } else if hov {
                card_hover_bg
            } else {
                card_bg
            };
            c.fill_round_rect(bx, row_pos_y, pos_w, chip_h, 7.0 * s, bg);
            if active {
                c.stroke_round_rect(bx + 0.5, row_pos_y + 0.5, pos_w - 1.0, chip_h - 1.0, 7.0 * s, 1.2 * s, palette.accent);
            }
            c.draw_text(
                label,
                bx,
                row_pos_y,
                pos_w,
                chip_h,
                10.5 * s,
                if active { TextWeight::SemiBold } else { TextWeight::Normal },
                TextAlign::Center,
                palette.text_primary,
            );
            hits.push(FlyoutHitZone {
                x: bx,
                y: row_pos_y,
                w: pos_w,
                h: chip_h,
                action: *act,
            });
        }

        // 第三行：底板透明度 5 档调节（0% / 25% / 50% / 75% / 100%）
        let row_op_y = row_pos_y + chip_h + 6.0 * s;
        let lbl_w = 48.0 * s;
        c.draw_text(
            "底板透",
            pad,
            row_op_y,
            lbl_w,
            chip_h,
            10.5 * s,
            TextWeight::Medium,
            TextAlign::Left,
            palette.text_secondary,
        );
        let op_levels = [0u8, 25, 50, 75, 100];
        let op_w = (inner_w - lbl_w - gap * 4.0) / 5.0;
        for (i, &pct) in op_levels.iter().enumerate() {
            let bx = pad + lbl_w + i as f32 * (op_w + gap);
            let act = FlyoutAction::BgOpacity(pct);
            let active = (opts.taskbar_bg_opacity as i32 - pct as i32).abs() <= 12;
            let hov = opts.hovered == Some(act);
            let bg = if active {
                palette.accent.with_alpha(if palette.is_light { 42 } else { 56 })
            } else if hov {
                card_hover_bg
            } else {
                card_bg
            };
            c.fill_round_rect(bx, row_op_y, op_w, chip_h, 6.5 * s, bg);
            if active {
                c.stroke_round_rect(bx + 0.5, row_op_y + 0.5, op_w - 1.0, chip_h - 1.0, 6.5 * s, 1.1 * s, palette.accent);
            }
            let lbl = if pct == 0 { "无".to_string() } else { format!("{pct}%") };
            c.draw_text(
                &lbl,
                bx,
                row_op_y,
                op_w,
                chip_h,
                10.0 * s,
                if active { TextWeight::SemiBold } else { TextWeight::Normal },
                TextAlign::Center,
                palette.text_primary,
            );
            hits.push(FlyoutHitZone {
                x: bx,
                y: row_op_y,
                w: op_w,
                h: chip_h,
                action: act,
            });
        }

        // 第四行：左侧 4 枚主题色圆点 + 右侧「悬浮卡片」与「退出」快捷按钮
        let row2_y = row_op_y + chip_h + 8.0 * s;
        let theme_dots = [
            (ThemePalette::DUSK, FlyoutAction::ThemeDusk),
            (ThemePalette::MINT, FlyoutAction::ThemeMint),
            (ThemePalette::CLOUD, FlyoutAction::ThemeCloud),
            (ThemePalette::FROST, FlyoutAction::ThemeFrost),
        ];
        for (i, (tp, act)) in theme_dots.iter().enumerate() {
            let cx = pad + 11.0 * s + i as f32 * 26.0 * s;
            let cy = row2_y + 13.0 * s;
            let active = palette.id == tp.id;
            let hov = opts.hovered == Some(*act);
            let r = if hov { 8.5 * s } else { 7.5 * s };
            c.fill_circle(cx, cy, r, tp.accent);
            if active {
                c.stroke_circle(cx, cy, 10.2 * s, 1.6 * s, palette.text_primary);
            } else if hov {
                c.stroke_circle(cx, cy, 10.2 * s, 1.2 * s, palette.border);
            }
            hits.push(FlyoutHitZone {
                x: cx - 11.0 * s,
                y: cy - 11.0 * s,
                w: 22.0 * s,
                h: 22.0 * s,
                action: *act,
            });
        }

        // 右侧两个轻量按钮：「悬浮卡片」与「退出」
        let exit_w = 50.0 * s;
        let dock_w = 68.0 * s;
        let btn_h = 26.0 * s;
        let exit_x = wf - pad - exit_w;
        let dock_x = exit_x - gap - dock_w;

        let dock_hov = opts.hovered == Some(FlyoutAction::SwitchToDock);
        c.fill_round_rect(
            dock_x,
            row2_y,
            dock_w,
            btn_h,
            7.5 * s,
            if dock_hov { card_hover_bg } else { card_bg },
        );
        c.draw_text(
            "悬浮卡片",
            dock_x,
            row2_y,
            dock_w,
            btn_h,
            11.0 * s,
            TextWeight::Normal,
            TextAlign::Center,
            palette.text_primary,
        );
        hits.push(FlyoutHitZone {
            x: dock_x,
            y: row2_y,
            w: dock_w,
            h: btn_h,
            action: FlyoutAction::SwitchToDock,
        });

        let exit_hov = opts.hovered == Some(FlyoutAction::ExitApp);
        c.fill_round_rect(
            exit_x,
            row2_y,
            exit_w,
            btn_h,
            7.5 * s,
            if exit_hov {
                palette.accent_low.with_alpha(52)
            } else {
                card_bg
            },
        );
        c.draw_text(
            "退出",
            exit_x,
            row2_y,
            exit_w,
            btn_h,
            11.0 * s,
            TextWeight::Normal,
            TextAlign::Center,
            if exit_hov {
                palette.accent_low
            } else {
                palette.text_secondary
            },
        );
        hits.push(FlyoutHitZone {
            x: exit_x,
            y: row2_y,
            w: exit_w,
            h: btn_h,
            action: FlyoutAction::ExitApp,
        });

        // ── 顶层矢量悬停中文提示气泡（无额外 Win32 窗口、零内存开销）──
        if let Some(hov_act) = opts.hovered {
            let tip_info: Option<(&str, bool)> = match hov_act {
                FlyoutAction::Refresh => Some((
                    if opts.refreshing { "正在刷新…" } else { "刷新电量" },
                    false,
                )),
                FlyoutAction::OpenSettings => Some(("打开设置", false)),
                FlyoutAction::OpenMoreMenu => Some(("更多选项", false)),
                FlyoutAction::ThemeDusk => Some(("暮色蓝紫", true)),
                FlyoutAction::ThemeMint => Some(("深色薄荷", true)),
                FlyoutAction::ThemeCloud => Some(("云雾浅色", true)),
                FlyoutAction::ThemeFrost => Some(("冰雾磨砂", true)),
                _ => None,
            };
            if let (Some((tip_text, place_above)), Some(zone)) = (
                tip_info,
                hits.iter().find(|z| z.action == hov_act).copied(),
            ) {
                let char_count = tip_text.chars().count() as f32;
                let tip_w = (char_count * 11.0 + 16.0).max(56.0) * s;
                let tip_h = 21.0 * s;
                let anchor_cx = zone.x + zone.w * 0.5;
                let tip_x = (anchor_cx - tip_w * 0.5).clamp(pad, (wf - pad - tip_w).max(pad));
                let tip_y = if place_above {
                    (zone.y - tip_h - 5.0 * s).max(4.0 * s)
                } else {
                    zone.y + zone.h + 4.0 * s
                };

                let (tip_bg, tip_bd, tip_fg) = if palette.is_light {
                    (
                        Color::rgba(24, 28, 38, 240),
                        Color::rgba(255, 255, 255, 36),
                        Color::rgb(248, 250, 252),
                    )
                } else {
                    (
                        Color::rgba(244, 247, 252, 244),
                        Color::rgba(15, 23, 42, 42),
                        Color::rgb(20, 24, 34),
                    )
                };
                c.fill_round_rect(tip_x, tip_y, tip_w, tip_h, 6.5 * s, tip_bg);
                c.stroke_round_rect(
                    tip_x + 0.5,
                    tip_y + 0.5,
                    tip_w - 1.0,
                    tip_h - 1.0,
                    6.5 * s,
                    1.0 * s,
                    tip_bd,
                );
                c.draw_text(
                    tip_text,
                    tip_x,
                    tip_y,
                    tip_w,
                    tip_h,
                    10.2 * s,
                    TextWeight::SemiBold,
                    TextAlign::Center,
                    tip_fg,
                );
            }
        }
    })?;

    Ok((dib, hits))
}
