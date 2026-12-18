use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use mousedock_core::theme::Color;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::{COLORREF, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_GRADIENT_STOP,
    D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Brush, ID2D1DCRenderTarget, ID2D1Factory, ID2D1LinearGradientBrush,
    ID2D1SolidColorBrush, ID2D1StrokeStyle, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ARC_SEGMENT,
    D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_CAP_STYLE_ROUND, D2D1_DRAW_TEXT_OPTIONS_CLIP,
    D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAMMA_2_2,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_LINE_JOIN_ROUND,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
    D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD,
    DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, AC_SRC_ALPHA,
    AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP,
    HDC, HGDIOBJ,
};
use windows::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

pub fn d2d_color(c: Color) -> D2D1_COLOR_F {
    let (r, g, b, a) = c.to_f32_rgba();
    D2D1_COLOR_F { r, g, b, a }
}

/// 纯软件 Direct2D + DirectWrite 上下文（零 GPU 硬件设备加载）。
pub struct SoftwareRenderer {
    d2d_factory: ID2D1Factory,
    dwrite_factory: IDWriteFactory,
    rt: ID2D1DCRenderTarget,
    round_stroke: Option<ID2D1StrokeStyle>,
}

impl SoftwareRenderer {
    pub fn new() -> windows::core::Result<Self> {
        unsafe {
            let d2d_factory: ID2D1Factory =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite_factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;

            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: Default::default(),
            };
            let rt = d2d_factory.CreateDCRenderTarget(&props)?;
            rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);

            let stroke_props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                dashCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 10.0,
                ..Default::default()
            };
            let round_stroke = d2d_factory.CreateStrokeStyle(&stroke_props, None).ok();

            Ok(Self {
                d2d_factory,
                dwrite_factory,
                rt,
                round_stroke,
            })
        }
    }

    pub fn create_text_format(
        &self,
        font_family: &str,
        size: f32,
        weight: TextWeight,
        align: TextAlign,
    ) -> windows::core::Result<IDWriteTextFormat> {
        let family = wide(font_family);
        let locale = wide("zh-CN");
        let dw_weight = match weight {
            TextWeight::Normal => DWRITE_FONT_WEIGHT_NORMAL,
            TextWeight::Medium => DWRITE_FONT_WEIGHT_MEDIUM,
            TextWeight::SemiBold => DWRITE_FONT_WEIGHT_SEMI_BOLD,
            TextWeight::Bold => DWRITE_FONT_WEIGHT_BOLD,
        };
        unsafe {
            let fmt = self.dwrite_factory.CreateTextFormat(
                PCWSTR(family.as_ptr()),
                None,
                dw_weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                PCWSTR(locale.as_ptr()),
            )?;
            let dwrite_align: DWRITE_TEXT_ALIGNMENT = match align {
                TextAlign::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                TextAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                TextAlign::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            };
            fmt.SetTextAlignment(dwrite_align)?;
            fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            Ok(fmt)
        }
    }

    /// 分配一张 32-bit 预乘 Alpha 位图表面，在回调中用软件 Direct2D 绘制，然后返回供提交或转 HICON。
    pub fn render_to_dib<F>(&self, width: i32, height: i32, draw: F) -> windows::core::Result<DibSurface>
    where
        F: FnOnce(&Canvas<'_>),
    {
        let width = width.max(1);
        let height = height.max(1);
        let surface = DibSurface::new(width, height)?;
        let rect = RECT {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        };
        unsafe {
            self.rt.BindDC(surface.hdc, &rect)?;
            self.rt.BeginDraw();
            self.rt.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));
            let canvas = Canvas {
                rt: &self.rt,
                renderer: self,
            };
            draw(&canvas);
            let _ = self.rt.EndDraw(None, None);
        }
        Ok(surface)
    }

    pub fn factory(&self) -> &ID2D1Factory {
        &self.d2d_factory
    }

    pub fn round_stroke(&self) -> Option<&ID2D1StrokeStyle> {
        self.round_stroke.as_ref()
    }
}

#[derive(Debug, Clone, Copy)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy)]
pub enum TextWeight {
    Normal,
    Medium,
    SemiBold,
    Bold,
}

pub struct Canvas<'a> {
    rt: &'a ID2D1DCRenderTarget,
    renderer: &'a SoftwareRenderer,
}

impl<'a> Canvas<'a> {
    pub fn brush(&self, color: Color) -> Option<ID2D1SolidColorBrush> {
        unsafe { self.rt.CreateSolidColorBrush(&d2d_color(color), None).ok() }
    }

    fn linear_gradient_brush(
        &self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        c0: Color,
        c1: Color,
    ) -> Option<ID2D1LinearGradientBrush> {
        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: d2d_color(c0),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: d2d_color(c1),
            },
        ];
        unsafe {
            let collection = self
                .rt
                .CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
                .ok()?;
            let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: D2D_POINT_2F { x: x0, y: y0 },
                endPoint: D2D_POINT_2F { x: x1, y: y1 },
            };
            self.rt
                .CreateLinearGradientBrush(&props, None, &collection)
                .ok()
        }
    }

    pub fn fill_round_rect(&self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color) {
        if let Some(b) = self.brush(color) {
            let rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                },
                radiusX: radius,
                radiusY: radius,
            };
            unsafe {
                self.rt.FillRoundedRectangle(&rr, &b);
            }
        }
    }

    /// 用线性渐变填充圆角矩形（复刻原版 DockWindow/MiniWindow 渐变卡片、Logo 与 MeterBar）。
    pub fn fill_round_rect_gradient(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        start_rel: (f32, f32),
        end_rel: (f32, f32),
        c0: Color,
        c1: Color,
    ) {
        let x0 = x + w * start_rel.0;
        let y0 = y + h * start_rel.1;
        let x1 = x + w * end_rel.0;
        let y1 = y + h * end_rel.1;
        if let Some(b) = self.linear_gradient_brush(x0, y0, x1, y1, c0, c1) {
            let rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                },
                radiusX: radius,
                radiusY: radius,
            };
            unsafe {
                self.rt.FillRoundedRectangle(&rr, &b);
            }
        }
    }

    pub fn stroke_round_rect(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        stroke: f32,
        color: Color,
    ) {
        if let Some(b) = self.brush(color) {
            let rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                },
                radiusX: radius,
                radiusY: radius,
            };
            unsafe {
                self.rt.DrawRoundedRectangle(&rr, &b, stroke, self.renderer.round_stroke());
            }
        }
    }

    pub fn draw_line(&self, x1: f32, y1: f32, x2: f32, y2: f32, stroke: f32, color: Color) {
        if let Some(b) = self.brush(color) {
            unsafe {
                self.rt.DrawLine(
                    D2D_POINT_2F { x: x1, y: y1 },
                    D2D_POINT_2F { x: x2, y: y2 },
                    &b,
                    stroke,
                    self.renderer.round_stroke(),
                );
            }
        }
    }

    pub fn stroke_circle(&self, cx: f32, cy: f32, radius: f32, stroke: f32, color: Color) {
        if radius <= 0.0 {
            return;
        }
        if let Some(b) = self.brush(color) {
            let el = D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy },
                radiusX: radius,
                radiusY: radius,
            };
            unsafe {
                self.rt.DrawEllipse(&el, &b, stroke, self.renderer.round_stroke());
            }
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, radius: f32, color: Color) {
        if radius <= 0.0 {
            return;
        }
        if let Some(b) = self.brush(color) {
            let el = D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy },
                radiusX: radius,
                radiusY: radius,
            };
            unsafe {
                self.rt.FillEllipse(&el, &b);
            }
        }
    }

    /// 按时钟角度绘制顺时针圆弧（0°=12点钟方向），圆头线帽（精确匹配原版 BatteryRingDrawing）。
    pub fn stroke_arc(
        &self,
        cx: f32,
        cy: f32,
        radius: f32,
        start_deg: f32,
        sweep_deg: f32,
        stroke: f32,
        color: Color,
    ) {
        if radius <= 0.0 || sweep_deg <= 0.1 {
            return;
        }
        if sweep_deg >= 359.9 {
            self.stroke_circle(cx, cy, radius, stroke, color);
            return;
        }
        let Some(b) = self.brush(color) else {
            return;
        };
        let point_at = |deg: f32| {
            let rad = deg.to_radians();
            D2D_POINT_2F {
                x: cx + radius * rad.sin(),
                y: cy - radius * rad.cos(),
            }
        };
        let start_pt = point_at(start_deg);
        let end_pt = point_at(start_deg + sweep_deg);
        unsafe {
            let Ok(geo) = self.renderer.factory().CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = geo.Open() else {
                return;
            };
            sink.BeginFigure(start_pt, D2D1_FIGURE_BEGIN_HOLLOW);
            let arc = D2D1_ARC_SEGMENT {
                point: end_pt,
                size: D2D_SIZE_F {
                    width: radius,
                    height: radius,
                },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: if sweep_deg > 180.0 {
                    D2D1_ARC_SIZE_LARGE
                } else {
                    D2D1_ARC_SIZE_SMALL
                },
            };
            sink.AddArc(&arc);
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            let _ = sink.Close();
            self.rt
                .DrawGeometry(&geo, &b, stroke, self.renderer.round_stroke());
        }
    }

    pub fn push_clip_rect(&self, x: f32, y: f32, w: f32, h: f32) {
        let rect = D2D_RECT_F {
            left: x,
            top: y,
            right: x + w.max(0.0),
            bottom: y + h.max(0.0),
        };
        unsafe {
            self.rt
                .PushAxisAlignedClip(&rect, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
    }

    pub fn pop_clip(&self) {
        unsafe {
            self.rt.PopAxisAlignedClip();
        }
    }

    pub fn fill_polyline(&self, points: &[(f32, f32)], color: Color) {
        if points.len() < 3 {
            return;
        }
        let Some(b) = self.brush(color) else {
            return;
        };
        unsafe {
            let Ok(geo) = self.renderer.factory().CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = geo.Open() else {
                return;
            };
            sink.BeginFigure(
                D2D_POINT_2F {
                    x: points[0].0,
                    y: points[0].1,
                },
                D2D1_FIGURE_BEGIN_FILLED,
            );
            for &(x, y) in &points[1..] {
                sink.AddLine(D2D_POINT_2F { x, y });
            }
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            let _ = sink.Close();
            self.rt.FillGeometry(&geo, &b, None);
        }
    }

    pub fn stroke_polyline(&self, points: &[(f32, f32)], closed: bool, stroke: f32, color: Color) {
        if points.len() < 2 {
            return;
        }
        let Some(b) = self.brush(color) else {
            return;
        };
        unsafe {
            let Ok(geo) = self.renderer.factory().CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = geo.Open() else {
                return;
            };
            sink.BeginFigure(
                D2D_POINT_2F {
                    x: points[0].0,
                    y: points[0].1,
                },
                D2D1_FIGURE_BEGIN_HOLLOW,
            );
            for &(x, y) in &points[1..] {
                sink.AddLine(D2D_POINT_2F { x, y });
            }
            sink.EndFigure(if closed {
                D2D1_FIGURE_END_CLOSED
            } else {
                D2D1_FIGURE_END_OPEN
            });
            let _ = sink.Close();
            self.rt
                .DrawGeometry(&geo, &b, stroke, self.renderer.round_stroke());
        }
    }

    pub fn draw_text(
        &self,
        text: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size: f32,
        weight: TextWeight,
        align: TextAlign,
        color: Color,
    ) {
        let Ok(fmt) = self
            .renderer
            .create_text_format("Segoe UI", size, weight, align)
        else {
            return;
        };
        let Some(brush) = self.brush(color) else {
            return;
        };
        let utf16: Vec<u16> = text.encode_utf16().collect();
        let rect = D2D_RECT_F {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        unsafe {
            self.rt.DrawText(
                &utf16,
                &fmt,
                &rect,
                &brush.cast::<ID2D1Brush>().unwrap(),
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                Default::default(),
            );
        }
    }
}

/// 32-bit 预乘 Alpha DIB Section，RAII 释放，杜绝 GDI 句柄泄漏。
pub struct DibSurface {
    pub hdc: HDC,
    pub hbitmap: HBITMAP,
    old_obj: HGDIOBJ,
    pub width: i32,
    pub height: i32,
}

impl DibSurface {
    pub fn new(width: i32, height: i32) -> windows::core::Result<Self> {
        unsafe {
            let hdc = CreateCompatibleDC(HDC::default());
            if hdc.is_invalid() {
                return Err(windows::core::Error::from_win32());
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height, // top-down DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let hbitmap = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)?;
            let old_obj = SelectObject(hdc, hbitmap);
            Ok(Self {
                hdc,
                hbitmap,
                old_obj,
                width,
                height,
            })
        }
    }

    /// 将离屏软件渲染结果提交到 Win32 分层窗口（`WS_EX_LAYERED`）。
    pub fn present_to_layered_window(
        &self,
        hwnd: windows::Win32::Foundation::HWND,
        x: i32,
        y: i32,
        alpha: u8,
    ) -> windows::core::Result<()> {
        let dst = POINT { x, y };
        let size = SIZE {
            cx: self.width,
            cy: self.height,
        };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: alpha,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            UpdateLayeredWindow(
                hwnd,
                HDC::default(),
                Some(&dst),
                Some(&size),
                self.hdc,
                Some(&src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        }
    }
}

impl Drop for DibSurface {
    fn drop(&mut self) {
        unsafe {
            if !self.hdc.is_invalid() {
                let _ = SelectObject(self.hdc, self.old_obj);
                if !self.hbitmap.is_invalid() {
                    let _ = DeleteObject(self.hbitmap);
                }
                let _ = DeleteDC(self.hdc);
            }
        }
    }
}
