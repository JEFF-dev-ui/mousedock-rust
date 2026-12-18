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
