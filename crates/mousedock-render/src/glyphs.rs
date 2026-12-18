use mousedock_core::theme::Color;
use mousedock_core::DeviceKind;

use crate::d2d::Canvas;

/// 1:1 复刻原版 BatteryRingDrawing.cs：
/// 三段圆弧刻度（28°/+92°、150°/+60°、240°/+92°，共 244°）与连续整环模式。
pub fn draw_battery_ring(
    c: &Canvas<'_>,
    cx: f32,
    cy: f32,
    radius: f32,
    level: Option<u8>,
    track_base: Color,
    fill: Color,
    continuous: bool,
) {
    if radius <= 1.0 {
        return;
    }
    let track_alpha = if level.is_none() {
        (track_base.a as f32 * 0.28 * 0.45).round() as u8
    } else {
        (track_base.a as f32 * 0.28).round() as u8
    };
    let track = track_base.with_alpha(track_alpha.max(20));
    let stroke = (radius * 0.18).max(1.6);

    if continuous {
        c.stroke_circle(cx, cy, radius, stroke, track);
        if let Some(pct) = level {
            if pct >= 100 {
                c.stroke_circle(cx, cy, radius, stroke, fill);
            } else if pct > 0 {
                c.stroke_arc(cx, cy, radius, 0.0, pct as f32 * 3.6, stroke, fill);
            }
        }
        return;
    }

    let mut progress = level.map(|v| (v.min(100) as f32) * 2.44).unwrap_or(0.0);
    for &(start, sweep) in &[(28.0f32, 92.0f32), (150.0, 60.0), (240.0, 92.0)] {
        c.stroke_arc(cx, cy, radius, start, sweep, stroke, track);
        let covered = progress.min(sweep);
        if covered > 0.1 {
            c.stroke_arc(cx, cy, radius, start, covered, stroke, fill);
        }
        progress -= covered;
    }
}

/// 1:1 复刻原版 Controls.cs `DeviceGlyph` 24×24 坐标系的 5 种线性矢量外设图标。
pub fn draw_device_glyph(
    c: &Canvas<'_>,
    kind: DeviceKind,
    x: f32,
    y: f32,
    size: f32,
    thickness: f32,
    color: Color,
) {
    if size <= 2.0 {
        return;
    }
    let s = size / 24.0;
    let stroke = (thickness * s).max(1.1);
    let px = |gx: f32| x + gx * s;
    let py = |gy: f32| y + gy * s;

    match kind {
        DeviceKind::Mouse => {
            // M12,2.5 A6.5,6.5 ... V15 ... Z + M12,6 V10 (圆角鼠标轮廓 + 滚轮竖线)
            c.stroke_round_rect(px(5.5), py(2.5), 13.0 * s, 19.0 * s, 6.5 * s, stroke, color);
            c.draw_line(px(12.0), py(6.0), px(12.0), py(10.0), stroke, color);
        }
        DeviceKind::Headset => {
            // 头梁半圆弧 + 左右耳罩矩形
            c.stroke_arc(px(12.0), py(11.5), 8.5 * s, 270.0, 180.0, stroke, color);
            c.draw_line(px(3.5), py(11.5), px(3.5), py(14.5), stroke, color);
            c.draw_line(px(20.5), py(11.5), px(20.5), py(14.5), stroke, color);
            c.stroke_round_rect(px(2.5), py(14.5), 4.0 * s, 6.0 * s, 1.2 * s, stroke, color);
            c.stroke_round_rect(px(17.5), py(14.5), 4.0 * s, 6.0 * s, 1.2 * s, stroke, color);
        }
        DeviceKind::Keyboard => {
            // 键盘外框 + 4 颗键帽点 + 空格线
            c.stroke_round_rect(px(2.5), py(8.5), 19.0 * s, 9.0 * s, 1.8 * s, stroke, color);
            for &kx in &[6.0f32, 9.5, 13.0, 16.5] {
                c.fill_circle(px(kx), py(12.0), (stroke * 0.65).max(0.8), color);
            }
            c.draw_line(px(4.5), py(15.2), px(19.5), py(15.2), stroke, color);
        }
        DeviceKind::Controller => {
            // 手柄主体轮廓 + 十字键 + 右侧按键点
            c.stroke_polyline(
                &[
                    (px(7.0), py(9.0)),
                    (px(17.0), py(9.0)),
                    (px(21.0), py(13.0)),
                    (px(20.5), py(16.0)),
                    (px(15.5), py(16.4)),
                    (px(14.6), py(15.0)),
                    (px(9.4), py(15.0)),
                    (px(8.5), py(16.4)),
                    (px(3.5), py(16.0)),
                    (px(3.0), py(13.0)),
                ],
                true,
                stroke,
                color,
            );
            c.draw_line(px(7.5), py(11.5), px(7.5), py(13.5), stroke, color);
            c.draw_line(px(6.5), py(12.5), px(8.5), py(12.5), stroke, color);
            c.fill_circle(px(16.5), py(12.2), (stroke * 0.7).max(0.9), color);
        }
        DeviceKind::Other => {
            c.stroke_circle(px(12.0), py(12.0), 8.5 * s, stroke, color);
            c.fill_circle(px(12.0), py(12.0), (stroke * 0.8).max(1.0), color);
        }
    }
}

/// 图标内自底向上液位电量填充矢量图标（鼠标 / 键盘 / 耳机 / 手柄 / 通用）：
/// 柔和灰底剪影 + 按电量比例从底部灌入渐变液位 + 清晰的滚轮/键帽内部细节与细腻外描边。
#[allow(clippy::too_many_arguments)]
pub fn draw_filled_battery_glyph(
    c: &Canvas<'_>,
    kind: DeviceKind,
    x: f32,
    y: f32,
    size: f32,
    level: Option<u8>,
    charging: bool,
    low_battery: bool,
    light_surface: bool,
    opacity: u8,
    charge_phase: f32,
) {
    if size <= 2.0 {
        return;
    }
    let s = size / 24.0;
    let px = |gx: f32| x + gx * s;
    let py = |gy: f32| y + gy * s;
    let scale_alpha = |a: u8| -> u8 { ((a as u16 * opacity as u16) / 255) as u8 };

    // 灰底剪影配色（自适应浅色/深色表面）
    let base_fill = if light_surface {
        Color::rgba(130, 138, 152, scale_alpha(175))
    } else {
        Color::rgba(165, 174, 190, scale_alpha(120))
    };
    let outline = if light_surface {
        Color::rgba(35, 45, 62, scale_alpha(115))
    } else {
        Color::rgba(255, 255, 255, scale_alpha(125))
    };
    let detail_fill = if light_surface {
        Color::rgba(255, 255, 255, scale_alpha(235))
    } else {
        Color::rgba(245, 248, 255, scale_alpha(235))
    };
    let detail_stroke = if light_surface {
        Color::rgba(70, 80, 96, scale_alpha(130))
    } else {
        Color::rgba(18, 24, 34, scale_alpha(150))
    };

    // 液位渐变色：饱满通透翡翠绿 / 充电青蓝 / 低电珊瑚红
    let (liq_top, liq_bot) = if low_battery {
        (
            Color::rgba(0xFF, 0x76, 0x86, opacity),
            Color::rgba(0xE0, 0x32, 0x48, opacity),
        )
    } else if charging {
        (
            Color::rgba(0x52, 0xE5, 0xFF, opacity),
            Color::rgba(0x1E, 0xA8, 0xF5, opacity),
        )
    } else {
        (
            Color::rgba(0x56, 0xF2, 0xB2, opacity),
            Color::rgba(0x1E, 0xC9, 0x82, opacity),
        )
    };
    let liq_solid = Color::rgba(
        ((liq_top.r as u16 + liq_bot.r as u16) / 2) as u8,
        ((liq_top.g as u16 + liq_bot.g as u16) / 2) as u8,
        ((liq_top.b as u16 + liq_bot.b as u16) / 2) as u8,
        opacity,
    );

    let frac = level.map(|v| (v.min(100) as f32) / 100.0).unwrap_or(0.0);
    let stroke = (1.0 * s).max(0.85);

    match kind {
        DeviceKind::Mouse => {
            let bx = px(5.2);
            let by = py(2.0);
            let bw = 13.6 * s;
            let bh = 20.0 * s;
            let br = 6.8 * s;

            // 1) 灰底鼠标剪影
            c.fill_round_rect(bx, by, bw, bh, br, base_fill);

            // 2) 自底向上液位填充（精准剪裁贴合圆角身体）
            if frac > 0.005 {
                let fill_h = bh * frac;
                let fill_y = by + bh - fill_h;
                c.push_clip_rect(bx - 1.0, fill_y, bw + 2.0, fill_h + 1.0);
                c.fill_round_rect_gradient(
                    bx,
                    by,
                    bw,
                    bh,
                    br,
                    (0.5, 0.0),
                    (0.5, 1.0),
                    liq_top,
                    liq_bot,
                );
                if charging && fill_h > 4.0 * s {
                    let wave_h = (fill_h * 0.35).clamp(2.5 * s, 5.5 * s);
                    let wy = by + bh - wave_h - (fill_h - wave_h).max(0.0) * charge_phase;
                    c.fill_round_rect(
                        bx,
                        wy,
                        bw,
                        wave_h,
                        wave_h * 0.5,
                        Color::rgba(255, 255, 255, scale_alpha(115)),
                    );
                }
                c.pop_clip();

                // 液面分界微线（0% < pct < 100%）
                if frac < 0.995 {
                    c.draw_line(
                        bx + 0.6 * s,
                        fill_y,
                        bx + bw - 0.6 * s,
                        fill_y,
                        (0.85 * s).max(0.75),
                        Color::rgba(20, 40, 35, scale_alpha(95)),
                    );
                }
            }

            // 3) 细腻外轮廓 + 中央滚轮小胶囊
            c.stroke_round_rect(bx, by, bw, bh, br, stroke, outline);
            let wx = px(10.7);
            let wy = py(5.3);
            let ww = 2.6 * s;
            let wh = 5.4 * s;
            c.fill_round_rect(wx, wy, ww, wh, ww * 0.5, detail_fill);
            c.stroke_round_rect(wx, wy, ww, wh, ww * 0.5, (0.75 * s).max(0.65), detail_stroke);
        }
        DeviceKind::Keyboard => {
            let bx = px(1.8);
            let by = py(6.2);
            let bw = 20.4 * s;
            let bh = 11.6 * s;
            let br = 2.8 * s;

            c.fill_round_rect(bx, by, bw, bh, br, base_fill);
            if frac > 0.005 {
                let fill_h = bh * frac;
                let fill_y = by + bh - fill_h;
                c.push_clip_rect(bx - 1.0, fill_y, bw + 2.0, fill_h + 1.0);
                c.fill_round_rect_gradient(
                    bx,
                    by,
                    bw,
                    bh,
                    br,
                    (0.5, 0.0),
                    (0.5, 1.0),
                    liq_top,
                    liq_bot,
                );
                c.pop_clip();
                if frac < 0.995 {
                    c.draw_line(
                        bx + 0.6 * s,
                        fill_y,
                        bx + bw - 0.6 * s,
                        fill_y,
                        (0.8 * s).max(0.7),
                        Color::rgba(20, 40, 35, scale_alpha(90)),
                    );
                }
            }
            c.stroke_round_rect(bx, by, bw, bh, br, stroke, outline);
            for &kx in &[5.5f32, 9.8, 14.1, 18.4] {
                c.fill_round_rect(
                    px(kx - 1.1),
                    py(9.0),
                    2.2 * s,
                    2.2 * s,
                    0.6 * s,
                    detail_fill,
                );
            }
            c.fill_round_rect(px(5.8), py(13.6), 12.4 * s, 2.0 * s, 1.0 * s, detail_fill);
        }
        DeviceKind::Headset => {
            let top_y = py(3.0);
            let bot_y = py(21.0);
            let bh = bot_y - top_y;
            let draw_headset_shape = |col: Color| {
                c.stroke_arc(px(12.0), py(11.8), 8.2 * s, 270.0, 180.0, (2.3 * s).max(1.5), col);
                c.fill_round_rect(px(2.4), py(12.5), 4.6 * s, 8.2 * s, 2.0 * s, col);
                c.fill_round_rect(px(17.0), py(12.5), 4.6 * s, 8.2 * s, 2.0 * s, col);
            };
            draw_headset_shape(base_fill);
            if frac > 0.005 {
                let fill_h = bh * frac;
                let fill_y = bot_y - fill_h;
                c.push_clip_rect(px(0.0), fill_y, size, fill_h + 1.0);
                draw_headset_shape(liq_solid);
                c.pop_clip();
            }
            c.stroke_round_rect(px(2.4), py(12.5), 4.6 * s, 8.2 * s, 2.0 * s, stroke, outline);
            c.stroke_round_rect(px(17.0), py(12.5), 4.6 * s, 8.2 * s, 2.0 * s, stroke, outline);
        }
        DeviceKind::Controller => {
            let pts = [
                (px(6.8), py(7.2)),
                (px(17.2), py(7.2)),
                (px(21.4), py(12.2)),
                (px(20.6), py(17.4)),
                (px(15.6), py(17.8)),
                (px(14.4), py(15.4)),
                (px(9.6), py(15.4)),
                (px(8.4), py(17.8)),
                (px(3.4), py(17.4)),
                (px(2.6), py(12.2)),
            ];
            let top_y = py(7.2);
            let bot_y = py(17.8);
            let bh = bot_y - top_y;
            c.fill_polyline(&pts, base_fill);
            if frac > 0.005 {
                let fill_h = bh * frac;
                let fill_y = bot_y - fill_h;
                c.push_clip_rect(px(0.0), fill_y, size, fill_h + 1.0);
                c.fill_polyline(&pts, liq_solid);
                c.pop_clip();
            }
            c.stroke_polyline(&pts, true, stroke, outline);
            c.draw_line(px(7.4), py(10.5), px(7.4), py(13.5), (1.4 * s).max(1.0), detail_fill);
            c.draw_line(px(5.9), py(12.0), px(8.9), py(12.0), (1.4 * s).max(1.0), detail_fill);
            c.fill_circle(px(16.6), py(11.6), (1.3 * s).max(1.0), detail_fill);
        }
        DeviceKind::Other => {
            let bx = px(4.0);
            let by = py(4.0);
            let bw = 16.0 * s;
            let bh = 16.0 * s;
            let br = 8.0 * s;
            c.fill_round_rect(bx, by, bw, bh, br, base_fill);
            if frac > 0.005 {
                let fill_h = bh * frac;
                let fill_y = by + bh - fill_h;
                c.push_clip_rect(bx - 1.0, fill_y, bw + 2.0, fill_h + 1.0);
                c.fill_round_rect_gradient(
                    bx,
                    by,
                    bw,
                    bh,
                    br,
                    (0.5, 0.0),
                    (0.5, 1.0),
                    liq_top,
                    liq_bot,
                );
                c.pop_clip();
            }
            c.stroke_round_rect(bx, by, bw, bh, br, stroke, outline);
            c.fill_circle(px(12.0), py(12.0), (1.8 * s).max(1.2), detail_fill);
        }
    }
}
