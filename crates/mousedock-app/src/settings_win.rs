use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use mousedock_core::theme::Color;
use mousedock_core::{AppSettings, DeviceInfo, SurfaceMode, TaskbarAnchor, TaskbarStyle, ThemePalette};
use mousedock_render::d2d::{SoftwareRenderer, TextAlign, TextWeight};
use mousedock_render::disable_ime;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR,
    DWMWA_USE_IMMERSIVE_DARK_MODE,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, EndPaint, GetStockObject, InvalidateRect, DEFAULT_GUI_FONT, PAINTSTRUCT,
    SRCCOPY,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetClientRect, GetMessageW, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW,
    GetWindowTextW, LoadCursorW, LoadIconW, PostMessageW, RegisterClassExW, SendMessageW,
    SetForegroundWindow, SetWindowLongPtrW, ShowWindow, TranslateMessage, CW_USEDEFAULT,
    GWLP_USERDATA, HMENU, ICON_BIG, ICON_SMALL, IDC_ARROW, MSG, SW_SHOW, WM_APP, WM_CLOSE,
    WM_COMMAND, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONUP, WM_PAINT, WM_SETFONT,
    WM_SETICON, WNDCLASSEXW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_APPWINDOW, WS_EX_DLGMODALFRAME,
    WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

pub const WM_SETTINGS_CLOSED: u32 = WM_APP + 10;
pub const WM_SETTINGS_CMD: u32 = WM_APP + 11;

// 命令编码（wparam = action_id, lparam = index）
pub const ACT_MODE_TASKBAR: usize = 1;
pub const ACT_MODE_DOCK: usize = 2;
pub const ACT_MODE_MINI: usize = 3;
pub const ACT_MODE_EDGE: usize = 4;
pub const ACT_MODE_TRAY: usize = 5;

pub const ACT_TB_CAPSULE: usize = 9;
pub const ACT_TB_RING: usize = 10;
pub const ACT_TB_CARD: usize = 11;
pub const ACT_TOGGLE_CONT_RING: usize = 12;
pub const ACT_TB_ANCHOR_LEFT: usize = 13;
pub const ACT_TB_ANCHOR_ICONS_LEFT: usize = 14;
pub const ACT_TB_ANCHOR_ICONS_RIGHT: usize = 15;
pub const ACT_TB_ANCHOR_TRAY: usize = 16;
pub const ACT_TB_BG_OPACITY: usize = 17; // param = 0..=100

pub const ACT_THEME_DUSK: usize = 20;
pub const ACT_THEME_MINT: usize = 21;
pub const ACT_THEME_CLOUD: usize = 22;
pub const ACT_THEME_FROST: usize = 23;

pub const ACT_LOW_0: usize = 30;
pub const ACT_LOW_10: usize = 31;
pub const ACT_LOW_20: usize = 32;
pub const ACT_LOW_30: usize = 33;
pub const ACT_LOW_40: usize = 34;

pub const ACT_TOGGLE_MULTI_TRAY: usize = 40;
pub const ACT_TOGGLE_CHARGE_NOTIFY: usize = 41;
pub const ACT_TOGGLE_TOPMOST: usize = 42;
pub const ACT_TOGGLE_SAFE_MODE: usize = 43;
pub const ACT_TOGGLE_AUTOSTART: usize = 44;

pub const ACT_REFRESH_DEVICES: usize = 50;
pub const ACT_RESET_DEVICE_FILTERS: usize = 51;
pub const ACT_EXPORT_DIAG: usize = 52;
pub const ACT_CHECK_UPDATE: usize = 53;
pub const ACT_DEVICE_TOGGLE_VISIBLE: usize = 60;
pub const ACT_DEVICE_TOGGLE_RECOG: usize = 61;
pub const ACT_DEVICE_RENAME: usize = 62;

const BASE_W: i32 = 540;
const BASE_H: i32 = 694;

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

fn to_colorref(c: Color) -> u32 {
    (c.r as u32) | ((c.g as u32) << 8) | ((c.b as u32) << 16)
}

/// 通过 Win11 DWM 属性同步系统标题栏、文字和边框配色，让顶部标题栏与当前主题融为一体。
fn apply_dwm_theme(hwnd: HWND, palette: &ThemePalette) {
    unsafe {
        let dark = BOOL::from(!palette.is_light);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const BOOL as *const _,
            std::mem::size_of::<BOOL>() as u32,
        );
        let caption = to_colorref(palette.bg_top);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR,
            &caption as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );
        let text = to_colorref(palette.text_primary);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TEXT_COLOR,
            &text as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );
        let border = to_colorref(palette.border);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );
    }
}

#[derive(Clone, Copy)]
struct HitZone {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    action: usize,
    param: isize,
}

pub struct SettingsSnapshot {
    pub settings: AppSettings,
    pub devices: Vec<DeviceInfo>,
    pub save_status: String,
}

struct SettingsWindowState {
    owner: HWND,
    renderer: SoftwareRenderer,
    snap: SettingsSnapshot,
    hits: Vec<HitZone>,
}

/// 按需创建原生纯矢量设置窗口；若已打开则置前并刷新。关闭时自动销毁释放全部资源。
pub fn open_or_focus(
    existing: &mut Option<HWND>,
    owner: HWND,
    snap: SettingsSnapshot,
) -> Option<HWND> {
    if let Some(hwnd) = *existing {
        update_snapshot(hwnd, snap);
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
        }
        return Some(hwnd);
    }

    let renderer = SoftwareRenderer::new().ok()?;
    let cls = wide("MouseDockRustSettingsWnd");
    let title = wide("MouseDock 设置");
    let hinstance = unsafe { GetModuleHandleW(None).ok()? };
    let app_icon = unsafe { LoadIconW(hinstance, PCWSTR(1usize as *const u16)).unwrap_or_default() };
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(settings_wnd_proc),
        hInstance: hinstance.into(),
        hIcon: app_icon,
        hIconSm: app_icon,
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        lpszClassName: PCWSTR(cls.as_ptr()),
        ..Default::default()
    };
    unsafe {
        RegisterClassExW(&wc);
    }

    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
    let ex_style = WS_EX_APPWINDOW;
    let dpi = unsafe { GetDpiForWindow(owner) };
    let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: (BASE_W as f32 * scale).round() as i32,
        bottom: (BASE_H as f32 * scale).round() as i32,
    };
    unsafe {
        let _ = AdjustWindowRectEx(&mut rect, style, false, ex_style);
    }

    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            PCWSTR(cls.as_ptr()),
            PCWSTR(title.as_ptr()),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            rect.right - rect.left,
            rect.bottom - rect.top,
            None,
            None,
            hinstance,
            None,
        )
        .ok()?
    };

    disable_ime(hwnd);

    let initial_palette = ThemePalette::by_id(&snap.settings.theme_id);
    apply_dwm_theme(hwnd, &initial_palette);
    if !app_icon.is_invalid() {
        unsafe {
            let _ = SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_BIG as usize), LPARAM(app_icon.0 as isize));
            let _ = SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_SMALL as usize), LPARAM(app_icon.0 as isize));
        }
    }

    let state = Box::new(SettingsWindowState {
        owner,
        renderer,
        snap,
        hits: Vec::new(),
    });
    let ptr = Box::into_raw(state);
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }
    *existing = Some(hwnd);
    Some(hwnd)
}

pub fn update_snapshot(hwnd: HWND, snap: SettingsSnapshot) {
    unsafe {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsWindowState;
        if let Some(st) = ptr.as_mut() {
            let pal = ThemePalette::by_id(&snap.settings.theme_id);
            apply_dwm_theme(hwnd, &pal);
            st.snap = snap;
            let _ = InvalidateRect(hwnd, None, false);
        }
    }
}

fn draw_chip(
    c: &mousedock_render::d2d::Canvas<'_>,
    hits: &mut Vec<HitZone>,
    palette: &ThemePalette,
    s: f32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
    active: bool,
    action: usize,
    param: isize,
) {
    let bg = if active {
        palette
            .accent
            .with_alpha(if palette.is_light { 46 } else { 52 })
    } else {
        palette.bar_track
    };
    let border = if active { palette.accent } else { palette.border };
    c.fill_round_rect(x, y, w, h, 8.0 * s, bg);
    c.stroke_round_rect(
        x,
        y,
        w,
        h,
        8.0 * s,
        if active { 1.4 * s } else { 1.0 * s },
        border,
    );
    c.draw_text(
        label,
        x + 4.0 * s,
        y,
        w - 8.0 * s,
        h,
        11.5 * s,
        if active {
            TextWeight::SemiBold
        } else {
            TextWeight::Normal
        },
        TextAlign::Center,
        palette.text_primary,
    );
    hits.push(HitZone {
        x,
        y,
        w,
        h,
        action,
        param,
    });
}

fn render_and_build_hits(st: &mut SettingsWindowState, width: i32, height: i32, s: f32) -> windows::core::Result<mousedock_render::d2d::DibSurface> {
    st.hits.clear();
    let palette = ThemePalette::by_id(&st.snap.settings.theme_id);
    let settings = &st.snap.settings;
    let mode = settings.resolved_surface_mode();
    let mut hits = Vec::with_capacity(40);

    let dib = st.renderer.render_to_dib(width, height, |c| {
        let wf = width as f32;
        let hf = height as f32;
        // 原版渐变底色
        c.fill_round_rect_gradient(
            0.0,
            0.0,
            wf,
            hf,
            0.0,
            (0.05, 0.0),
            (0.95, 1.0),
            palette.bg_top,
            palette.bg_bottom,
        );

        let pad = 18.0 * s;
        let inner_w = wf - pad * 2.0;

        // 顶部标题
        c.fill_round_rect_gradient(
            pad,
            16.0 * s,
            16.0 * s,
            16.0 * s,
            5.0 * s,
            (0.0, 0.0),
            (1.0, 1.0),
            palette.accent,
            palette.accent2,
        );
        c.draw_text(
            "MouseDock 设置（Rust 原生轻量版）",
            pad + 24.0 * s,
            12.0 * s,
            inner_w - 24.0 * s,
            24.0 * s,
            14.5 * s,
            TextWeight::SemiBold,
            TextAlign::Left,
            palette.text_primary,
        );

        // ── 区块 1：显示形态与任务栏样式 ──
        let mut y = 48.0 * s;
        c.draw_text("显示形态", pad, y, inner_w, 18.0 * s, 12.0 * s, TextWeight::SemiBold, TextAlign::Left, palette.text_secondary);
        y += 22.0 * s;
        let mode_items = [
            ("任务栏", SurfaceMode::Taskbar, ACT_MODE_TASKBAR),
            ("悬浮卡片", SurfaceMode::Dock, ACT_MODE_DOCK),
            ("迷你卡片", SurfaceMode::Mini, ACT_MODE_MINI),
            ("右侧边缘", SurfaceMode::Edge, ACT_MODE_EDGE),
            ("仅托盘", SurfaceMode::TrayOnly, ACT_MODE_TRAY),
        ];
        let gap = 7.0 * s;
        let mw = (inner_w - gap * 4.0) / 5.0;
        for (i, (lbl, m, act)) in mode_items.iter().enumerate() {
            draw_chip(c, &mut hits, &palette, s, pad + i as f32 * (mw + gap), y, mw, 30.0 * s, lbl, mode == *m, *act, 0);
        }

        y += 38.0 * s;
        let tb_style = settings.resolved_taskbar_style();
        let sw = (inner_w - gap * 3.0) / 4.0;
        draw_chip(c, &mut hits, &palette, s, pad, y, sw, 28.0 * s, "现代胶囊", tb_style == TaskbarStyle::Capsule, ACT_TB_CAPSULE, 0);
        draw_chip(c, &mut hits, &palette, s, pad + sw + gap, y, sw, 28.0 * s, "环内数字", tb_style == TaskbarStyle::Ring, ACT_TB_RING, 0);
        draw_chip(c, &mut hits, &palette, s, pad + (sw + gap) * 2.0, y, sw, 28.0 * s, "迷你卡片", tb_style == TaskbarStyle::Card, ACT_TB_CARD, 0);
        draw_chip(
            c,
            &mut hits,
            &palette,
            s,
            pad + (sw + gap) * 3.0,
            y,
            sw,
            28.0 * s,
            if settings.continuous_battery_ring { "连续整环" } else { "三段刻度" },
            settings.continuous_battery_ring,
            ACT_TOGGLE_CONT_RING,
            0,
        );

        y += 34.0 * s;
        let tb_anchor = settings.resolved_taskbar_anchor();
        let aw = (inner_w - gap * 3.0) / 4.0;
        let anchor_items = [
            ("位置：最左侧", TaskbarAnchor::Left, ACT_TB_ANCHOR_LEFT),
            ("位置：图标左", TaskbarAnchor::IconsLeft, ACT_TB_ANCHOR_ICONS_LEFT),
            ("位置：图标右", TaskbarAnchor::IconsRight, ACT_TB_ANCHOR_ICONS_RIGHT),
            ("位置：托盘左", TaskbarAnchor::Tray, ACT_TB_ANCHOR_TRAY),
        ];
        for (i, (lbl, anc, act)) in anchor_items.iter().enumerate() {
            draw_chip(
                c,
                &mut hits,
                &palette,
                s,
                pad + i as f32 * (aw + gap),
                y,
                aw,
                28.0 * s,
                lbl,
                tb_anchor == *anc,
                *act,
                0,
            );
        }

        y += 34.0 * s;
        let op_lbl_w = 88.0 * s;
        c.draw_text(
            "底板透明度",
            pad,
            y,
            op_lbl_w,
            28.0 * s,
            11.5 * s,
            TextWeight::Medium,
            TextAlign::Left,
            palette.text_secondary,
        );
        let op_vals = [0u8, 25, 50, 75, 100];
        let op_w = (inner_w - op_lbl_w - gap * 4.0) / 5.0;
        for (i, &pct) in op_vals.iter().enumerate() {
            let lbl = if pct == 0 {
                "0% 透明".to_string()
            } else {
                format!("{pct}%")
            };
            draw_chip(
                c,
                &mut hits,
                &palette,
                s,
                pad + op_lbl_w + i as f32 * (op_w + gap),
                y,
                op_w,
                28.0 * s,
                &lbl,
                (settings.taskbar_bg_opacity as i32 - pct as i32).abs() <= 12,
                ACT_TB_BG_OPACITY,
                pct as isize,
            );
        }

        // ── 区块 2：主题配色（4 套原版预设）──
        y += 40.0 * s;
        c.draw_text("外观主题", pad, y, inner_w, 18.0 * s, 12.0 * s, TextWeight::SemiBold, TextAlign::Left, palette.text_secondary);
        y += 22.0 * s;
        let themes = [
            (ThemePalette::DUSK, ACT_THEME_DUSK),
            (ThemePalette::MINT, ACT_THEME_MINT),
            (ThemePalette::CLOUD, ACT_THEME_CLOUD),
            (ThemePalette::FROST, ACT_THEME_FROST),
        ];
        let tw = (inner_w - gap * 3.0) / 4.0;
        for (i, (tp, act)) in themes.iter().enumerate() {
            let tx = pad + i as f32 * (tw + gap);
            let active = palette.id == tp.id;
            c.fill_round_rect_gradient(tx, y, tw, 36.0 * s, 9.0 * s, (0.0, 0.0), (1.0, 1.0), tp.bg_top, tp.bg_bottom);
            c.stroke_round_rect(tx, y, tw, 36.0 * s, 9.0 * s, if active { 2.0 * s } else { 1.0 * s }, if active { tp.accent } else { tp.border });
            c.fill_circle(tx + 14.0 * s, y + 18.0 * s, 5.0 * s, tp.accent);
            c.draw_text(tp.name_zh, tx + 22.0 * s, y, tw - 26.0 * s, 36.0 * s, 11.5 * s, if active { TextWeight::SemiBold } else { TextWeight::Normal }, TextAlign::Left, tp.text_primary);
            hits.push(HitZone { x: tx, y, w: tw, h: 36.0 * s, action: *act, param: 0 });
        }

        // ── 区块 3：提醒与行为 ──
        y += 48.0 * s;
        c.draw_text("低电量提醒阈值", pad, y, inner_w, 18.0 * s, 12.0 * s, TextWeight::SemiBold, TextAlign::Left, palette.text_secondary);
        y += 22.0 * s;
        let lows = [
            ("关闭", 0u8, ACT_LOW_0),
            ("10%", 10, ACT_LOW_10),
            ("20%", 20, ACT_LOW_20),
            ("30%", 30, ACT_LOW_30),
            ("40%", 40, ACT_LOW_40),
        ];
        for (i, (lbl, v, act)) in lows.iter().enumerate() {
            draw_chip(c, &mut hits, &palette, s, pad + i as f32 * (mw + gap), y, mw, 28.0 * s, lbl, settings.low_battery_warn == *v, *act, 0);
        }

        y += 38.0 * s;
        let bw = (inner_w - gap * 2.0) / 3.0;
        draw_chip(c, &mut hits, &palette, s, pad, y, bw, 28.0 * s, if settings.multi_tray { "多托盘图标：开" } else { "多托盘图标：关" }, settings.multi_tray, ACT_TOGGLE_MULTI_TRAY, 0);
        draw_chip(c, &mut hits, &palette, s, pad + bw + gap, y, bw, 28.0 * s, if settings.notify_charge_completed { "充满提醒：开" } else { "充满提醒：关" }, settings.notify_charge_completed, ACT_TOGGLE_CHARGE_NOTIFY, 0);
        draw_chip(c, &mut hits, &palette, s, pad + (bw + gap) * 2.0, y, bw, 28.0 * s, if settings.always_on_top { "始终置顶：开" } else { "始终置顶：关" }, settings.always_on_top, ACT_TOGGLE_TOPMOST, 0);

        y += 34.0 * s;
        let bw2 = (inner_w - gap) / 2.0;
        draw_chip(c, &mut hits, &palette, s, pad, y, bw2, 28.0 * s, if settings.safe_mode { "安全模式（仅只读）：开" } else { "安全模式（仅只读）：关" }, settings.safe_mode, ACT_TOGGLE_SAFE_MODE, 0);
        draw_chip(c, &mut hits, &palette, s, pad + bw2 + gap, y, bw2, 28.0 * s, if settings.auto_start { "开机自启动：开" } else { "开机自启动：关" }, settings.auto_start, ACT_TOGGLE_AUTOSTART, 0);

        // ── 区块 4：设备管理 ──
        y += 42.0 * s;
        c.draw_text("设备管理（点击右侧按钮可隐藏或暂停识别）", pad, y, inner_w - 150.0 * s, 20.0 * s, 12.0 * s, TextWeight::SemiBold, TextAlign::Left, palette.text_secondary);
        draw_chip(c, &mut hits, &palette, s, wf - pad - 146.0 * s, y - 3.0 * s, 68.0 * s, 24.0 * s, "立即刷新", false, ACT_REFRESH_DEVICES, 0);
        draw_chip(c, &mut hits, &palette, s, wf - pad - 72.0 * s, y - 3.0 * s, 72.0 * s, 24.0 * s, "全部恢复", false, ACT_RESET_DEVICE_FILTERS, 0);
        y += 26.0 * s;

        let list_h = (hf - y - 38.0 * s).max(80.0 * s);
        c.fill_round_rect(pad, y, inner_w, list_h, 10.0 * s, palette.surface.with_alpha(180));
        c.stroke_round_rect(pad, y, inner_w, list_h, 10.0 * s, 1.0 * s, palette.border);

        if st.snap.devices.is_empty() {
            c.draw_text(
                "当前未发现无线外设（支持 USB 2.4G / 蓝牙 / Xbox 手柄）",
                pad + 12.0 * s,
                y,
                inner_w - 24.0 * s,
                list_h,
                12.0 * s,
                TextWeight::Normal,
                TextAlign::Center,
                palette.text_secondary,
            );
        } else {
            let max_rows = ((list_h / (42.0 * s)).floor() as usize).clamp(1, 5);
            for (idx, dev) in st.snap.devices.iter().take(max_rows).enumerate() {
                let ry = y + 6.0 * s + idx as f32 * 40.0 * s;
                let rx = pad + 8.0 * s;
                let rw = inner_w - 16.0 * s;
                c.fill_round_rect(rx, ry, rw, 34.0 * s, 7.0 * s, palette.bar_track);

                let label = format!("{} · {} ({})", dev.display_name(), dev.transport, dev.level_text());
                c.draw_text(
                    &label,
                    rx + 10.0 * s,
                    ry,
                    rw - 196.0 * s,
                    34.0 * s,
                    11.5 * s,
                    TextWeight::Medium,
                    TextAlign::Left,
                    if dev.is_display_eligible() { palette.text_primary } else { palette.text_secondary },
                );

                draw_chip(c, &mut hits, &palette, s, rx + rw - 182.0 * s, ry + 4.0 * s, 46.0 * s, 26.0 * s, "改名", !dev.custom_name.is_empty(), ACT_DEVICE_RENAME, idx as isize);

                let vis_lbl = if dev.hidden { "已隐藏" } else { "显示中" };
                draw_chip(c, &mut hits, &palette, s, rx + rw - 130.0 * s, ry + 4.0 * s, 58.0 * s, 26.0 * s, vis_lbl, !dev.hidden, ACT_DEVICE_TOGGLE_VISIBLE, idx as isize);

                let rec_lbl = if dev.recognition_enabled { "识别中" } else { "已暂停" };
                draw_chip(c, &mut hits, &palette, s, rx + rw - 66.0 * s, ry + 4.0 * s, 60.0 * s, 26.0 * s, rec_lbl, dev.recognition_enabled, ACT_DEVICE_TOGGLE_RECOG, idx as isize);
            }
        }

        // 底栏保存状态 + 快捷工具按钮（导出诊断 / 检查更新）
        let footer = if st.snap.save_status.is_empty() {
            "关闭窗口即释放资源 · 任务栏支持滚轮缩放"
        } else {
            st.snap.save_status.as_str()
        };
        c.draw_text(
            footer,
            pad,
            hf - 32.0 * s,
            inner_w - 174.0 * s,
            24.0 * s,
            11.0 * s,
            TextWeight::Normal,
            TextAlign::Left,
            Color::rgba(palette.text_secondary.r, palette.text_secondary.g, palette.text_secondary.b, 220),
        );
        draw_chip(c, &mut hits, &palette, s, wf - pad - 166.0 * s, hf - 33.0 * s, 78.0 * s, 24.0 * s, "导出诊断", false, ACT_EXPORT_DIAG, 0);
        draw_chip(c, &mut hits, &palette, s, wf - pad - 82.0 * s, hf - 33.0 * s, 82.0 * s, 24.0 * s, "检查更新", false, ACT_CHECK_UPDATE, 0);
    })?;

    st.hits = hits;
    Ok(dib)
}

unsafe extern "system" fn settings_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsWindowState;
    if let Some(st) = ptr.as_mut() {
        match msg {
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let w = (rc.right - rc.left).max(1);
                let h = (rc.bottom - rc.top).max(1);
                let dpi = GetDpiForWindow(hwnd);
                let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
                if let Ok(dib) = render_and_build_hits(st, w, h, scale) {
                    let _ = BitBlt(hdc, 0, 0, w, h, dib.hdc, 0, 0, SRCCOPY);
                }
                let _ = EndPaint(hwnd, &ps);
                return LRESULT(0);
            }
            WM_LBUTTONUP => {
                let x = (lparam.0 & 0xFFFF) as i16 as f32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
                for hz in &st.hits {
                    if x >= hz.x && x <= hz.x + hz.w && y >= hz.y && y <= hz.y + hz.h {
                        let _ = PostMessageW(
                            st.owner,
                            WM_SETTINGS_CMD,
                            WPARAM(hz.action),
                            LPARAM(hz.param),
                        );
                        break;
                    }
                }
                return LRESULT(0);
            }
            WM_KEYDOWN => {
                // Esc 快捷关闭设置窗口
                if wparam.0 == 0x1B {
                    let _ = DestroyWindow(hwnd);
                    return LRESULT(0);
                }
            }
            WM_CLOSE => {
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
            WM_DESTROY => {
                let owner = st.owner;
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ptr));
                let _ = PostMessageW(owner, WM_SETTINGS_CLOSED, WPARAM(0), LPARAM(0));
                return LRESULT(0);
            }
            _ => {}
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

// ── 轻量纯 Win32 原生模态设备重命名输入框（关闭即销毁，零常驻内存）────────────

const RENAME_CLASS: &str = "MouseDockRustRenameDlg";
const ID_RENAME_EDIT: usize = 101;
const ID_RENAME_OK: usize = 102;
const ID_RENAME_CANCEL: usize = 103;

struct RenameDlgState {
    edit_hwnd: HWND,
    result: Option<String>,
    done: bool,
}

unsafe extern "system" fn rename_dlg_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut RenameDlgState;
    if let Some(st) = ptr.as_mut() {
        match msg {
            WM_COMMAND => {
                let id = wparam.0 & 0xFFFF;
                if id == ID_RENAME_OK {
                    let len = GetWindowTextLengthW(st.edit_hwnd);
                    let mut buf = vec![0u16; (len.max(0) as usize) + 1];
                    let got = GetWindowTextW(st.edit_hwnd, &mut buf) as usize;
                    let text = String::from_utf16_lossy(&buf[..got]).trim().to_string();
                    st.result = Some(text);
                    st.done = true;
                    let _ = DestroyWindow(hwnd);
                    return LRESULT(0);
                } else if id == ID_RENAME_CANCEL {
                    st.result = None;
                    st.done = true;
                    let _ = DestroyWindow(hwnd);
                    return LRESULT(0);
                }
            }
            WM_CLOSE => {
                st.result = None;
                st.done = true;
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
            _ => {}
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub fn prompt_rename_dialog(owner: HWND, original: &str, current_custom: &str) -> Option<String> {
    unsafe {
        let Ok(hinst) = GetModuleHandleW(None) else {
            return None;
        };
        let cls = wide(RENAME_CLASS);
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(rename_dlg_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);

        let dpi = GetDpiForWindow(owner);
        let s = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
        let w = (360.0 * s).round() as i32;
        let h = (148.0 * s).round() as i32;
        let mut orc = RECT::default();
        let (x, y) = if GetWindowRect(owner, &mut orc).is_ok() {
            (
                orc.left + ((orc.right - orc.left - w) / 2).max(0),
                orc.top + ((orc.bottom - orc.top - h) / 2).max(0),
            )
        } else {
            (CW_USEDEFAULT, CW_USEDEFAULT)
        };

        let title = wide("自定义设备名称（留空恢复默认）");
        let Ok(dlg) = CreateWindowExW(
            WS_EX_DLGMODALFRAME,
            PCWSTR(cls.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
            x,
            y,
            w,
            h,
            owner,
            None,
            hinst,
            None,
        ) else {
            return None;
        };

        let font = GetStockObject(DEFAULT_GUI_FONT);
        let label_cls = wide("STATIC");
        let label_txt = wide(&format!("原名: {original}"));
        if let Ok(lbl) = CreateWindowExW(
            Default::default(),
            PCWSTR(label_cls.as_ptr()),
            PCWSTR(label_txt.as_ptr()),
            WS_CHILD | WS_VISIBLE,
            (16.0 * s) as i32,
            (12.0 * s) as i32,
            (316.0 * s) as i32,
            (20.0 * s) as i32,
            dlg,
            None,
            hinst,
            None,
        ) {
            let _ = SendMessageW(lbl, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
        }

        let edit_cls = wide("EDIT");
        let init_txt = wide(if current_custom.is_empty() {
            original
        } else {
            current_custom
        });
        let Ok(edit_hwnd) = CreateWindowExW(
            Default::default(),
            PCWSTR(edit_cls.as_ptr()),
            PCWSTR(init_txt.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP,
            (16.0 * s) as i32,
            (38.0 * s) as i32,
            (316.0 * s) as i32,
            (26.0 * s) as i32,
            dlg,
            HMENU(ID_RENAME_EDIT as *mut _),
            hinst,
            None,
        ) else {
            let _ = DestroyWindow(dlg);
            return None;
        };
        let _ = SendMessageW(edit_hwnd, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));

        let btn_cls = wide("BUTTON");
        let ok_txt = wide("确定");
        if let Ok(ok_btn) = CreateWindowExW(
            Default::default(),
            PCWSTR(btn_cls.as_ptr()),
            PCWSTR(ok_txt.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
            (166.0 * s) as i32,
            (76.0 * s) as i32,
            (76.0 * s) as i32,
            (28.0 * s) as i32,
            dlg,
            HMENU(ID_RENAME_OK as *mut _),
            hinst,
            None,
        ) {
            let _ = SendMessageW(ok_btn, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
        }
        let cancel_txt = wide("取消");
        if let Ok(cancel_btn) = CreateWindowExW(
            Default::default(),
            PCWSTR(btn_cls.as_ptr()),
            PCWSTR(cancel_txt.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
            (254.0 * s) as i32,
            (76.0 * s) as i32,
            (76.0 * s) as i32,
            (28.0 * s) as i32,
            dlg,
            HMENU(ID_RENAME_CANCEL as *mut _),
            hinst,
            None,
        ) {
            let _ = SendMessageW(cancel_btn, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
        }

        let mut state = RenameDlgState {
            edit_hwnd,
            result: None,
            done: false,
        };
        SetWindowLongPtrW(dlg, GWLP_USERDATA, (&mut state as *mut RenameDlgState) as isize);
        let _ = EnableWindow(owner, false);
        let _ = ShowWindow(dlg, SW_SHOW);
        let _ = SetForegroundWindow(dlg);
        let _ = SetFocus(edit_hwnd);

        let mut msg = MSG::default();
        while !state.done && GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_KEYDOWN {
                if msg.wParam.0 == 0x0D {
                    let _ = SendMessageW(dlg, WM_COMMAND, WPARAM(ID_RENAME_OK), LPARAM(0));
                    continue;
                } else if msg.wParam.0 == 0x1B {
                    let _ = SendMessageW(dlg, WM_COMMAND, WPARAM(ID_RENAME_CANCEL), LPARAM(0));
                    continue;
                }
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = EnableWindow(owner, true);
        let _ = SetForegroundWindow(owner);
        state.result
    }
}
