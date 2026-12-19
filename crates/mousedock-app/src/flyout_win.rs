use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::time::Instant;

use mousedock_core::{AppSettings, DeviceInfo, ThemePalette};
use mousedock_render::d2d::{DibSurface, SoftwareRenderer};
use mousedock_render::disable_ime;
use mousedock_render::flyout::{
    render_flyout, FlyoutAction, FlyoutHitZone, FlyoutRenderOptions,
};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW, IsWindow, KillTimer,
    LoadCursorW, PostMessageW, RegisterClassExW, SetCursor, SetForegroundWindow, SetTimer,
    SetWindowLongPtrW, ShowWindow, GWLP_USERDATA, HTCLIENT, IDC_ARROW, IDC_HAND, SW_SHOW,
    WA_INACTIVE, WM_ACTIVATE, WM_APP, WM_DESTROY, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_SETCURSOR, WM_TIMER, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

pub const WM_FLYOUT_CLOSED: u32 = WM_APP + 20;
pub const WM_FLYOUT_ACTION: u32 = WM_APP + 21;
const WM_MOUSELEAVE: u32 = 0x02A3;
const TIMER_FLYOUT_ANIM: usize = 3001;

const OPEN_DURATION_SECS: f32 = 0.21;
const CLOSE_DURATION_SECS: f32 = 0.14;
const REFRESH_SPIN_SECS: f32 = 0.62;

pub const FLY_ACT_REFRESH: usize = 1;
pub const FLY_ACT_SETTINGS: usize = 2;
pub const FLY_ACT_MORE_MENU: usize = 3;
pub const FLY_ACT_STYLE_CAPSULE: usize = 4;
pub const FLY_ACT_STYLE_RING: usize = 5;
pub const FLY_ACT_STYLE_CARD: usize = 6;
pub const FLY_ACT_ANCHOR_LEFT: usize = 13;
pub const FLY_ACT_ANCHOR_ICONS_LEFT: usize = 14;
pub const FLY_ACT_ANCHOR_ICONS_RIGHT: usize = 15;
pub const FLY_ACT_ANCHOR_TRAY: usize = 16;
pub const FLY_ACT_BG_OPACITY_BASE: usize = 100; // + 0..=100
pub const FLY_ACT_THEME_DUSK: usize = 7;
pub const FLY_ACT_THEME_MINT: usize = 8;
pub const FLY_ACT_THEME_CLOUD: usize = 9;
pub const FLY_ACT_THEME_FROST: usize = 10;
pub const FLY_ACT_SWITCH_DOCK: usize = 11;
pub const FLY_ACT_EXIT: usize = 12;
pub const FLY_ACT_DPI_800: usize = 201;
pub const FLY_ACT_DPI_1600: usize = 202;
pub const FLY_ACT_DPI_2400: usize = 203;
pub const FLY_ACT_DPI_3200: usize = 204;
pub const FLY_ACT_AUDIO_VOL_DOWN: usize = 210;
pub const FLY_ACT_AUDIO_VOL_UP: usize = 211;
pub const FLY_ACT_AUDIO_MUTE: usize = 212;
pub const FLY_ACT_AUDIO_MIC_MUTE: usize = 213;

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

fn encode_action(act: FlyoutAction) -> Option<usize> {
    match act {
        FlyoutAction::Refresh => Some(FLY_ACT_REFRESH),
        FlyoutAction::OpenSettings | FlyoutAction::DeviceRow(_) => Some(FLY_ACT_SETTINGS),
        FlyoutAction::OpenMoreMenu => Some(FLY_ACT_MORE_MENU),
        FlyoutAction::SetDpi(800) => Some(FLY_ACT_DPI_800),
        FlyoutAction::SetDpi(1600) => Some(FLY_ACT_DPI_1600),
        FlyoutAction::SetDpi(2400) => Some(FLY_ACT_DPI_2400),
        FlyoutAction::SetDpi(_) => Some(FLY_ACT_DPI_3200),
        FlyoutAction::AudioVolDown => Some(FLY_ACT_AUDIO_VOL_DOWN),
        FlyoutAction::AudioVolUp => Some(FLY_ACT_AUDIO_VOL_UP),
        FlyoutAction::AudioToggleMute => Some(FLY_ACT_AUDIO_MUTE),
        FlyoutAction::AudioToggleMicMute => Some(FLY_ACT_AUDIO_MIC_MUTE),
        FlyoutAction::StyleCapsule => Some(FLY_ACT_STYLE_CAPSULE),
        FlyoutAction::StyleRing => Some(FLY_ACT_STYLE_RING),
        FlyoutAction::StyleCard => Some(FLY_ACT_STYLE_CARD),
        FlyoutAction::AnchorLeft => Some(FLY_ACT_ANCHOR_LEFT),
        FlyoutAction::AnchorIconsLeft => Some(FLY_ACT_ANCHOR_ICONS_LEFT),
        FlyoutAction::AnchorIconsRight => Some(FLY_ACT_ANCHOR_ICONS_RIGHT),
        FlyoutAction::AnchorTray => Some(FLY_ACT_ANCHOR_TRAY),
        FlyoutAction::BgOpacity(pct) => Some(FLY_ACT_BG_OPACITY_BASE + (pct.min(100) as usize)),
        FlyoutAction::ThemeDusk => Some(FLY_ACT_THEME_DUSK),
        FlyoutAction::ThemeMint => Some(FLY_ACT_THEME_MINT),
        FlyoutAction::ThemeCloud => Some(FLY_ACT_THEME_CLOUD),
        FlyoutAction::ThemeFrost => Some(FLY_ACT_THEME_FROST),
        FlyoutAction::SwitchToDock => Some(FLY_ACT_SWITCH_DOCK),
        FlyoutAction::ExitApp => Some(FLY_ACT_EXIT),
    }
}

fn should_close_after(act: FlyoutAction) -> bool {
    matches!(
        act,
        FlyoutAction::OpenSettings
            | FlyoutAction::OpenMoreMenu
            | FlyoutAction::AnchorLeft
            | FlyoutAction::AnchorIconsLeft
            | FlyoutAction::AnchorIconsRight
            | FlyoutAction::AnchorTray
            | FlyoutAction::SwitchToDock
            | FlyoutAction::ExitApp
            | FlyoutAction::DeviceRow(_)
    )
}

pub struct FlyoutSnapshot {
    pub settings: AppSettings,
    pub devices: Vec<DeviceInfo>,
    pub current_dpi: Option<u32>,
    pub audio_volume: Option<u8>,
    pub audio_muted: bool,
    pub mic_muted: Option<bool>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AnimPhase {
    Opening,
    Idle,
    Closing,
}

struct FlyoutState {
    owner: HWND,
    renderer: SoftwareRenderer,
    snap: FlyoutSnapshot,
    anchor_rect: RECT,
    work_rect: RECT,
    scale: f32,
    target_x: i32,
    target_y: i32,
    dib: Option<DibSurface>,
    hits: Vec<FlyoutHitZone>,
    hovered: Option<FlyoutAction>,
    tracking_leave: bool,
    phase: AnimPhase,
    phase_start: Instant,
    charge_phase: f32,
    refresh_spin_start: Option<Instant>,
    last_tick: Instant,
    timer_active: bool,
}

impl FlyoutState {
    fn has_charging(&self) -> bool {
        self.snap
            .devices
            .iter()
            .any(|d| d.is_display_eligible() && d.charging)
    }

    fn refresh_spin_deg(&self) -> f32 {
        let Some(start) = self.refresh_spin_start else {
            return 0.0;
        };
        let t = (start.elapsed().as_secs_f32() / REFRESH_SPIN_SECS).clamp(0.0, 1.0);
        // Cubic Ease-Out 平滑顺时针转满 360°
        let eased = 1.0 - (1.0 - t).powi(3);
        eased * 360.0
    }

    fn rebuild_dib(&mut self) {
        let palette = ThemePalette::by_id(&self.snap.settings.theme_id).with_custom_colors(
            &self.snap.settings.low_battery_color,
            &self.snap.settings.charging_color,
        );
        let visible: Vec<&DeviceInfo> = self
            .snap
            .devices
            .iter()
            .filter(|d| d.is_display_eligible())
            .collect();
        let opts = FlyoutRenderOptions {
            scale: self.scale,
            low_threshold: self.snap.settings.low_battery_warn,
            taskbar_style: self.snap.settings.resolved_taskbar_style(),
            taskbar_anchor: self.snap.settings.resolved_taskbar_anchor(),
            taskbar_bg_opacity: self.snap.settings.taskbar_bg_opacity,
            hovered: self.hovered,
            charge_phase: self.charge_phase,
            refresh_spin_deg: self.refresh_spin_deg(),
            refreshing: self.refresh_spin_start.is_some(),
            current_dpi: self.snap.current_dpi,
            audio_volume: self.snap.audio_volume,
            audio_muted: self.snap.audio_muted,
            mic_muted: self.snap.mic_muted,
        };
        if let Ok((dib, hits)) = render_flyout(&self.renderer, &visible, &palette, opts) {
            let aw = self.anchor_rect.right - self.anchor_rect.left;
            let gap = (8.0 * self.scale).round() as i32;
            let raw_x = self.anchor_rect.left + (aw - dib.width) / 2;
            let min_x = self.work_rect.left + gap;
            let max_x = (self.work_rect.right - dib.width - gap).max(min_x);
            self.target_x = raw_x.clamp(min_x, max_x);

            let above_y = self.anchor_rect.top - dib.height - gap;
            if above_y >= self.work_rect.top + 4 {
                self.target_y = above_y;
            } else {
                self.target_y = (self.anchor_rect.bottom + gap)
                    .min((self.work_rect.bottom - dib.height - 4).max(self.work_rect.top + 4));
            }
            self.dib = Some(dib);
            self.hits = hits;
        }
    }

    fn present_frame(&self, hwnd: HWND, y_offset: i32, alpha: u8) {
        if let Some(ref dib) = self.dib {
            let _ = dib.present_to_layered_window(hwnd, self.target_x, self.target_y + y_offset, alpha);
        }
    }

    fn sync_timer(&mut self, hwnd: HWND) {
        let need_timer =
            self.phase != AnimPhase::Idle || self.has_charging() || self.refresh_spin_start.is_some();
        unsafe {
            if need_timer && !self.timer_active {
                SetTimer(hwnd, TIMER_FLYOUT_ANIM, 16, None);
                self.timer_active = true;
            } else if !need_timer && self.timer_active {
                let _ = KillTimer(hwnd, TIMER_FLYOUT_ANIM);
                self.timer_active = false;
            }
        }
    }

    fn begin_close(&mut self, hwnd: HWND) {
        if self.phase == AnimPhase::Closing {
            return;
        }
        self.phase = AnimPhase::Closing;
        self.phase_start = Instant::now();
        self.sync_timer(hwnd);
    }

    fn tick(&mut self, hwnd: HWND) {
        let now = Instant::now();
        let dt = (now - self.last_tick).as_secs_f32().clamp(0.0, 0.05);
        self.last_tick = now;

        let mut need_redraw = false;
        if self.has_charging() {
            self.charge_phase = (self.charge_phase + dt * 0.65).fract();
            need_redraw = true;
        }
        if let Some(start) = self.refresh_spin_start {
            need_redraw = true;
            if start.elapsed().as_secs_f32() >= REFRESH_SPIN_SECS {
                self.refresh_spin_start = None;
            }
        }
        if need_redraw && self.phase == AnimPhase::Idle {
            self.rebuild_dib();
            self.present_frame(hwnd, 0, 255);
        }

        match self.phase {
            AnimPhase::Opening => {
                let raw = (self.phase_start.elapsed().as_secs_f32() / OPEN_DURATION_SECS).clamp(0.0, 1.0);
                // Cubic Ease-Out: 轻快起手、丝滑落位
                let eased = 1.0 - (1.0 - raw).powi(3);
                let y_off = ((1.0 - eased) * 14.0 * self.scale).round() as i32;
                let alpha = (eased * 255.0).round().clamp(1.0, 255.0) as u8;
                self.present_frame(hwnd, y_off, alpha);
                if raw >= 1.0 {
                    self.phase = AnimPhase::Idle;
                    self.sync_timer(hwnd);
                }
            }
            AnimPhase::Closing => {
                let raw = (self.phase_start.elapsed().as_secs_f32() / CLOSE_DURATION_SECS).clamp(0.0, 1.0);
                // Quadratic Ease-In: 干脆顺滑下沉淡出
                let eased = raw * raw;
                let y_off = (eased * 10.0 * self.scale).round() as i32;
                let alpha = ((1.0 - eased) * 255.0).round().clamp(0.0, 255.0) as u8;
                self.present_frame(hwnd, y_off, alpha);
                if raw >= 1.0 {
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                    }
                }
            }
            AnimPhase::Idle => {
                self.sync_timer(hwnd);
            }
        }
    }
}

/// 打开任务栏胶囊上方的现代纯矢量平滑上浮面板；若已打开则平滑关闭。
pub fn open_flyout(
    owner: HWND,
    anchor_rect: RECT,
    work_rect: RECT,
    snap: FlyoutSnapshot,
) -> Option<HWND> {
    let renderer = SoftwareRenderer::new().ok()?;
    let cls = wide("MouseDockRustFlyoutWnd");
    let title = wide("MouseDock");
    let hinstance = unsafe { GetModuleHandleW(None).ok()? };
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(flyout_wnd_proc),
        hInstance: hinstance.into(),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        lpszClassName: PCWSTR(cls.as_ptr()),
        ..Default::default()
    };
    unsafe {
        RegisterClassExW(&wc);
    }

    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            PCWSTR(cls.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            hinstance,
            None,
        )
        .ok()?
    };

    disable_ime(hwnd);

    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
    let now = Instant::now();
    let mut state = Box::new(FlyoutState {
        owner,
        renderer,
        snap,
        anchor_rect,
        work_rect,
        scale,
        target_x: 0,
        target_y: 0,
        dib: None,
        hits: Vec::new(),
        hovered: None,
        tracking_leave: false,
        phase: AnimPhase::Opening,
        phase_start: now,
        charge_phase: 0.0,
        refresh_spin_start: None,
        last_tick: now,
        timer_active: false,
    });
    state.rebuild_dib();
    let initial_off = (14.0 * scale).round() as i32;
    state.present_frame(hwnd, initial_off, 1);

    let ptr = Box::into_raw(state);
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        (*ptr).sync_timer(hwnd);
    }
    Some(hwnd)
}

pub fn update_snapshot(hwnd: HWND, snap: FlyoutSnapshot) {
    unsafe {
        if !IsWindow(hwnd).as_bool() {
            return;
        }
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut FlyoutState;
        if let Some(st) = ptr.as_mut() {
            st.snap = snap;
            st.rebuild_dib();
            if st.phase == AnimPhase::Idle {
                st.present_frame(hwnd, 0, 255);
            }
            st.sync_timer(hwnd);
        }
    }
}

pub fn begin_close(hwnd: HWND) {
    unsafe {
        if !IsWindow(hwnd).as_bool() {
            return;
        }
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut FlyoutState;
        if let Some(st) = ptr.as_mut() {
            st.begin_close(hwnd);
        }
    }
}

unsafe extern "system" fn flyout_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut FlyoutState;
    if let Some(st) = ptr.as_mut() {
        match msg {
            WM_TIMER if wparam.0 == TIMER_FLYOUT_ANIM => {
                st.tick(hwnd);
                return LRESULT(0);
            }
            WM_ACTIVATE => {
                if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE {
                    st.begin_close(hwnd);
                }
                return LRESULT(0);
            }
            WM_KEYDOWN => {
                if wparam.0 as u16 == VK_ESCAPE.0 {
                    st.begin_close(hwnd);
                    return LRESULT(0);
                }
            }
            WM_SETCURSOR => {
                let hit = (lparam.0 & 0xFFFF) as u32;
                if hit == HTCLIENT && st.hovered.is_some() {
                    if let Ok(cur) = LoadCursorW(None, IDC_HAND) {
                        SetCursor(cur);
                        return LRESULT(1);
                    }
                }
            }
            WM_MOUSEMOVE => {
                if !st.tracking_leave {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    if TrackMouseEvent(&mut tme).is_ok() {
                        st.tracking_leave = true;
                    }
                }
                let x = (lparam.0 & 0xFFFF) as i16 as f32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
                let next_hov = st
                    .hits
                    .iter()
                    .find(|z| x >= z.x && x <= z.x + z.w && y >= z.y && y <= z.y + z.h)
                    .map(|z| z.action);
                if next_hov != st.hovered {
                    st.hovered = next_hov;
                    st.rebuild_dib();
                    if st.phase == AnimPhase::Idle {
                        st.present_frame(hwnd, 0, 255);
                    }
                }
                return LRESULT(0);
            }
            WM_MOUSELEAVE => {
                st.tracking_leave = false;
                if st.hovered.is_some() {
                    st.hovered = None;
                    st.rebuild_dib();
                    if st.phase == AnimPhase::Idle {
                        st.present_frame(hwnd, 0, 255);
                    }
                }
                return LRESULT(0);
            }
            WM_LBUTTONUP => {
                let x = (lparam.0 & 0xFFFF) as i16 as f32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
                if let Some(zone) = st
                    .hits
                    .iter()
                    .find(|z| x >= z.x && x <= z.x + z.w && y >= z.y && y <= z.y + z.h)
                    .copied()
                {
                    if zone.action == FlyoutAction::Refresh {
                        st.refresh_spin_start = Some(Instant::now());
                        st.rebuild_dib();
                        if st.phase == AnimPhase::Idle {
                            st.present_frame(hwnd, 0, 255);
                        }
                        st.sync_timer(hwnd);
                    }
                    if let Some(code) = encode_action(zone.action) {
                        let _ = PostMessageW(st.owner, WM_FLYOUT_ACTION, WPARAM(code), LPARAM(0));
                    }
                    if should_close_after(zone.action) {
                        st.begin_close(hwnd);
                    }
                }
                return LRESULT(0);
            }
            WM_DESTROY => {
                if st.timer_active {
                    let _ = KillTimer(hwnd, TIMER_FLYOUT_ANIM);
                    st.timer_active = false;
                }
                let owner = st.owner;
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ptr));
                let _ = PostMessageW(owner, WM_FLYOUT_CLOSED, WPARAM(0), LPARAM(0));
                return LRESULT(0);
            }
            _ => {}
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}
