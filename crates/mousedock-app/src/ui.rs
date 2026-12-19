use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use mousedock_core::theme::Color;
use mousedock_core::{
    AppSettings, BatteryCache, DeviceInfo, SettingsStore, SurfaceMode, TaskbarAnchor,
    TaskbarMonitorMode, TaskbarStyle, ThemePalette,
};
use mousedock_render::d2d::SoftwareRenderer;
use mousedock_render::surfaces::{
    dock_header_hit_test, taskbar_slot_from_x, DockHeaderAction, SurfaceRenderOptions,
    TaskbarAnimState,
};
use mousedock_render::{disable_ime, surfaces, taskbar, tray_icon};
use windows::core::{GUID, PCWSTR};
use windows::Win32::Foundation::{HMODULE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::Shell::{
    ShellExecuteW, Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO,
    NIIF_WARNING, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, GetWindowLongPtrW, GetWindowRect,
    IsWindow, KillTimer, LoadCursorW, MessageBoxW, PostMessageW, PostQuitMessage, RegisterClassExW,
    RegisterDeviceNotificationW, RegisterWindowMessageW, SendMessageW, SetCursor,
    SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow, TrackPopupMenu,
    TranslateMessage, UnregisterDeviceNotification, CS_DBLCLKS, CW_USEDEFAULT, DBT_DEVICEARRIVAL,
    DBT_DEVICEREMOVECOMPLETE, DBT_DEVNODES_CHANGED, DBT_DEVTYP_DEVICEINTERFACE,
    DEVICE_NOTIFY_WINDOW_HANDLE, DEV_BROADCAST_DEVICEINTERFACE_W, EVENT_OBJECT_REORDER,
    EVENT_SYSTEM_CAPTUREEND, EVENT_SYSTEM_FOREGROUND, GWL_EXSTYLE, GWLP_USERDATA, HDEVNOTIFY,
    HICON, HTCAPTION, HTCLIENT, HWND_NOTOPMOST, HWND_TOPMOST, IDC_ARROW, IDC_HAND, IDYES,
    MA_NOACTIVATE, MB_ICONINFORMATION, MB_YESNO, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR,
    MF_STRING, MF_UNCHECKED, MSG, PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_SHOWNOACTIVATE,
    SW_SHOWNORMAL, TPM_BOTTOMALIGN, TPM_LEFTALIGN, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WM_APP, WM_CAPTURECHANGED, WM_COMMAND, WM_DESTROY, WM_DEVICECHANGE,
    WM_EXITSIZEMOVE, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCLBUTTONDOWN, WM_POWERBROADCAST, WM_RBUTTONUP, WM_SETCURSOR,
    WM_TIMER, WNDCLASSEXW, WS_CHILD, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP, WS_VISIBLE,
};

use crate::flyout_win::{self, FlyoutSnapshot, WM_FLYOUT_ACTION, WM_FLYOUT_CLOSED};
use crate::settings_win::{self, SettingsSnapshot, WM_SETTINGS_CLOSED, WM_SETTINGS_CMD};

const WM_TRAY_ICON: u32 = WM_APP + 1;
const WM_SCAN_DONE: u32 = WM_APP + 2;
const WM_TASKBAR_ZORDER: u32 = WM_APP + 3;
const WM_BG_TOAST: u32 = WM_APP + 4;
const WM_UPDATE_PROMPT: u32 = WM_APP + 5;
const WM_SELF_UPDATE_EXIT: u32 = WM_APP + 6;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_SETTINGCHANGE: u32 = 0x001A;
const TIMER_TASKBAR_ORDER: usize = 1001;
const TIMER_CAPSULE_ANIM: usize = 1002;
const TIMER_IDLE_TRIM: usize = 1003;
const TIMER_AUTO_UPDATE: usize = 1004;

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> isize;
    fn SetProcessWorkingSetSize(hprocess: isize, min: usize, max: usize) -> i32;
}

/// 静置时温和请求系统回收未活跃的物理内存页，降低常驻 WorkingSet，不触发周期性 CPU 唤醒。
fn trim_working_set_now() {
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

/// 全局记录隐藏控制窗句柄，供 WinEventHook 实时把任务栏点击/前台切换事件投递给 UI 线程。
static GLOBAL_HOST_HWND: AtomicIsize = AtomicIsize::new(0);

const CMD_OPEN_SETTINGS: usize = 1999;

const CMD_MODE_TASKBAR: usize = 2001;
const CMD_MODE_DOCK: usize = 2002;
const CMD_MODE_MINI: usize = 2003;
const CMD_MODE_EDGE: usize = 2004;
const CMD_MODE_TRAY_ONLY: usize = 2005;

const CMD_STYLE_CAPSULE: usize = 2050;
const CMD_STYLE_RING: usize = 2051;
const CMD_STYLE_CARD: usize = 2052;

const CMD_ANCHOR_LEFT: usize = 2061;
const CMD_ANCHOR_ICONS_LEFT: usize = 2062;
const CMD_ANCHOR_ICONS_RIGHT: usize = 2063;
const CMD_ANCHOR_TRAY: usize = 2064;

const CMD_BG_OPACITY_0: usize = 2070;
const CMD_BG_OPACITY_25: usize = 2071;
const CMD_BG_OPACITY_50: usize = 2072;
const CMD_BG_OPACITY_75: usize = 2073;
const CMD_BG_OPACITY_100: usize = 2074;

const CMD_GAP_M6: usize = 2080;
const CMD_GAP_M4: usize = 2081;
const CMD_GAP_M2: usize = 2082;
const CMD_GAP_0: usize = 2083;
const CMD_GAP_P2: usize = 2084;

const CMD_MON_PRIMARY: usize = 2090;
const CMD_MON_ALL: usize = 2091;
const CMD_MON_SECONDARY: usize = 2092;

const CMD_COLOR_TXT_AUTO: usize = 2094;
const CMD_COLOR_TXT_WHITE: usize = 2095;
const CMD_COLOR_TXT_DARK: usize = 2096;
const CMD_COLOR_TXT_MINT: usize = 2097;
const CMD_COLOR_TXT_AMBER: usize = 2098;
const CMD_COLOR_LOW_DEFAULT: usize = 2110;
const CMD_COLOR_LOW_ORANGE: usize = 2111;
const CMD_COLOR_LOW_PINK: usize = 2112;
const CMD_COLOR_CHG_DEFAULT: usize = 2115;
const CMD_COLOR_CHG_GREEN: usize = 2116;
const CMD_COLOR_CHG_VIOLET: usize = 2117;

const CMD_THEME_DUSK: usize = 2101;
const CMD_THEME_MINT: usize = 2102;
const CMD_THEME_CLOUD: usize = 2103;
const CMD_THEME_FROST: usize = 2104;

const CMD_REFRESH_NOW: usize = 2201;
const CMD_TOGGLE_MULTI_TRAY: usize = 2204;
const CMD_TOGGLE_SAFE_MODE: usize = 2202;
const CMD_TOGGLE_AUTOSTART: usize = 2203;
const CMD_TOGGLE_FULLSCREEN_HIDE: usize = 2205;
const CMD_TOGGLE_CLICK_THROUGH: usize = 2206;
const CMD_TOGGLE_AUTO_UPDATE: usize = 2207;
const CMD_DPI_400: usize = 2210;
const CMD_DPI_800: usize = 2211;
const CMD_DPI_1200: usize = 2212;
const CMD_DPI_1600: usize = 2213;
const CMD_DPI_2400: usize = 2214;
const CMD_DPI_3200: usize = 2215;
const CMD_AUDIO_VOL_UP: usize = 2220;
const CMD_AUDIO_VOL_DOWN: usize = 2221;
const CMD_AUDIO_MUTE_OUT: usize = 2222;
const CMD_AUDIO_MUTE_MIC: usize = 2223;
const CMD_EXPORT_DIAG: usize = 2230;
const CMD_CHECK_UPDATE: usize = 2231;
const CMD_EXIT: usize = 2299;

struct BgToastPayload {
    title: String,
    body: String,
    warning: bool,
    open_url: Option<String>,
}

const GUID_DEVINTERFACE_HID: GUID = GUID::from_u128(0x4D1E55B2_F16F_11CF_88CB_001111000030);
const HOST_CLASS: &str = "MouseDockRustHostWnd";
const SURFACE_CLASS: &str = "MouseDockRustSurfaceWnd";

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

/// 读取 Windows 任务栏是否为浅色主题（与原版 TaskbarWindow.SystemForeground 一致）。
fn is_system_light_taskbar() -> bool {
    let key_w = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let val_w = wide("SystemUsesLightTheme");
    let mut hkey = HKEY::default();
    unsafe {
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(key_w.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let mut data = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        let ok = RegQueryValueExW(
            hkey,
            PCWSTR(val_w.as_ptr()),
            None,
            None,
            Some(&mut data as *mut u32 as *mut u8),
            Some(&mut size),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        ok && data == 1
    }
}

struct ScanTrigger {
    lock: Mutex<(bool, bool, AppSettings)>, // (scan_now, stop, settings_snapshot)
    cv: Condvar,
}

struct SharedDevices {
    devices: Mutex<Vec<DeviceInfo>>,
}

struct TraySlot {
    id: u32,
    icon: HICON,
}

struct AppState {
    hinstance: HMODULE,
    store: SettingsStore,
    settings: AppSettings,
    /// 按需懒创建的软件 D2D/DWrite 渲染器：静置 12 秒后主动释放以将私有内存压到最低，下次绘制毫秒级重建。
    renderer: Option<SoftwareRenderer>,
    /// 隐藏主控制窗：拥有托盘、热插拔监听、休眠监听、定时器与设置消息。
    host_hwnd: HWND,
    /// 按需创建的显示窗：任务栏模式下直接为 Shell_TrayWnd 原生 WS_CHILD，其余模式为独立 WS_POPUP。
    surface_hwnd: Option<HWND>,
    /// 多显示器副任务栏同步胶囊窗口列表：`(mirror_hwnd, secondary_bar_hwnd)`。
    secondary_surfaces: Vec<(HWND, HWND)>,
    surface_is_taskbar_child: bool,
    surface_taskbar_parent: Option<HWND>,
    /// 若当前 Shell_TrayWnd 拒绝跨进程挂载（0x80070005），记录下来绝不反复销毁重建！
    attach_denied_bar: Option<HWND>,
    /// 自动隐藏任务栏缩起或全屏游戏/视频期间的临时隐藏标志（绝不改写用户 `surface_hidden` 配置）。
    temp_hidden: bool,
    taskbar_stable_ticks: u32,
    taskbar_timer_slow: bool,
    last_dpi: Option<u32>,
    win_event_hooks: Vec<HWINEVENTHOOK>,
    settings_hwnd: Option<HWND>,
    flyout_hwnd: Option<HWND>,
    last_flyout_closed: Option<Instant>,
    save_status: String,
    tray_slots: Vec<TraySlot>,
    dev_notify: Option<HDEVNOTIFY>,
    taskbar_created_msg: u32,
    devices: Vec<DeviceInfo>,
    shared_devices: Arc<SharedDevices>,
    trigger: Arc<ScanTrigger>,
    low_notified: HashSet<String>,
    prev_charging: HashMap<String, bool>,
    full_notified: HashSet<String>,
    surface_width: i32,
    last_taskbar_pos: Option<(i32, i32)>,
    taskbar_hovered: bool,
    taskbar_pressed: bool,
    tb_dragging: bool,
    tb_drag_start_cursor_x: i32,
    tb_drag_start_win_x: i32,
    hovered_slot: Option<usize>,
    tracking_mouse_leave: bool,
    menu_open: bool,
    last_menu_closed: Option<Instant>,
    // 任务栏按需微动效状态（动画收敛且无充电设备时自动停表，保持 0% 闲置 CPU）
    anim_hover_t: f32,
    anim_press_t: f32,
    anim_slot_pos: f32,
    anim_slot_alpha: f32,
    anim_appear_t: f32,
    anim_charge_phase: f32,
    anim_last_tick: Instant,
    anim_timer_running: bool,
}

impl AppState {
    fn palette(&self) -> ThemePalette {
        ThemePalette::by_id(&self.settings.theme_id).with_custom_colors(
            &self.settings.low_battery_color,
            &self.settings.charging_color,
        )
    }

    fn ensure_renderer_ready(&mut self) -> bool {
        if self.renderer.is_none() {
            self.renderer = SoftwareRenderer::new().ok();
        }
        self.renderer.is_some()
    }

    fn query_audio_snapshot() -> (Option<u8>, bool, Option<bool>) {
        let eps = mousedock_hal::audio::enumerate_audio_endpoints();
        let out = eps.iter().find(|e| !e.is_capture && e.is_default);
        let mic = eps.iter().find(|e| e.is_capture && e.is_default);
        (
            out.and_then(|e| e.volume),
            out.and_then(|e| e.muted).unwrap_or(false),
            mic.and_then(|e| e.muted),
        )
    }

    fn build_flyout_snapshot(&self) -> FlyoutSnapshot {
        let (audio_volume, audio_muted, mic_muted) = Self::query_audio_snapshot();
        let dev_dpi = self
            .devices
            .iter()
            .find(|d| d.is_display_eligible() && d.dpi.is_some())
            .and_then(|d| d.dpi);
        FlyoutSnapshot {
            settings: self.settings.clone(),
            devices: self.devices.clone(),
            current_dpi: dev_dpi.or(self.last_dpi),
            audio_volume,
            audio_muted,
            mic_muted,
        }
    }

    fn set_taskbar_timer_fast(&mut self) {
        self.taskbar_stable_ticks = 0;
        if self.taskbar_timer_slow {
            unsafe {
                SetTimer(self.host_hwnd, TIMER_TASKBAR_ORDER, 400, None);
            }
            self.taskbar_timer_slow = false;
        }
    }

    fn visible_devices(&self) -> Vec<&DeviceInfo> {
        self.devices
            .iter()
            .filter(|d| d.is_display_eligible())
            .collect()
    }

    fn dpi_scale(&self, reference_hwnd: HWND) -> f32 {
        let dpi = unsafe { GetDpiForWindow(reference_hwnd) };
        if dpi == 0 {
            1.0
        } else {
            dpi as f32 / 96.0
        }
    }

    fn request_scan(&self) {
        let mut guard = self.trigger.lock.lock().unwrap();
        guard.0 = true;
        guard.2 = self.settings.clone();
        self.trigger.cv.notify_one();
    }

    fn save_settings(&mut self) {
        match self.store.try_save(&self.settings) {
            Ok(()) => self.save_status = "设置已保存".to_string(),
            Err(e) => self.save_status = format!("保存失败：{e}"),
        }
        self.sync_settings_window();
        self.sync_flyout_window();
    }

    fn sync_flyout_window(&self) {
        if let Some(fhwnd) = self.flyout_hwnd {
            flyout_win::update_snapshot(fhwnd, self.build_flyout_snapshot());
        }
    }

    fn toggle_flyout(&mut self, self_ptr: *mut AppState, anchor_override: Option<HWND>) {
        if let Some(fhwnd) = self.flyout_hwnd {
            flyout_win::begin_close(fhwnd);
            return;
        }
        let recently_closed = self
            .last_flyout_closed
            .map(|t| t.elapsed() < Duration::from_millis(240))
            .unwrap_or(false);
        if recently_closed {
            return;
        }
        let Some(shwnd) = anchor_override.or(self.surface_hwnd) else {
            self.show_context_menu(self_ptr, true);
            return;
        };
        let mut anchor = RECT::default();
        if unsafe { GetWindowRect(shwnd, &mut anchor) }.is_err() {
            self.show_context_menu(self_ptr, true);
            return;
        }
        let work = self.work_area_for(shwnd);
        let snap = self.build_flyout_snapshot();
        if let Some(fhwnd) = flyout_win::open_flyout(self.host_hwnd, anchor, work, snap) {
            self.flyout_hwnd = Some(fhwnd);
            self.ensure_anim_timer();
        }
    }

    fn has_charging_visible_device(&self) -> bool {
        self.devices
            .iter()
            .any(|d| d.is_display_eligible() && d.charging)
    }

    fn ensure_anim_timer(&mut self) {
        if self.settings.resolved_surface_mode() != SurfaceMode::Taskbar
            || self.settings.surface_hidden
        {
            self.stop_anim_timer();
            return;
        }
        if !self.anim_timer_running {
            self.anim_last_tick = Instant::now();
            unsafe {
                SetTimer(self.host_hwnd, TIMER_CAPSULE_ANIM, 16, None);
            }
            self.anim_timer_running = true;
        }
    }

    fn stop_anim_timer(&mut self) {
        if self.anim_timer_running {
            unsafe {
                let _ = KillTimer(self.host_hwnd, TIMER_CAPSULE_ANIM);
            }
            self.anim_timer_running = false;
        }
    }

    fn step_capsule_animation(&mut self, self_ptr: *mut AppState) {
        if self.settings.resolved_surface_mode() != SurfaceMode::Taskbar
            || self.settings.surface_hidden
            || self.surface_hwnd.is_none()
        {
            self.stop_anim_timer();
            return;
        }

        let now = Instant::now();
        let dt = (now - self.anim_last_tick).as_secs_f32().clamp(0.001, 0.05);
        self.anim_last_tick = now;

        let target_hover = if self.taskbar_hovered || self.menu_open || self.flyout_hwnd.is_some() {
            1.0
        } else {
            0.0
        };
        let target_press = if self.taskbar_pressed { 1.0 } else { 0.0 };
        let target_slot_alpha = if self.hovered_slot.is_some() { 1.0 } else { 0.0 };
        let target_slot_pos = self.hovered_slot.map(|i| i as f32).unwrap_or(self.anim_slot_pos);

        let approach = |cur: f32, tgt: f32, rate: f32| -> f32 {
            let factor = 1.0 - (-rate * dt).exp();
            let next = cur + (tgt - cur) * factor;
            if (tgt - next).abs() < 0.006 {
                tgt
            } else {
                next
            }
        };

        let prev_hover = self.anim_hover_t;
        let prev_press = self.anim_press_t;
        let prev_slot_pos = self.anim_slot_pos;
        let prev_slot_alpha = self.anim_slot_alpha;
        let prev_appear = self.anim_appear_t;

        self.anim_hover_t = approach(self.anim_hover_t, target_hover, 15.0);
        self.anim_press_t = approach(self.anim_press_t, target_press, 26.0);
        self.anim_slot_alpha = approach(self.anim_slot_alpha, target_slot_alpha, 16.0);
        self.anim_slot_pos = approach(self.anim_slot_pos, target_slot_pos, 20.0);
        self.anim_appear_t = (self.anim_appear_t + dt / 0.18).min(1.0);

        let charging = self.has_charging_visible_device();
        if charging {
            self.anim_charge_phase = (self.anim_charge_phase + dt * 0.65).fract();
        }

        let changed = (self.anim_hover_t - prev_hover).abs() > 0.001
            || (self.anim_press_t - prev_press).abs() > 0.001
            || (self.anim_slot_pos - prev_slot_pos).abs() > 0.001
            || (self.anim_slot_alpha - prev_slot_alpha).abs() > 0.001
            || (self.anim_appear_t - prev_appear).abs() > 0.001
            || charging;

        if changed {
            self.redraw_surface(self_ptr);
        }

        let settled = (self.anim_hover_t - target_hover).abs() < 0.001
            && (self.anim_press_t - target_press).abs() < 0.001
            && (self.anim_slot_alpha - target_slot_alpha).abs() < 0.001
            && (self.anim_slot_pos - target_slot_pos).abs() < 0.001
            && self.anim_appear_t >= 1.0
            && !charging;

        if settled {
            self.stop_anim_timer();
        }
    }

    fn sync_settings_window(&self) {
        if let Some(shwnd) = self.settings_hwnd {
            settings_win::update_snapshot(
                shwnd,
                SettingsSnapshot {
                    settings: self.settings.clone(),
                    devices: self.devices.clone(),
                    save_status: self.save_status.clone(),
                },
            );
        }
    }

    fn open_settings(&mut self) {
        let snap = SettingsSnapshot {
            settings: self.settings.clone(),
            devices: self.devices.clone(),
            save_status: self.save_status.clone(),
        };
        let _ = settings_win::open_or_focus(&mut self.settings_hwnd, self.host_hwnd, snap);
    }

    fn destroy_secondary_surfaces(&mut self) {
        for (sh, _) in self.secondary_surfaces.drain(..) {
            unsafe {
                if IsWindow(sh).as_bool() {
                    SetWindowLongPtrW(sh, GWLP_USERDATA, 0);
                    let _ = DestroyWindow(sh);
                }
            }
        }
    }

    fn destroy_surface(&mut self) {
        self.destroy_secondary_surfaces();
        if let Some(sh) = self.surface_hwnd.take() {
            unsafe {
                if IsWindow(sh).as_bool() {
                    SetWindowLongPtrW(sh, GWLP_USERDATA, 0);
                    let _ = DestroyWindow(sh);
                }
            }
        }
        self.surface_is_taskbar_child = false;
        self.surface_taskbar_parent = None;
        self.last_taskbar_pos = None;
        self.temp_hidden = false;
        self.taskbar_hovered = false;
        self.taskbar_pressed = false;
        self.tb_dragging = false;
        self.hovered_slot = None;
        self.tracking_mouse_leave = false;
        self.anim_hover_t = 0.0;
        self.anim_press_t = 0.0;
        self.anim_slot_alpha = 0.0;
        self.anim_appear_t = 0.0;
        self.stop_anim_timer();
    }

    /// 确保当前显示窗与模式匹配：
    /// - Taskbar 模式：直接在 `Shell_TrayWnd` 下创建原生 `WS_CHILD | WS_EX_LAYERED` 子窗口（永不被点击任务栏遮挡）；
    /// - Dock / Mini / Edge 模式：创建独立 `WS_POPUP | WS_EX_LAYERED` 顶层窗口。
    fn ensure_surface_window(
        &mut self,
        self_ptr: *mut AppState,
        mode: SurfaceMode,
        taskbar_parent: Option<HWND>,
    ) -> Option<HWND> {
        let want_child = mode == SurfaceMode::Taskbar
            && taskbar_parent.is_some()
            && self.attach_denied_bar != taskbar_parent;

        let valid_existing = self.surface_hwnd.filter(|&h| {
            let alive = unsafe { IsWindow(h).as_bool() };
            if !alive {
                return false;
            }
            if want_child {
                let Some(bar) = taskbar_parent else {
                    return false;
                };
                self.surface_is_taskbar_child
                    && self.surface_taskbar_parent == Some(bar)
                    && taskbar::is_attached_to(h, bar)
            } else {
                !self.surface_is_taskbar_child
            }
        });

        if let Some(h) = valid_existing {
            return Some(h);
        }

        self.destroy_surface();

        let cls = wide(SURFACE_CLASS);
        let title = wide("MouseDock");
        let mut is_child = false;
        let hwnd = unsafe {
            let child_try = if want_child {
                let bar = taskbar_parent?;
                match CreateWindowExW(
                    WS_EX_LAYERED | WS_EX_TOOLWINDOW,
                    PCWSTR(cls.as_ptr()),
                    PCWSTR(title.as_ptr()),
                    WS_CHILD | WS_VISIBLE,
                    0,
                    0,
                    1,
                    1,
                    bar,
                    None,
                    self.hinstance,
                    None,
                ) {
                    Ok(h) if taskbar::is_attached_to(h, bar) => Some(h),
                    Ok(h) => {
                        let _ = DestroyWindow(h);
                        self.attach_denied_bar = Some(bar);
                        None
                    }
                    Err(_) => {
                        self.attach_denied_bar = Some(bar);
                        None
                    }
                }
            } else {
                None
            };
            if let Some(h) = child_try {
                is_child = true;
                Some(h)
            } else {
                let owned_try = if mode == SurfaceMode::Taskbar {
                    taskbar_parent.and_then(|bar| {
                        CreateWindowExW(
                            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                            PCWSTR(cls.as_ptr()),
                            PCWSTR(title.as_ptr()),
                            WS_POPUP,
                            CW_USEDEFAULT,
                            CW_USEDEFAULT,
                            1,
                            1,
                            bar,
                            None,
                            self.hinstance,
                            None,
                        )
                        .ok()
                    })
                } else {
                    None
                };
                owned_try.or_else(|| {
                    CreateWindowExW(
                        WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                        PCWSTR(cls.as_ptr()),
                        PCWSTR(title.as_ptr()),
                        WS_POPUP,
                        CW_USEDEFAULT,
                        CW_USEDEFAULT,
                        1,
                        1,
                        None,
                        None,
                        self.hinstance,
                        None,
                    )
                    .ok()
                })
            }
        }?;

        disable_ime(hwnd);
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, self_ptr as isize);
        }

        self.surface_hwnd = Some(hwnd);
        self.surface_is_taskbar_child = is_child;
        self.surface_taskbar_parent = if is_child { taskbar_parent } else { None };
        Some(hwnd)
    }

    fn remove_all_trays(&mut self) {
        unsafe {
            for slot in self.tray_slots.drain(..) {
                let nid = NOTIFYICONDATAW {
                    cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: self.host_hwnd,
                    uID: slot.id,
                    ..Default::default()
                };
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
                let _ = DestroyIcon(slot.icon);
            }
        }
    }

    fn schedule_idle_trim(&self) {
        unsafe {
            SetTimer(self.host_hwnd, TIMER_IDLE_TRIM, 12_000, None);
        }
    }

    fn update_trays(&mut self) {
        let palette = self.palette();
        let light_taskbar = is_system_light_taskbar();
        let visible = self.visible_devices();
        let ref_hwnd = taskbar::query_taskbar()
            .map(|g| g.hwnd)
            .unwrap_or(self.host_hwnd);
        let icon_size = (32.0 * self.dpi_scale(ref_hwnd)).round() as i32;

        let mut desired: Vec<(u32, Option<DeviceInfo>, String)> = Vec::new();
        if self.settings.multi_tray && visible.len() > 1 {
            for (i, dev) in visible.iter().take(4).enumerate() {
                let extra = dev
                    .tws_summary()
                    .map(|s| format!(" [{s}]"))
                    .unwrap_or_default();
                let tip = if dev.charging {
                    format!("{} · {}{} (充电中)", dev.display_name(), dev.level_text(), extra)
                } else {
                    format!("{} · {}{}", dev.display_name(), dev.level_text(), extra)
                };
                desired.push(((i as u32) + 1, Some((*dev).clone()), tip));
            }
        } else {
            let primary = visible.first().map(|d| (*d).clone());
            let tooltip = if visible.is_empty() {
                "MouseDock · 未发现无线外设".to_string()
            } else {
                visible
                    .iter()
                    .take(4)
                    .map(|d| {
                        let extra = d
                            .tws_summary()
                            .map(|s| format!(" ({s})"))
                            .unwrap_or_default();
                        if d.charging {
                            format!("{}: {}{} (充电中)", d.display_name(), d.level_text(), extra)
                        } else {
                            format!("{}: {}{}", d.display_name(), d.level_text(), extra)
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            desired.push((1, primary, tooltip));
        }

        if !self.ensure_renderer_ready() {
            return;
        }
        let low_warn = self.settings.low_battery_warn;
        let rendered_icons: Vec<(u32, HICON, String)> = {
            let Some(ref renderer) = self.renderer else {
                return;
            };
            desired
                .into_iter()
                .filter_map(|(slot_id, dev, tooltip)| {
                    tray_icon::render_battery_tray_icon(
                        renderer,
                        dev.as_ref(),
                        &palette,
                        low_warn,
                        icon_size,
                        light_taskbar,
                    )
                    .ok()
                    .map(|hicon| (slot_id, hicon, tooltip))
                })
                .collect()
        };

        unsafe {
            let keep_max = rendered_icons.len() as u32;
            let mut i = 0;
            while i < self.tray_slots.len() {
                if self.tray_slots[i].id > keep_max {
                    let removed = self.tray_slots.remove(i);
                    let nid = NOTIFYICONDATAW {
                        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                        hWnd: self.host_hwnd,
                        uID: removed.id,
                        ..Default::default()
                    };
                    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
                    let _ = DestroyIcon(removed.icon);
                } else {
                    i += 1;
                }
            }
        }

        for (slot_id, new_icon, tooltip) in rendered_icons {
            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.host_hwnd,
                uID: slot_id,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: WM_TRAY_ICON,
                hIcon: new_icon,
                ..Default::default()
            };
            let tip_w: Vec<u16> = tooltip.encode_utf16().take(nid.szTip.len() - 1).collect();
            nid.szTip[..tip_w.len()].copy_from_slice(&tip_w);

            unsafe {
                if let Some(existing) = self.tray_slots.iter_mut().find(|s| s.id == slot_id) {
                    let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
                    let old = std::mem::replace(&mut existing.icon, new_icon);
                    let _ = DestroyIcon(old);
                } else if Shell_NotifyIconW(NIM_ADD, &nid).as_bool() {
                    self.tray_slots.push(TraySlot {
                        id: slot_id,
                        icon: new_icon,
                    });
                } else {
                    let _ = DestroyIcon(new_icon);
                }
            }
        }
    }

    fn send_balloon(&self, title: &str, body: &str, warning: bool) {
        if self.tray_slots.is_empty() {
            return;
        }
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.host_hwnd,
            uID: 1,
            uFlags: NIF_INFO,
            dwInfoFlags: if warning { NIIF_WARNING } else { NIIF_INFO },
            ..Default::default()
        };
        let t_w: Vec<u16> = title.encode_utf16().take(nid.szInfoTitle.len() - 1).collect();
        nid.szInfoTitle[..t_w.len()].copy_from_slice(&t_w);
        let b_w: Vec<u16> = body.encode_utf16().take(nid.szInfo.len() - 1).collect();
        nid.szInfo[..b_w.len()].copy_from_slice(&b_w);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    fn evaluate_notifications(&mut self) {
        let low_th = self.settings.low_battery_warn;
        let notify_full = self.settings.notify_charge_completed;
        let mut pending_balloons: Vec<(String, String, bool)> = Vec::new();

        for dev in &self.devices {
            if !dev.is_display_eligible() || dev.stale {
                continue;
            }
            if let Some(lvl) = dev.level {
                if low_th > 0 && !dev.charging && lvl <= low_th {
                    if self.low_notified.insert(dev.id.clone()) {
                        pending_balloons.push((
                            "外设电量偏低".into(),
                            format!("{} 当前电量 {}%，请及时充电。", dev.display_name(), lvl),
                            true,
                        ));
                    }
                } else if lvl >= low_th.saturating_add(5) || dev.charging {
                    self.low_notified.remove(&dev.id);
                }

                let was_charging = self.prev_charging.get(&dev.id).copied().unwrap_or(false);
                if notify_full && lvl == 100 && (dev.charging || was_charging) {
                    if self.full_notified.insert(dev.id.clone()) {
                        pending_balloons.push((
                            "外设已充满电".into(),
                            format!("{} 电量已达 100%。", dev.display_name()),
                            false,
                        ));
                    }
                } else if lvl < 98 {
                    self.full_notified.remove(&dev.id);
                }
            }
            self.prev_charging.insert(dev.id.clone(), dev.charging);
        }

        for (title, body, warn) in pending_balloons {
            self.send_balloon(&title, &body, warn);
        }
    }

    fn redraw_surface(&mut self, self_ptr: *mut AppState) {
        let mode = self.settings.resolved_surface_mode();
        if mode == SurfaceMode::TrayOnly || self.settings.surface_hidden {
            self.destroy_surface();
            return;
        }

        let all_bars = if mode == SurfaceMode::Taskbar {
            taskbar::query_all_taskbars(self.settings.resolved_taskbar_monitor_mode())
        } else {
            Vec::new()
        };
        let taskbar_geo = all_bars.first().copied();
        let was_created = self.surface_hwnd.is_none();
        let Some(shwnd) = self.ensure_surface_window(self_ptr, mode, taskbar_geo.map(|g| g.hwnd))
        else {
            return;
        };
        if was_created && mode == SurfaceMode::Taskbar {
            self.anim_appear_t = 0.15;
            self.ensure_anim_timer();
        }
        if !self.ensure_renderer_ready() {
            return;
        }

        // 非任务栏悬浮窗同步应用鼠标穿透（WS_EX_TRANSPARENT）
        if mode != SurfaceMode::Taskbar {
            unsafe {
                let cur_ex = GetWindowLongPtrW(shwnd, GWL_EXSTYLE);
                let next_ex = if self.settings.click_through {
                    cur_ex | (WS_EX_TRANSPARENT.0 as isize)
                } else {
                    cur_ex & !(WS_EX_TRANSPARENT.0 as isize)
                };
                if next_ex != cur_ex {
                    SetWindowLongPtrW(shwnd, GWL_EXSTYLE, next_ex);
                    let _ = SetWindowPos(
                        shwnd,
                        None,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                    );
                }
            }
        }

        let ref_hwnd = taskbar_geo.map(|g| g.hwnd).unwrap_or(shwnd);
        let scale = self.dpi_scale(ref_hwnd);
        let palette = self.palette();
        let opts = SurfaceRenderOptions {
            low_threshold: self.settings.low_battery_warn,
            scale,
            taskbar_style: self.settings.resolved_taskbar_style(),
            taskbar_bg_opacity: self.settings.taskbar_bg_opacity,
            taskbar_item_gap: self.settings.taskbar_item_gap,
            taskbar_anim: TaskbarAnimState {
                hover_t: self.anim_hover_t,
                press_t: self.anim_press_t,
                slot_pos: self.anim_slot_pos,
                slot_alpha: self.anim_slot_alpha,
                charge_phase: self.anim_charge_phase,
            },
            continuous_ring: self.settings.continuous_battery_ring,
            taskbar_light_theme: is_system_light_taskbar(),
            taskbar_text_color: Color::from_hex(&self.settings.taskbar_text_color),
            taskbar_size_percent: self.settings.taskbar_size_percent as f32,
            always_on_top: self.settings.always_on_top,
        };
        let dib = {
            let visible = self.visible_devices();
            let Some(ref renderer) = self.renderer else {
                return;
            };
            match surfaces::render_surface(renderer, mode, &visible, &palette, opts) {
                Ok(d) => d,
                Err(_) => return,
            }
        };

        self.surface_width = dib.width;
        let (screen_x, screen_y) =
            self.compute_window_position(mode, dib.width, dib.height, scale, taskbar_geo);
        let (px, py) = taskbar::screen_to_present_coords(shwnd, screen_x, screen_y);
        if mode == SurfaceMode::Taskbar {
            self.last_taskbar_pos = Some((screen_x, screen_y));
        }

        let base_alpha = self.settings.opacity.clamp(0.4, 1.0) as f32;
        let appear_mul = if mode == SurfaceMode::Taskbar {
            let t = self.anim_appear_t.clamp(0.0, 1.0);
            1.0 - (1.0 - t).powi(3)
        } else {
            1.0
        };
        let alpha = (base_alpha * appear_mul * 255.0).round().clamp(1.0, 255.0) as u8;
        let hide_for_slid_out = taskbar_geo
            .map(|g| taskbar::is_taskbar_currently_slid_out(&g))
            .unwrap_or(false);
        let hide_for_fullscreen = if let Some(geo) = taskbar_geo {
            taskbar::is_taskbar_covered_by_fullscreen(geo.hwnd, shwnd)
        } else {
            self.settings.fullscreen_auto_hide && taskbar::is_fullscreen_busy()
        };
        self.temp_hidden = hide_for_slid_out || hide_for_fullscreen;

        if dib.present_to_layered_window(shwnd, px, py, alpha).is_ok() {
            unsafe {
                let _ = ShowWindow(
                    shwnd,
                    if self.temp_hidden { SW_HIDE } else { SW_SHOWNOACTIVATE },
                );
            }
            if !self.temp_hidden {
                if let Some(geo) = taskbar_geo {
                    taskbar::ensure_taskbar_order(shwnd, geo.hwnd);
                } else {
                    unsafe {
                        let z = if self.settings.always_on_top {
                            HWND_TOPMOST
                        } else {
                            HWND_NOTOPMOST
                        };
                        let _ = SetWindowPos(
                            shwnd,
                            z,
                            0,
                            0,
                            0,
                            0,
                            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                        );
                    }
                }
            }
        }

        // 多显示器副任务栏同步胶囊（仅当模式为 Taskbar 且存在额外副任务栏时创建，零浪费）
        if mode == SurfaceMode::Taskbar && all_bars.len() > 1 {
            self.sync_secondary_taskbars(self_ptr, &all_bars[1..], &dib, alpha);
        } else {
            self.destroy_secondary_surfaces();
        }
    }

    fn sync_secondary_taskbars(
        &mut self,
        self_ptr: *mut AppState,
        extra_bars: &[taskbar::TaskbarGeometry],
        dib: &mousedock_render::d2d::DibSurface,
        alpha: u8,
    ) {
        let target_bars: Vec<HWND> = extra_bars.iter().map(|g| g.hwnd).collect();
        // 清理已消失或不再需要的副任务栏镜像窗
        let mut i = 0;
        while i < self.secondary_surfaces.len() {
            let (sh, bh) = self.secondary_surfaces[i];
            let keep = target_bars.contains(&bh) && unsafe { IsWindow(sh).as_bool() };
            if !keep {
                self.secondary_surfaces.remove(i);
                unsafe {
                    if IsWindow(sh).as_bool() {
                        SetWindowLongPtrW(sh, GWLP_USERDATA, 0);
                        let _ = DestroyWindow(sh);
                    }
                }
            } else {
                i += 1;
            }
        }

        let cls = wide(SURFACE_CLASS);
        let title = wide("MouseDock");
        let anchor = self.settings.resolved_taskbar_anchor();
        let offset_base = self.settings.taskbar_icon_offset;

        for geo in extra_bars {
            let sh = if let Some((existing, _)) =
                self.secondary_surfaces.iter().find(|(_, bh)| *bh == geo.hwnd)
            {
                *existing
            } else {
                let created = unsafe {
                    CreateWindowExW(
                        WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                        PCWSTR(cls.as_ptr()),
                        PCWSTR(title.as_ptr()),
                        WS_POPUP,
                        CW_USEDEFAULT,
                        CW_USEDEFAULT,
                        1,
                        1,
                        None,
                        None,
                        self.hinstance,
                        None,
                    )
                    .ok()
                };
                let Some(h) = created else { continue };
                disable_ime(h);
                unsafe {
                    SetWindowLongPtrW(h, GWLP_USERDATA, self_ptr as isize);
                }
                self.secondary_surfaces.push((h, geo.hwnd));
                h
            };

            let scale = self.dpi_scale(geo.hwnd);
            let offset = (offset_base * scale as f64).round() as i32;
            let eff_anchor = if anchor == TaskbarAnchor::Custom {
                TaskbarAnchor::Left
            } else {
                anchor
            };
            let (sx, sy) = taskbar::compute_capsule_position(
                geo,
                dib.width,
                dib.height,
                eff_anchor,
                None,
                offset,
            );
            let hide_sec = taskbar::is_taskbar_currently_slid_out(geo)
                || taskbar::is_taskbar_covered_by_fullscreen(geo.hwnd, sh);
            if dib.present_to_layered_window(sh, sx, sy, alpha).is_ok() {
                unsafe {
                    let _ = ShowWindow(sh, if hide_sec { SW_HIDE } else { SW_SHOWNOACTIVATE });
                }
                if !hide_sec {
                    taskbar::ensure_taskbar_order(sh, geo.hwnd);
                }
            }
        }
    }

    fn maintain_taskbar_attachment(&mut self, self_ptr: *mut AppState) {
        let mode = self.settings.resolved_surface_mode();
        if self.settings.surface_hidden || mode == SurfaceMode::TrayOnly {
            return;
        }

        // 非任务栏悬浮窗：全屏游戏/观影自动免打扰隐藏与退出恢复
        if mode != SurfaceMode::Taskbar {
            if let Some(shwnd) = self.surface_hwnd {
                let want_hide = self.settings.fullscreen_auto_hide && taskbar::is_fullscreen_busy();
                if want_hide != self.temp_hidden {
                    self.temp_hidden = want_hide;
                    unsafe {
                        let _ = ShowWindow(
                            shwnd,
                            if want_hide { SW_HIDE } else { SW_SHOWNOACTIVATE },
                        );
                    }
                }
            }
            return;
        }

        let all_bars = taskbar::query_all_taskbars(self.settings.resolved_taskbar_monitor_mode());
        let Some(geo) = all_bars.first().copied() else {
            return;
        };
        let Some(shwnd) = self.surface_hwnd else {
            self.set_taskbar_timer_fast();
            self.redraw_surface(self_ptr);
            return;
        };
        if !unsafe { IsWindow(shwnd).as_bool() } {
            self.set_taskbar_timer_fast();
            self.redraw_surface(self_ptr);
            return;
        }

        // 自动隐藏任务栏或全屏视频/游戏覆盖：立即隐藏胶囊，退出后自动恢复
        let want_hide = taskbar::is_taskbar_currently_slid_out(&geo)
            || taskbar::is_taskbar_covered_by_fullscreen(geo.hwnd, shwnd);
        if want_hide != self.temp_hidden {
            self.temp_hidden = want_hide;
            self.set_taskbar_timer_fast();
            unsafe {
                let _ = ShowWindow(shwnd, if want_hide { SW_HIDE } else { SW_SHOWNOACTIVATE });
            }
            if !want_hide {
                self.redraw_surface(self_ptr);
            }
        }
        // 同步各副屏任务栏独立的全屏/自动隐藏状态（单屏全屏不影响另一块屏）
        for &(sec_sh, sec_bar) in &self.secondary_surfaces {
            let sec_hide = taskbar::is_taskbar_covered_by_fullscreen(sec_bar, sec_sh);
            unsafe {
                let _ = ShowWindow(sec_sh, if sec_hide { SW_HIDE } else { SW_SHOWNOACTIVATE });
            }
            if !sec_hide {
                taskbar::ensure_taskbar_order(sec_sh, sec_bar);
            }
        }
        if want_hide {
            return;
        }

        // 仅当当前 bar 尚未被拒绝且未挂载时才尝试重挂，杜绝反复销毁重建闪烁
        if self.attach_denied_bar != Some(geo.hwnd) && !taskbar::is_attached_to(shwnd, geo.hwnd) {
            self.set_taskbar_timer_fast();
            self.redraw_surface(self_ptr);
            return;
        }
        taskbar::ensure_taskbar_order(shwnd, geo.hwnd);

        // 拖拽过程中由鼠标实时定位，定时器不抢位；平时仅当任务栏/托盘位置改变时重定位
        if self.tb_dragging {
            return;
        }
        let scale = self.dpi_scale(geo.hwnd);
        let mut rect = RECT::default();
        if unsafe { GetWindowRect(shwnd, &mut rect) }.is_ok() {
            let w = (rect.right - rect.left).max(1);
            let h = (rect.bottom - rect.top).max(1);
            let offset = (self.settings.taskbar_icon_offset * scale as f64).round() as i32;
            let custom_x = self.settings.taskbar_custom_x.map(|v| v.round() as i32);
            let desired = taskbar::compute_capsule_position(
                &geo,
                w,
                h,
                self.settings.resolved_taskbar_anchor(),
                custom_x,
                offset,
            );
            let secondary_mismatch = all_bars.len().saturating_sub(1) != self.secondary_surfaces.len();
            if self.last_taskbar_pos != Some(desired) || secondary_mismatch {
                self.set_taskbar_timer_fast();
                self.redraw_surface(self_ptr);
            } else {
                // 连续稳定无变化时自动降频至 1s 轻量检测（既确保同窗口网页全屏秒级隐藏，又保持 0% 闲置 CPU）
                self.taskbar_stable_ticks = self.taskbar_stable_ticks.saturating_add(1);
                if self.taskbar_stable_ticks >= 8 && !self.taskbar_timer_slow {
                    unsafe {
                        SetTimer(self.host_hwnd, TIMER_TASKBAR_ORDER, 1000, None);
                    }
                    self.taskbar_timer_slow = true;
                }
            }
        }
    }

    fn enforce_taskbar_zorder_now(&mut self) {
        let mode = self.settings.resolved_surface_mode();
        if self.settings.surface_hidden || mode == SurfaceMode::TrayOnly {
            return;
        }
        if mode != SurfaceMode::Taskbar {
            if let Some(shwnd) = self.surface_hwnd {
                let want_hide = self.settings.fullscreen_auto_hide && taskbar::is_fullscreen_busy();
                if want_hide != self.temp_hidden {
                    self.temp_hidden = want_hide;
                    unsafe {
                        let _ = ShowWindow(
                            shwnd,
                            if want_hide { SW_HIDE } else { SW_SHOWNOACTIVATE },
                        );
                    }
                }
            }
            return;
        }
        let all_bars = taskbar::query_all_taskbars(self.settings.resolved_taskbar_monitor_mode());
        if let (Some(shwnd), Some(geo)) = (self.surface_hwnd, all_bars.first()) {
            let want_hide = taskbar::is_taskbar_currently_slid_out(geo)
                || taskbar::is_taskbar_covered_by_fullscreen(geo.hwnd, shwnd);
            if want_hide != self.temp_hidden {
                self.temp_hidden = want_hide;
                unsafe {
                    let _ = ShowWindow(shwnd, if want_hide { SW_HIDE } else { SW_SHOWNOACTIVATE });
                }
            }
            if !want_hide {
                taskbar::ensure_taskbar_order(shwnd, geo.hwnd);
            }
        }
        for &(sec_sh, sec_bar) in &self.secondary_surfaces {
            let sec_hide = taskbar::is_taskbar_covered_by_fullscreen(sec_bar, sec_sh);
            unsafe {
                let _ = ShowWindow(sec_sh, if sec_hide { SW_HIDE } else { SW_SHOWNOACTIVATE });
            }
            if !sec_hide {
                taskbar::ensure_taskbar_order(sec_sh, sec_bar);
            }
        }
    }

    fn compute_window_position(
        &self,
        mode: SurfaceMode,
        w: i32,
        h: i32,
        scale: f32,
        taskbar_geo: Option<taskbar::TaskbarGeometry>,
    ) -> (i32, i32) {
        let work = self.primary_work_area();
        match mode {
            SurfaceMode::Taskbar => {
                if let Some(geo) = taskbar_geo.or_else(taskbar::query_taskbar) {
                    let offset = (self.settings.taskbar_icon_offset * scale as f64).round() as i32;
                    let custom_x = self.settings.taskbar_custom_x.map(|v| v.round() as i32);
                    return taskbar::compute_capsule_position(
                        &geo,
                        w,
                        h,
                        self.settings.resolved_taskbar_anchor(),
                        custom_x,
                        offset,
                    );
                }
                (work.right - w - 16, work.bottom - h - 8)
            }
            SurfaceMode::Dock => {
                let x = self
                    .settings
                    .dock_x
                    .filter(|v| v.is_finite())
                    .map(|v| v.round() as i32)
                    .unwrap_or(work.right - w - (18.0 * scale) as i32);
                let y = self
                    .settings
                    .dock_y
                    .filter(|v| v.is_finite())
                    .map(|v| v.round() as i32)
                    .unwrap_or(work.bottom - h - (18.0 * scale) as i32);
                (x, y)
            }
            SurfaceMode::Mini => {
                let x = self
                    .settings
                    .mini_x
                    .filter(|v| v.is_finite())
                    .map(|v| v.round() as i32)
                    .unwrap_or(work.right - w - (18.0 * scale) as i32);
                let y = self
                    .settings
                    .mini_y
                    .filter(|v| v.is_finite())
                    .map(|v| v.round() as i32)
                    .unwrap_or(work.bottom - h - (18.0 * scale) as i32);
                (x, y)
            }
            SurfaceMode::Edge => {
                let inset = (self.settings.edge_inset * scale as f64).round() as i32;
                let x = work.right - w - inset;
                let avail_h = (work.bottom - work.top - h).max(0);
                let y = work.top
                    + (avail_h as f64 * self.settings.edge_vertical_position.clamp(0.05, 0.95))
                        .round() as i32;
                (x, y)
            }
            SurfaceMode::TrayOnly => (0, 0),
        }
    }

    fn work_area_for(&self, hwnd: HWND) -> RECT {
        unsafe {
            let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(mon, &mut info).as_bool() {
                info.rcWork
            } else {
                RECT {
                    left: 0,
                    top: 0,
                    right: 1920,
                    bottom: 1040,
                }
            }
        }
    }

    fn primary_work_area(&self) -> RECT {
        self.work_area_for(self.host_hwnd)
    }

    fn show_context_menu(&mut self, self_ptr: *mut AppState, anchor_above_surface: bool) {
        if self.menu_open {
            return;
        }
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };
            let mode = self.settings.resolved_surface_mode();
            let add_item = |id: usize, text: &str, checked: bool| {
                let w = wide(text);
                let flags = MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED };
                let _ = AppendMenuW(menu, flags, id, PCWSTR(w.as_ptr()));
            };
            let add_info = |text: &str| {
                let w = wide(text);
                let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, PCWSTR(w.as_ptr()));
            };

            // 菜单顶部直接展示当前已识别无线外设状态摘要，点击胶囊一目了然
            let visible = self.visible_devices();
            if visible.is_empty() {
                add_info("未发现无线外设");
            } else {
                for dev in visible.iter().take(6) {
                    let suffix = if dev.charging {
                        " · 充电中"
                    } else if dev.stale {
                        " · 上次读数"
                    } else {
                        ""
                    };
                    let line = format!(
                        "{} · {}  {}{}",
                        dev.kind.label_zh(),
                        dev.display_name(),
                        dev.level_text(),
                        suffix
                    );
                    add_info(&line);
                }
            }
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

            add_item(CMD_OPEN_SETTINGS, "打开设置与设备管理…", false);
            add_item(CMD_REFRESH_NOW, "立即刷新外设电量", false);

            // 鼠标 DPI 快捷切档子菜单
            if let Ok(dpi_menu) = CreatePopupMenu() {
                for (id, label) in [
                    (CMD_DPI_400, "设为 400 DPI"),
                    (CMD_DPI_800, "设为 800 DPI"),
                    (CMD_DPI_1200, "设为 1200 DPI"),
                    (CMD_DPI_1600, "设为 1600 DPI"),
                    (CMD_DPI_2400, "设为 2400 DPI"),
                    (CMD_DPI_3200, "设为 3200 DPI"),
                ] {
                    let w = wide(label);
                    let _ = AppendMenuW(dpi_menu, MF_STRING, id, PCWSTR(w.as_ptr()));
                }
                let title = wide("鼠标 DPI 快捷切档");
                let _ = AppendMenuW(menu, MF_POPUP, dpi_menu.0 as usize, PCWSTR(title.as_ptr()));
            }

            // 音频快捷控制子菜单（纯 Win32 WASAPI）
            if let Ok(audio_menu) = CreatePopupMenu() {
                for (id, label) in [
                    (CMD_AUDIO_VOL_UP, "默认播放音量 +10%"),
                    (CMD_AUDIO_VOL_DOWN, "默认播放音量 -10%"),
                    (CMD_AUDIO_MUTE_OUT, "切换播放静音"),
                    (CMD_AUDIO_MUTE_MIC, "切换麦克风静音"),
                ] {
                    let w = wide(label);
                    let _ = AppendMenuW(audio_menu, MF_STRING, id, PCWSTR(w.as_ptr()));
                }
                let title = wide("耳机 / 音频快捷控制");
                let _ = AppendMenuW(menu, MF_POPUP, audio_menu.0 as usize, PCWSTR(title.as_ptr()));
            }
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

            add_item(CMD_MODE_TASKBAR, "显示：任务栏胶囊", mode == SurfaceMode::Taskbar);
            add_item(CMD_MODE_DOCK, "显示：主悬浮卡片", mode == SurfaceMode::Dock);
            add_item(CMD_MODE_MINI, "显示：迷你卡片", mode == SurfaceMode::Mini);
            add_item(CMD_MODE_EDGE, "显示：屏幕右侧边缘", mode == SurfaceMode::Edge);
            add_item(CMD_MODE_TRAY_ONLY, "显示：仅系统托盘", mode == SurfaceMode::TrayOnly);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

            let tb_style = self.settings.resolved_taskbar_style();
            add_item(
                CMD_STYLE_CAPSULE,
                "任务栏样式：现代胶囊（推荐）",
                tb_style == TaskbarStyle::Capsule,
            );
            add_item(
                CMD_STYLE_RING,
                "任务栏样式：环内数字",
                tb_style == TaskbarStyle::Ring,
            );
            add_item(
                CMD_STYLE_CARD,
                "任务栏样式：迷你卡片",
                tb_style == TaskbarStyle::Card,
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

            let tb_anchor = self.settings.resolved_taskbar_anchor();
            add_item(
                CMD_ANCHOR_LEFT,
                "任务栏位置：最左侧空位",
                tb_anchor == TaskbarAnchor::Left,
            );
            add_item(
                CMD_ANCHOR_ICONS_LEFT,
                "任务栏位置：应用图标左侧",
                tb_anchor == TaskbarAnchor::IconsLeft,
            );
            add_item(
                CMD_ANCHOR_ICONS_RIGHT,
                "任务栏位置：应用图标右侧",
                tb_anchor == TaskbarAnchor::IconsRight,
            );
            add_item(
                CMD_ANCHOR_TRAY,
                "任务栏位置：系统托盘左侧（按住胶囊可自由拖动）",
                tb_anchor == TaskbarAnchor::Tray,
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

            let op = self.settings.taskbar_bg_opacity;
            add_item(CMD_BG_OPACITY_0, "底板透明度：0%（无底板融入）", op <= 12);
            add_item(CMD_BG_OPACITY_25, "底板透明度：25%", (op as i32 - 25).abs() <= 12);
            add_item(CMD_BG_OPACITY_50, "底板透明度：50%", (op as i32 - 50).abs() <= 12);
            add_item(CMD_BG_OPACITY_75, "底板透明度：75%（默认）", (op as i32 - 75).abs() <= 12);
            add_item(CMD_BG_OPACITY_100, "底板透明度：100%（实心）", op >= 88);

            // 任务栏胶囊图文紧凑间距子菜单
            if let Ok(gap_menu) = CreatePopupMenu() {
                let cur_gap = self.settings.taskbar_item_gap;
                for (id, val, label) in [
                    (CMD_GAP_M6, -6i8, "-6（极紧凑）"),
                    (CMD_GAP_M4, -4, "-4（紧凑）"),
                    (CMD_GAP_M2, -2, "-2（微紧）"),
                    (CMD_GAP_0, 0, "0（默认）"),
                    (CMD_GAP_P2, 2, "+2（宽松）"),
                ] {
                    let w = wide(label);
                    let flags = MF_STRING | if cur_gap == val { MF_CHECKED } else { MF_UNCHECKED };
                    let _ = AppendMenuW(gap_menu, flags, id, PCWSTR(w.as_ptr()));
                }
                let title = wide("任务栏图文间距");
                let _ = AppendMenuW(menu, MF_POPUP, gap_menu.0 as usize, PCWSTR(title.as_ptr()));
            }

            // 多显示器任务栏显示策略子菜单
            if let Ok(mon_menu) = CreatePopupMenu() {
                let cur_mon = self.settings.resolved_taskbar_monitor_mode();
                for (id, mode_opt, label) in [
                    (CMD_MON_PRIMARY, TaskbarMonitorMode::Primary, "仅主显示器（默认）"),
                    (CMD_MON_ALL, TaskbarMonitorMode::All, "全部显示器（多屏同步）"),
                    (CMD_MON_SECONDARY, TaskbarMonitorMode::Secondary, "仅副显示器"),
                ] {
                    let w = wide(label);
                    let flags = MF_STRING | if cur_mon == mode_opt { MF_CHECKED } else { MF_UNCHECKED };
                    let _ = AppendMenuW(mon_menu, flags, id, PCWSTR(w.as_ptr()));
                }
                let title = wide("任务栏显示屏幕");
                let _ = AppendMenuW(menu, MF_POPUP, mon_menu.0 as usize, PCWSTR(title.as_ptr()));
            }
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

            let pal = self.palette();
            add_item(CMD_THEME_DUSK, "主题：暮色蓝紫", pal.id == "dusk");
            add_item(CMD_THEME_MINT, "主题：深色薄荷", pal.id == "mint");
            add_item(CMD_THEME_CLOUD, "主题：云雾浅色", pal.id == "cloud");
            add_item(CMD_THEME_FROST, "主题：冰雾磨砂", pal.id == "frost");

            // 自定义任务栏文字 / 低电 / 充电配色子菜单
            if let Ok(color_menu) = CreatePopupMenu() {
                let txt_c = self.settings.taskbar_text_color.as_str();
                let low_c = self.settings.low_battery_color.as_str();
                let chg_c = self.settings.charging_color.as_str();
                for (id, checked, label) in [
                    (CMD_COLOR_TXT_AUTO, txt_c.is_empty(), "任务栏文字：跟随系统（默认）"),
                    (CMD_COLOR_TXT_WHITE, txt_c.eq_ignore_ascii_case("#FFFFFF"), "任务栏文字：纯白 #FFFFFF"),
                    (CMD_COLOR_TXT_DARK, txt_c.eq_ignore_ascii_case("#181C24"), "任务栏文字：深炭 #181C24"),
                    (CMD_COLOR_TXT_MINT, txt_c.eq_ignore_ascii_case("#6EE7B7"), "任务栏文字：薄荷 #6EE7B7"),
                    (CMD_COLOR_TXT_AMBER, txt_c.eq_ignore_ascii_case("#FBBF24"), "任务栏文字：琥珀 #FBBF24"),
                ] {
                    let w = wide(label);
                    let flags = MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED };
                    let _ = AppendMenuW(color_menu, flags, id, PCWSTR(w.as_ptr()));
                }
                let _ = AppendMenuW(color_menu, MF_SEPARATOR, 0, None);
                for (id, checked, label) in [
                    (CMD_COLOR_LOW_DEFAULT, low_c.is_empty(), "低电告警色：跟随主题（默认）"),
                    (CMD_COLOR_LOW_ORANGE, low_c.eq_ignore_ascii_case("#FB923C"), "低电告警色：亮橙 #FB923C"),
                    (CMD_COLOR_LOW_PINK, low_c.eq_ignore_ascii_case("#F472B6"), "低电告警色：洋红 #F472B6"),
                ] {
                    let w = wide(label);
                    let flags = MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED };
                    let _ = AppendMenuW(color_menu, flags, id, PCWSTR(w.as_ptr()));
                }
                let _ = AppendMenuW(color_menu, MF_SEPARATOR, 0, None);
                for (id, checked, label) in [
                    (CMD_COLOR_CHG_DEFAULT, chg_c.is_empty(), "充电强调色：跟随主题（默认）"),
                    (CMD_COLOR_CHG_GREEN, chg_c.eq_ignore_ascii_case("#34D399"), "充电强调色：翡翠绿 #34D399"),
                    (CMD_COLOR_CHG_VIOLET, chg_c.eq_ignore_ascii_case("#A78BFA"), "充电强调色：紫罗兰 #A78BFA"),
                ] {
                    let w = wide(label);
                    let flags = MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED };
                    let _ = AppendMenuW(color_menu, flags, id, PCWSTR(w.as_ptr()));
                }
                let title = wide("配色微调（文字 / 告警色）");
                let _ = AppendMenuW(menu, MF_POPUP, color_menu.0 as usize, PCWSTR(title.as_ptr()));
            }
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

            add_item(CMD_TOGGLE_MULTI_TRAY, "多设备独立托盘图标", self.settings.multi_tray);
            add_item(
                CMD_TOGGLE_FULLSCREEN_HIDE,
                "全屏游戏/视频自动隐藏悬浮窗",
                self.settings.fullscreen_auto_hide,
            );
            add_item(
                CMD_TOGGLE_CLICK_THROUGH,
                "悬浮窗鼠标穿透（托盘右键恢复）",
                self.settings.click_through,
            );
            add_item(
                CMD_TOGGLE_SAFE_MODE,
                "安全模式（仅只读，不发厂商帧）",
                self.settings.safe_mode,
            );
            add_item(CMD_TOGGLE_AUTOSTART, "开机自启动", self.settings.auto_start);
            add_item(
                CMD_TOGGLE_AUTO_UPDATE,
                "启动时静默检查更新",
                self.settings.auto_update,
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            add_item(CMD_EXPORT_DIAG, "导出设备诊断报告…", false);
            add_item(CMD_CHECK_UPDATE, "检查更新（GitHub）…", false);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            add_item(CMD_EXIT, "退出 MouseDock", false);

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let (mx, my) = if anchor_above_surface {
                if let Some(shwnd) = self.surface_hwnd {
                    let mut r = RECT::default();
                    if GetWindowRect(shwnd, &mut r).is_ok() {
                        (r.left, (r.top - 4).max(0))
                    } else {
                        (pt.x, pt.y)
                    }
                } else {
                    (pt.x, pt.y)
                }
            } else {
                (pt.x, pt.y)
            };

            self.menu_open = true;
            if anchor_above_surface {
                self.anim_hover_t = 1.0;
                self.redraw_surface(self_ptr);
            }
            let _ = SetForegroundWindow(self.host_hwnd);
            let _ = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN,
                mx,
                my,
                0,
                self.host_hwnd,
                None,
            );
            let _ = DestroyMenu(menu);
            self.menu_open = false;
            self.last_menu_closed = Some(Instant::now());

            // 菜单关闭后同步检测鼠标是否仍在胶囊内，平滑回落高亮并确保 Z-order 稳定
            if anchor_above_surface {
                if let Some(shwnd) = self.surface_hwnd {
                    let mut cur = POINT::default();
                    let mut r = RECT::default();
                    let inside = GetCursorPos(&mut cur).is_ok()
                        && GetWindowRect(shwnd, &mut r).is_ok()
                        && cur.x >= r.left
                        && cur.x < r.right
                        && cur.y >= r.top
                        && cur.y < r.bottom;
                    self.taskbar_hovered = inside;
                    if !inside {
                        self.hovered_slot = None;
                    }
                } else {
                    self.taskbar_hovered = false;
                    self.hovered_slot = None;
                }
                self.ensure_anim_timer();
                self.enforce_taskbar_zorder_now();
            }
        }
    }

    fn apply_device_prefs_local(&mut self) {
        for dev in &mut self.devices {
            dev.hidden = self
                .settings
                .hidden_device_ids
                .iter()
                .any(|id| id.eq_ignore_ascii_case(&dev.id));
            dev.recognition_enabled = !self
                .settings
                .disabled_recognition_device_ids
                .iter()
                .any(|id| id.eq_ignore_ascii_case(&dev.id));
            if !self.settings.selected_device_ids.is_empty() {
                dev.selected = self
                    .settings
                    .selected_device_ids
                    .iter()
                    .any(|id| id.eq_ignore_ascii_case(&dev.id));
            } else {
                dev.selected = true;
            }
        }
        if !self.settings.selected_device_ids.is_empty()
            && !self.devices.is_empty()
            && self.devices.iter().all(|d| !d.selected)
        {
            for dev in &mut self.devices {
                dev.selected = true;
            }
        }
    }

    fn handle_flyout_action(&mut self, self_ptr: *mut AppState, code: usize) {
        use flyout_win::*;
        match code {
            FLY_ACT_REFRESH => self.request_scan(),
            FLY_ACT_SETTINGS => self.open_settings(),
            FLY_ACT_MORE_MENU => self.show_context_menu(self_ptr, true),
            FLY_ACT_STYLE_CAPSULE => self.handle_command(self_ptr, CMD_STYLE_CAPSULE),
            FLY_ACT_STYLE_RING => self.handle_command(self_ptr, CMD_STYLE_RING),
            FLY_ACT_STYLE_CARD => self.handle_command(self_ptr, CMD_STYLE_CARD),
            FLY_ACT_ANCHOR_LEFT => self.handle_command(self_ptr, CMD_ANCHOR_LEFT),
            FLY_ACT_ANCHOR_ICONS_LEFT => self.handle_command(self_ptr, CMD_ANCHOR_ICONS_LEFT),
            FLY_ACT_ANCHOR_ICONS_RIGHT => self.handle_command(self_ptr, CMD_ANCHOR_ICONS_RIGHT),
            FLY_ACT_ANCHOR_TRAY => self.handle_command(self_ptr, CMD_ANCHOR_TRAY),
            c if (FLY_ACT_BG_OPACITY_BASE..=FLY_ACT_BG_OPACITY_BASE + 100).contains(&c) => {
                self.settings.taskbar_bg_opacity = (c - FLY_ACT_BG_OPACITY_BASE) as u8;
                self.save_settings();
                self.redraw_surface(self_ptr);
            }
            FLY_ACT_THEME_DUSK => self.handle_command(self_ptr, CMD_THEME_DUSK),
            FLY_ACT_THEME_MINT => self.handle_command(self_ptr, CMD_THEME_MINT),
            FLY_ACT_THEME_CLOUD => self.handle_command(self_ptr, CMD_THEME_CLOUD),
            FLY_ACT_THEME_FROST => self.handle_command(self_ptr, CMD_THEME_FROST),
            FLY_ACT_SWITCH_DOCK => self.handle_command(self_ptr, CMD_MODE_DOCK),
            FLY_ACT_EXIT => self.handle_command(self_ptr, CMD_EXIT),
            FLY_ACT_DPI_800 => {
                self.last_dpi = Some(800);
                self.sync_flyout_window();
                self.handle_command(self_ptr, CMD_DPI_800);
            }
            FLY_ACT_DPI_1600 => {
                self.last_dpi = Some(1600);
                self.sync_flyout_window();
                self.handle_command(self_ptr, CMD_DPI_1600);
            }
            FLY_ACT_DPI_2400 => {
                self.last_dpi = Some(2400);
                self.sync_flyout_window();
                self.handle_command(self_ptr, CMD_DPI_2400);
            }
            FLY_ACT_DPI_3200 => {
                self.last_dpi = Some(3200);
                self.sync_flyout_window();
                self.handle_command(self_ptr, CMD_DPI_3200);
            }
            FLY_ACT_AUDIO_VOL_DOWN => {
                self.handle_command(self_ptr, CMD_AUDIO_VOL_DOWN);
                self.sync_flyout_window();
            }
            FLY_ACT_AUDIO_VOL_UP => {
                self.handle_command(self_ptr, CMD_AUDIO_VOL_UP);
                self.sync_flyout_window();
            }
            FLY_ACT_AUDIO_MUTE => {
                self.handle_command(self_ptr, CMD_AUDIO_MUTE_OUT);
                self.sync_flyout_window();
            }
            FLY_ACT_AUDIO_MIC_MUTE => {
                self.handle_command(self_ptr, CMD_AUDIO_MUTE_MIC);
                self.sync_flyout_window();
            }
            _ => {}
        }
    }

    fn handle_settings_action(&mut self, self_ptr: *mut AppState, action: usize, param: isize) {
        use settings_win::*;
        match action {
            ACT_MODE_TASKBAR => self.handle_command(self_ptr, CMD_MODE_TASKBAR),
            ACT_MODE_DOCK => self.handle_command(self_ptr, CMD_MODE_DOCK),
            ACT_MODE_MINI => self.handle_command(self_ptr, CMD_MODE_MINI),
            ACT_MODE_EDGE => self.handle_command(self_ptr, CMD_MODE_EDGE),
            ACT_MODE_TRAY => self.handle_command(self_ptr, CMD_MODE_TRAY_ONLY),
            ACT_TB_CAPSULE => self.handle_command(self_ptr, CMD_STYLE_CAPSULE),
            ACT_TB_RING => self.handle_command(self_ptr, CMD_STYLE_RING),
            ACT_TB_CARD => self.handle_command(self_ptr, CMD_STYLE_CARD),
            ACT_TB_ANCHOR_LEFT => self.handle_command(self_ptr, CMD_ANCHOR_LEFT),
            ACT_TB_ANCHOR_ICONS_LEFT => self.handle_command(self_ptr, CMD_ANCHOR_ICONS_LEFT),
            ACT_TB_ANCHOR_ICONS_RIGHT => self.handle_command(self_ptr, CMD_ANCHOR_ICONS_RIGHT),
            ACT_TB_ANCHOR_TRAY => self.handle_command(self_ptr, CMD_ANCHOR_TRAY),
            ACT_TB_BG_OPACITY => {
                self.settings.taskbar_bg_opacity = (param.clamp(0, 100)) as u8;
                self.save_settings();
                self.redraw_surface(self_ptr);
            }
            ACT_TOGGLE_CONT_RING => {
                self.settings.continuous_battery_ring = !self.settings.continuous_battery_ring;
                self.save_settings();
                self.redraw_surface(self_ptr);
            }
            ACT_THEME_DUSK => self.handle_command(self_ptr, CMD_THEME_DUSK),
            ACT_THEME_MINT => self.handle_command(self_ptr, CMD_THEME_MINT),
            ACT_THEME_CLOUD => self.handle_command(self_ptr, CMD_THEME_CLOUD),
            ACT_THEME_FROST => self.handle_command(self_ptr, CMD_THEME_FROST),
            ACT_LOW_0 | ACT_LOW_10 | ACT_LOW_20 | ACT_LOW_30 | ACT_LOW_40 => {
                self.settings.low_battery_warn = match action {
                    ACT_LOW_10 => 10,
                    ACT_LOW_20 => 20,
                    ACT_LOW_30 => 30,
                    ACT_LOW_40 => 40,
                    _ => 0,
                };
                self.save_settings();
                self.update_trays();
                self.redraw_surface(self_ptr);
            }
            ACT_TOGGLE_MULTI_TRAY => self.handle_command(self_ptr, CMD_TOGGLE_MULTI_TRAY),
            ACT_TOGGLE_CHARGE_NOTIFY => {
                self.settings.notify_charge_completed = !self.settings.notify_charge_completed;
                self.save_settings();
            }
            ACT_TOGGLE_TOPMOST => {
                self.settings.always_on_top = !self.settings.always_on_top;
                self.save_settings();
                self.redraw_surface(self_ptr);
            }
            ACT_TOGGLE_SAFE_MODE => self.handle_command(self_ptr, CMD_TOGGLE_SAFE_MODE),
            ACT_TOGGLE_AUTOSTART => self.handle_command(self_ptr, CMD_TOGGLE_AUTOSTART),
            ACT_REFRESH_DEVICES => self.request_scan(),
            ACT_EXPORT_DIAG => self.handle_command(self_ptr, CMD_EXPORT_DIAG),
            ACT_CHECK_UPDATE => self.handle_command(self_ptr, CMD_CHECK_UPDATE),
            ACT_RESET_DEVICE_FILTERS => {
                self.settings.hidden_device_ids.clear();
                self.settings.disabled_recognition_device_ids.clear();
                self.settings.selected_device_ids.clear();
                self.apply_device_prefs_local();
                self.save_settings();
                self.update_trays();
                self.redraw_surface(self_ptr);
                self.request_scan();
            }
            ACT_DEVICE_TOGGLE_VISIBLE => {
                let idx = param as usize;
                if let Some(dev) = self.devices.get(idx) {
                    let id = dev.id.clone();
                    if let Some(pos) = self
                        .settings
                        .hidden_device_ids
                        .iter()
                        .position(|x| x.eq_ignore_ascii_case(&id))
                    {
                        self.settings.hidden_device_ids.remove(pos);
                    } else {
                        self.settings.hidden_device_ids.push(id);
                    }
                    self.apply_device_prefs_local();
                    self.save_settings();
                    self.update_trays();
                    self.redraw_surface(self_ptr);
                }
            }
            ACT_DEVICE_TOGGLE_RECOG => {
                let idx = param as usize;
                if let Some(dev) = self.devices.get(idx) {
                    let id = dev.id.clone();
                    if let Some(pos) = self
                        .settings
                        .disabled_recognition_device_ids
                        .iter()
                        .position(|x| x.eq_ignore_ascii_case(&id))
                    {
                        self.settings.disabled_recognition_device_ids.remove(pos);
                    } else {
                        self.settings.disabled_recognition_device_ids.push(id);
                    }
                    self.apply_device_prefs_local();
                    self.save_settings();
                    self.update_trays();
                    self.redraw_surface(self_ptr);
                    self.request_scan();
                }
            }
            ACT_DEVICE_RENAME => {
                let idx = param as usize;
                if let Some(dev) = self.devices.get(idx).cloned() {
                    let owner = self.settings_hwnd.unwrap_or(self.host_hwnd);
                    if let Some(new_name) =
                        settings_win::prompt_rename_dialog(owner, &dev.name, &dev.custom_name)
                    {
                        if new_name.is_empty() || new_name == dev.name {
                            self.settings.device_names.remove(&dev.id);
                        } else {
                            self.settings.device_names.insert(dev.id.clone(), new_name);
                        }
                        self.apply_device_prefs_local();
                        self.save_settings();
                        self.update_trays();
                        self.redraw_surface(self_ptr);
                        self.sync_settings_window();
                        self.sync_flyout_window();
                    }
                }
            }
            _ => {}
        }
    }

    fn handle_command(&mut self, self_ptr: *mut AppState, cmd: usize) {
        match cmd {
            CMD_OPEN_SETTINGS => self.open_settings(),
            CMD_MODE_TASKBAR => {
                self.settings.set_surface_mode(SurfaceMode::Taskbar);
                self.settings.surface_hidden = false;
                self.save_settings();
                self.redraw_surface(self_ptr);
            }
            CMD_MODE_DOCK => {
                self.settings.set_surface_mode(SurfaceMode::Dock);
                self.settings.surface_hidden = false;
                self.save_settings();
                self.redraw_surface(self_ptr);
            }
            CMD_MODE_MINI => {
                self.settings.set_surface_mode(SurfaceMode::Mini);
                self.settings.surface_hidden = false;
                self.save_settings();
                self.redraw_surface(self_ptr);
            }
            CMD_MODE_EDGE => {
                self.settings.set_surface_mode(SurfaceMode::Edge);
                self.settings.surface_hidden = false;
                self.save_settings();
                self.redraw_surface(self_ptr);
            }
            CMD_MODE_TRAY_ONLY => {
                self.settings.set_surface_mode(SurfaceMode::TrayOnly);
                self.save_settings();
                self.redraw_surface(self_ptr);
            }
            CMD_STYLE_CAPSULE => {
                self.settings.set_taskbar_style(TaskbarStyle::Capsule);
                self.save_settings();
                self.redraw_surface(self_ptr);
            }
            CMD_STYLE_RING => {
                self.settings.set_taskbar_style(TaskbarStyle::Ring);
                self.save_settings();
                self.redraw_surface(self_ptr);
            }
            CMD_STYLE_CARD => {
                self.settings.set_taskbar_style(TaskbarStyle::Card);
                self.save_settings();
                self.redraw_surface(self_ptr);
            }
            CMD_ANCHOR_LEFT => {
                self.settings.set_taskbar_anchor(TaskbarAnchor::Left);
                self.settings.taskbar_custom_x = None;
                self.settings.taskbar_icon_offset = 0.0;
                self.save_settings();
                self.redraw_surface(self_ptr);
            }
            CMD_ANCHOR_ICONS_LEFT => {
                self.settings.set_taskbar_anchor(TaskbarAnchor::IconsLeft);
                self.settings.taskbar_custom_x = None;
                self.settings.taskbar_icon_offset = 0.0;
                self.save_settings();
                self.redraw_surface(self_ptr);
            }
            CMD_ANCHOR_ICONS_RIGHT => {
                self.settings.set_taskbar_anchor(TaskbarAnchor::IconsRight);
                self.settings.taskbar_custom_x = None;
                self.settings.taskbar_icon_offset = 0.0;
                self.save_settings();
                self.redraw_surface(self_ptr);
            }
            CMD_ANCHOR_TRAY => {
                self.settings.set_taskbar_anchor(TaskbarAnchor::Tray);
                self.settings.taskbar_custom_x = None;
                self.settings.taskbar_icon_offset = 0.0;
                self.save_settings();
                self.redraw_surface(self_ptr);
            }
            CMD_BG_OPACITY_0 | CMD_BG_OPACITY_25 | CMD_BG_OPACITY_50 | CMD_BG_OPACITY_75
            | CMD_BG_OPACITY_100 => {
                self.settings.taskbar_bg_opacity = match cmd {
                    CMD_BG_OPACITY_0 => 0,
                    CMD_BG_OPACITY_25 => 25,
                    CMD_BG_OPACITY_50 => 50,
                    CMD_BG_OPACITY_75 => 75,
                    _ => 100,
                };
                self.save_settings();
                self.redraw_surface(self_ptr);
            }
            CMD_GAP_M6 | CMD_GAP_M4 | CMD_GAP_M2 | CMD_GAP_0 | CMD_GAP_P2 => {
                self.settings.taskbar_item_gap = match cmd {
                    CMD_GAP_M6 => -6,
                    CMD_GAP_M4 => -4,
                    CMD_GAP_M2 => -2,
                    CMD_GAP_P2 => 2,
                    _ => 0,
                };
                self.save_settings();
                self.redraw_surface(self_ptr);
            }
            CMD_MON_PRIMARY | CMD_MON_ALL | CMD_MON_SECONDARY => {
                let target_mode = match cmd {
                    CMD_MON_ALL => TaskbarMonitorMode::All,
                    CMD_MON_SECONDARY => TaskbarMonitorMode::Secondary,
                    _ => TaskbarMonitorMode::Primary,
                };
                self.settings.set_taskbar_monitor_mode(target_mode);
                self.destroy_surface();
                self.save_settings();
                self.redraw_surface(self_ptr);
            }
            CMD_COLOR_TXT_AUTO | CMD_COLOR_TXT_WHITE | CMD_COLOR_TXT_DARK | CMD_COLOR_TXT_MINT
            | CMD_COLOR_TXT_AMBER => {
                self.settings.taskbar_text_color = match cmd {
                    CMD_COLOR_TXT_WHITE => "#FFFFFF".into(),
                    CMD_COLOR_TXT_DARK => "#181C24".into(),
                    CMD_COLOR_TXT_MINT => "#6EE7B7".into(),
                    CMD_COLOR_TXT_AMBER => "#FBBF24".into(),
                    _ => String::new(),
                };
                self.save_settings();
                self.redraw_surface(self_ptr);
            }
            CMD_COLOR_LOW_DEFAULT | CMD_COLOR_LOW_ORANGE | CMD_COLOR_LOW_PINK => {
                self.settings.low_battery_color = match cmd {
                    CMD_COLOR_LOW_ORANGE => "#FB923C".into(),
                    CMD_COLOR_LOW_PINK => "#F472B6".into(),
                    _ => String::new(),
                };
                self.save_settings();
                self.update_trays();
                self.redraw_surface(self_ptr);
            }
            CMD_COLOR_CHG_DEFAULT | CMD_COLOR_CHG_GREEN | CMD_COLOR_CHG_VIOLET => {
                self.settings.charging_color = match cmd {
                    CMD_COLOR_CHG_GREEN => "#34D399".into(),
                    CMD_COLOR_CHG_VIOLET => "#A78BFA".into(),
                    _ => String::new(),
                };
                self.save_settings();
                self.update_trays();
                self.redraw_surface(self_ptr);
            }
            CMD_TOGGLE_FULLSCREEN_HIDE => {
                self.settings.fullscreen_auto_hide = !self.settings.fullscreen_auto_hide;
                self.temp_hidden = false;
                self.save_settings();
                self.redraw_surface(self_ptr);
            }
            CMD_TOGGLE_CLICK_THROUGH => {
                self.settings.click_through = !self.settings.click_through;
                self.save_settings();
                self.redraw_surface(self_ptr);
            }
            CMD_TOGGLE_AUTO_UPDATE => {
                self.settings.auto_update = !self.settings.auto_update;
                self.save_settings();
            }
            CMD_THEME_DUSK => {
                self.settings.theme_id = "dusk".into();
                self.save_settings();
                self.update_trays();
                self.redraw_surface(self_ptr);
            }
            CMD_THEME_MINT => {
                self.settings.theme_id = "mint".into();
                self.save_settings();
                self.update_trays();
                self.redraw_surface(self_ptr);
            }
            CMD_THEME_CLOUD => {
                self.settings.theme_id = "cloud".into();
                self.save_settings();
                self.update_trays();
                self.redraw_surface(self_ptr);
            }
            CMD_THEME_FROST => {
                self.settings.theme_id = "frost".into();
                self.save_settings();
                self.update_trays();
                self.redraw_surface(self_ptr);
            }
            CMD_REFRESH_NOW => self.request_scan(),
            CMD_TOGGLE_MULTI_TRAY => {
                self.settings.multi_tray = !self.settings.multi_tray;
                self.save_settings();
                self.update_trays();
            }
            CMD_TOGGLE_SAFE_MODE => {
                self.settings.safe_mode = !self.settings.safe_mode;
                self.save_settings();
                self.request_scan();
            }
            CMD_TOGGLE_AUTOSTART => {
                self.settings.auto_start = !self.settings.auto_start;
                let enabled = self.settings.auto_start;
                let test_profile = self.store.is_test_profile();
                thread::spawn(move || {
                    mousedock_hal::autostart::sync(enabled, test_profile);
                });
                self.save_settings();
            }
            CMD_DPI_400 | CMD_DPI_800 | CMD_DPI_1200 | CMD_DPI_1600 | CMD_DPI_2400
            | CMD_DPI_3200 => {
                let target = match cmd {
                    CMD_DPI_400 => 400u16,
                    CMD_DPI_800 => 800,
                    CMD_DPI_1200 => 1200,
                    CMD_DPI_1600 => 1600,
                    CMD_DPI_2400 => 2400,
                    _ => 3200,
                };
                let host_raw = self.host_hwnd.0 as isize;
                thread::spawn(move || {
                    let payload = match mousedock_hal::dpi::set_mouse_dpi(None, None, target) {
                        Ok((name, actual)) => BgToastPayload {
                            title: "鼠标 DPI 已切换".into(),
                            body: format!("{name} 已设为 {actual} DPI"),
                            warning: false,
                            open_url: None,
                        },
                        Err(err) => BgToastPayload {
                            title: "DPI 切换未生效".into(),
                            body: err,
                            warning: true,
                            open_url: None,
                        },
                    };
                    let boxed = Box::into_raw(Box::new(payload));
                    unsafe {
                        let _ = PostMessageW(
                            HWND(host_raw as *mut _),
                            WM_BG_TOAST,
                            WPARAM(0),
                            LPARAM(boxed as isize),
                        );
                    }
                });
            }
            CMD_AUDIO_VOL_UP | CMD_AUDIO_VOL_DOWN => {
                let delta: i16 = if cmd == CMD_AUDIO_VOL_UP { 10 } else { -10 };
                let eps = mousedock_hal::audio::enumerate_audio_endpoints();
                let cur = eps
                    .iter()
                    .find(|e| !e.is_capture && e.is_default)
                    .and_then(|e| e.volume)
                    .unwrap_or(50) as i16;
                let next = (cur + delta).clamp(0, 100) as u8;
                match mousedock_hal::audio::set_endpoint_volume(None, next) {
                    Ok((name, actual)) => {
                        self.send_balloon("音量已调节", &format!("{name}: {actual}%"), false);
                    }
                    Err(err) => self.send_balloon("音量调节失败", &err, true),
                }
            }
            CMD_AUDIO_MUTE_OUT | CMD_AUDIO_MUTE_MIC => {
                let capture = cmd == CMD_AUDIO_MUTE_MIC;
                match mousedock_hal::audio::toggle_endpoint_mute(None, capture) {
                    Ok((name, muted)) => {
                        let kind = if capture { "麦克风" } else { "播放设备" };
                        let st = if muted { "已静音" } else { "已取消静音" };
                        self.send_balloon("音频状态已切换", &format!("{kind} ({name}) {st}"), false);
                    }
                    Err(err) => self.send_balloon("音频控制失败", &err, true),
                }
            }
            CMD_EXPORT_DIAG => {
                let settings = self.settings.clone();
                let dir = self.store.dir().to_path_buf();
                let host_raw = self.host_hwnd.0 as isize;
                self.save_status = "正在导出设备诊断报告…".into();
                self.sync_settings_window();
                thread::spawn(move || {
                    let report = mousedock_hal::probe::build_diagnostic_report_json(&settings);
                    let path = dir.join("mousedock-diagnostics.json");
                    let _ = std::fs::create_dir_all(&dir);
                    let payload = match std::fs::write(&path, report) {
                        Ok(()) => BgToastPayload {
                            title: "诊断报告已导出".into(),
                            body: format!("已保存至 {}", path.display()),
                            warning: false,
                            open_url: None,
                        },
                        Err(e) => BgToastPayload {
                            title: "导出诊断失败".into(),
                            body: format!("写入失败: {e}"),
                            warning: true,
                            open_url: None,
                        },
                    };
                    let boxed = Box::into_raw(Box::new(payload));
                    unsafe {
                        let _ = PostMessageW(
                            HWND(host_raw as *mut _),
                            WM_BG_TOAST,
                            WPARAM(0),
                            LPARAM(boxed as isize),
                        );
                    }
                });
            }
            CMD_CHECK_UPDATE => {
                let host_raw = self.host_hwnd.0 as isize;
                self.save_status = "正在检查 GitHub 最新版本…".into();
                self.sync_settings_window();
                thread::spawn(move || {
                    match mousedock_hal::updater::check_latest_release(env!("CARGO_PKG_VERSION")) {
                        Ok(res) if res.has_update => {
                            let boxed = Box::into_raw(Box::new(res));
                            unsafe {
                                let _ = PostMessageW(
                                    HWND(host_raw as *mut _),
                                    WM_UPDATE_PROMPT,
                                    WPARAM(0),
                                    LPARAM(boxed as isize),
                                );
                            }
                        }
                        Ok(res) => {
                            let payload = BgToastPayload {
                                title: "已是最新版本".into(),
                                body: format!(
                                    "当前 v{} 已与远端 {} 一致。",
                                    res.current_version, res.latest_tag
                                ),
                                warning: false,
                                open_url: None,
                            };
                            let boxed = Box::into_raw(Box::new(payload));
                            unsafe {
                                let _ = PostMessageW(
                                    HWND(host_raw as *mut _),
                                    WM_BG_TOAST,
                                    WPARAM(0),
                                    LPARAM(boxed as isize),
                                );
                            }
                        }
                        Err(err) => {
                            let payload = BgToastPayload {
                                title: "检查更新失败".into(),
                                body: err,
                                warning: true,
                                open_url: None,
                            };
                            let boxed = Box::into_raw(Box::new(payload));
                            unsafe {
                                let _ = PostMessageW(
                                    HWND(host_raw as *mut _),
                                    WM_BG_TOAST,
                                    WPARAM(0),
                                    LPARAM(boxed as isize),
                                );
                            }
                        }
                    }
                });
            }
            CMD_EXIT => {
                self.destroy_surface();
                unsafe {
                    if let Some(fhwnd) = self.flyout_hwnd.take() {
                        let _ = DestroyWindow(fhwnd);
                    }
                    if let Some(shwnd) = self.settings_hwnd.take() {
                        let _ = DestroyWindow(shwnd);
                    }
                    let _ = DestroyWindow(self.host_hwnd);
                }
            }
            _ => {}
        }
    }

    fn persist_dragged_position(&mut self) {
        let Some(shwnd) = self.surface_hwnd else {
            return;
        };
        let mut rect = RECT::default();
        if unsafe { GetWindowRect(shwnd, &mut rect) }.is_err() {
            return;
        }
        match self.settings.resolved_surface_mode() {
            SurfaceMode::Dock => {
                self.settings.dock_x = Some(rect.left as f64);
                self.settings.dock_y = Some(rect.top as f64);
                self.save_settings();
            }
            SurfaceMode::Mini => {
                self.settings.mini_x = Some(rect.left as f64);
                self.settings.mini_y = Some(rect.top as f64);
                self.save_settings();
            }
            _ => {}
        }
    }

    fn cleanup(&mut self) {
        GLOBAL_HOST_HWND.store(0, Ordering::SeqCst);
        {
            let mut g = self.trigger.lock.lock().unwrap();
            g.1 = true;
            self.trigger.cv.notify_one();
        }
        for hook in self.win_event_hooks.drain(..) {
            unsafe {
                let _ = UnhookWinEvent(hook);
            }
        }
        self.destroy_surface();
        unsafe {
            if let Some(fhwnd) = self.flyout_hwnd.take() {
                let _ = DestroyWindow(fhwnd);
            }
            if let Some(shwnd) = self.settings_hwnd.take() {
                let _ = DestroyWindow(shwnd);
            }
            if let Some(dn) = self.dev_notify.take() {
                let _ = UnregisterDeviceNotification(dn);
            }
        }
        self.remove_all_trays();
    }
}

pub fn run(store: SettingsStore) -> Result<(), String> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let (settings, _) = store.load();
    if settings.auto_start && !store.is_test_profile() {
        thread::spawn(|| {
            mousedock_hal::autostart::sync(true, false);
        });
    }

    let renderer = SoftwareRenderer::new().map_err(|e| format!("初始化 Direct2D 失败: {e}"))?;
    let hinstance = unsafe { GetModuleHandleW(None).map_err(|e| e.to_string())? };

    let host_cls = wide(HOST_CLASS);
    let host_wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(host_wnd_proc),
        hInstance: hinstance.into(),
        lpszClassName: PCWSTR(host_cls.as_ptr()),
        ..Default::default()
    };
    let surf_cls = wide(SURFACE_CLASS);
    let surf_wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_DBLCLKS,
        lpfnWndProc: Some(surface_wnd_proc),
        hInstance: hinstance.into(),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        lpszClassName: PCWSTR(surf_cls.as_ptr()),
        ..Default::default()
    };
    unsafe {
        RegisterClassExW(&host_wc);
        RegisterClassExW(&surf_wc);
    }

    let title = wide("MouseDockHost");
    let host_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            PCWSTR(host_cls.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            hinstance,
            None,
        )
        .map_err(|e| format!("创建控制窗口失败: {e}"))?
    };

    disable_ime(host_hwnd);

    let taskbar_created_msg =
        unsafe { RegisterWindowMessageW(PCWSTR(wide("TaskbarCreated").as_ptr())) };

    let dev_notify = unsafe {
        let filter = DEV_BROADCAST_DEVICEINTERFACE_W {
            dbcc_size: std::mem::size_of::<DEV_BROADCAST_DEVICEINTERFACE_W>() as u32,
            dbcc_devicetype: DBT_DEVTYP_DEVICEINTERFACE.0,
            dbcc_classguid: GUID_DEVINTERFACE_HID,
            ..Default::default()
        };
        RegisterDeviceNotificationW(
            host_hwnd,
            &filter as *const _ as *const _,
            DEVICE_NOTIFY_WINDOW_HANDLE,
        )
        .ok()
    };

    let shared_devices = Arc::new(SharedDevices {
        devices: Mutex::new(Vec::new()),
    });
    let trigger = Arc::new(ScanTrigger {
        lock: Mutex::new((true, false, settings.clone())),
        cv: Condvar::new(),
    });
    let cache_dir = store.dir().to_path_buf();

    let mut win_event_hooks = Vec::new();
    unsafe {
        GLOBAL_HOST_HWND.store(host_hwnd.0 as isize, Ordering::SeqCst);
        for &(ev_min, ev_max) in &[
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_CAPTUREEND, EVENT_SYSTEM_CAPTUREEND),
            (EVENT_OBJECT_REORDER, EVENT_OBJECT_REORDER),
        ] {
            let h = SetWinEventHook(
                ev_min,
                ev_max,
                None,
                Some(win_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            );
            if !h.is_invalid() {
                win_event_hooks.push(h);
            }
        }
    }

    let state = Box::new(AppState {
        hinstance,
        store,
        settings,
        renderer: Some(renderer),
        host_hwnd,
        surface_hwnd: None,
        secondary_surfaces: Vec::new(),
        surface_is_taskbar_child: false,
        surface_taskbar_parent: None,
        attach_denied_bar: None,
        temp_hidden: false,
        taskbar_stable_ticks: 0,
        taskbar_timer_slow: false,
        last_dpi: None,
        win_event_hooks,
        settings_hwnd: None,
        flyout_hwnd: None,
        last_flyout_closed: None,
        save_status: String::new(),
        tray_slots: Vec::new(),
        dev_notify,
        taskbar_created_msg,
        devices: Vec::new(),
        shared_devices: Arc::clone(&shared_devices),
        trigger: Arc::clone(&trigger),
        low_notified: HashSet::new(),
        prev_charging: HashMap::new(),
        full_notified: HashSet::new(),
        surface_width: 0,
        last_taskbar_pos: None,
        taskbar_hovered: false,
        taskbar_pressed: false,
        tb_dragging: false,
        tb_drag_start_cursor_x: 0,
        tb_drag_start_win_x: 0,
        hovered_slot: None,
        tracking_mouse_leave: false,
        menu_open: false,
        last_menu_closed: None,
        anim_hover_t: 0.0,
        anim_press_t: 0.0,
        anim_slot_pos: 0.0,
        anim_slot_alpha: 0.0,
        anim_appear_t: 0.0,
        anim_charge_phase: 0.0,
        anim_last_tick: Instant::now(),
        anim_timer_running: false,
    });

    let state_ptr = Box::into_raw(state);
    unsafe {
        SetWindowLongPtrW(host_hwnd, GWLP_USERDATA, state_ptr as isize);
        (*state_ptr).update_trays();
        (*state_ptr).redraw_surface(state_ptr);
        SetTimer(host_hwnd, TIMER_TASKBAR_ORDER, 400, None);
        if (*state_ptr).settings.auto_update {
            SetTimer(host_hwnd, TIMER_AUTO_UPDATE, 8_000, None);
        }
    }

    let host_raw = host_hwnd.0 as isize;
    thread::spawn(move || {
        let mut cache = BatteryCache::load_from_dir(&cache_dir);
        loop {
            let settings_snap = {
                let mut guard = trigger.lock.lock().unwrap();
                if guard.1 {
                    break;
                }
                if !guard.0 {
                    let wait_secs = guard.2.normalized_refresh_seconds();
                    let (g, _) = trigger
                        .cv
                        .wait_timeout(guard, Duration::from_secs(wait_secs))
                        .unwrap();
                    guard = g;
                    if guard.1 {
                        break;
                    }
                }
                guard.0 = false;
                guard.2.clone()
            };

            let scanned =
                mousedock_hal::scan_all_devices_with_cache(&settings_snap, Some(&mut cache));
            {
                let mut dst = shared_devices.devices.lock().unwrap();
                *dst = scanned;
            }
            unsafe {
                let _ = PostMessageW(
                    HWND(host_raw as *mut _),
                    WM_SCAN_DONE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    });

    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let boxed = Box::from_raw(state_ptr);
        drop(boxed);
    }
    Ok(())
}

/// 隐藏控制窗消息过程：处理托盘、热插拔、休眠、Explorer 重启、菜单命令与设置窗回调。
unsafe extern "system" fn host_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if let Some(state) = ptr.as_mut() {
        if state.taskbar_created_msg != 0 && msg == state.taskbar_created_msg {
            state.attach_denied_bar = None;
            state.destroy_surface();
            state.remove_all_trays();
            state.update_trays();
            state.redraw_surface(ptr);
            return LRESULT(0);
        }
        match msg {
            WM_TASKBAR_ZORDER => {
                state.enforce_taskbar_zorder_now();
                return LRESULT(0);
            }
            WM_SCAN_DONE => {
                if let Ok(list) = state.shared_devices.devices.lock() {
                    state.devices = list.clone();
                }
                state.evaluate_notifications();
                state.update_trays();
                state.redraw_surface(ptr);
                state.sync_settings_window();
                state.sync_flyout_window();
                if state.has_charging_visible_device() {
                    state.ensure_anim_timer();
                }
                state.schedule_idle_trim();
                return LRESULT(0);
            }
            WM_FLYOUT_CLOSED => {
                state.flyout_hwnd = None;
                state.last_flyout_closed = Some(Instant::now());
                state.ensure_anim_timer();
                state.enforce_taskbar_zorder_now();
                state.schedule_idle_trim();
                return LRESULT(0);
            }
            WM_FLYOUT_ACTION => {
                state.handle_flyout_action(ptr, wparam.0);
                return LRESULT(0);
            }
            WM_SETTINGS_CLOSED => {
                state.settings_hwnd = None;
                state.schedule_idle_trim();
                return LRESULT(0);
            }
            WM_SETTINGS_CMD => {
                state.handle_settings_action(ptr, wparam.0, lparam.0);
                return LRESULT(0);
            }
            WM_BG_TOAST => {
                let raw_ptr = lparam.0 as *mut BgToastPayload;
                if !raw_ptr.is_null() {
                    let payload = Box::from_raw(raw_ptr);
                    state.save_status = format!("{}：{}", payload.title, payload.body.lines().next().unwrap_or(""));
                    state.sync_settings_window();
                    if let Some(url) = payload.open_url {
                        let t = wide(&payload.title);
                        let b = wide(&payload.body);
                        let ans = MessageBoxW(
                            state.settings_hwnd.unwrap_or(state.host_hwnd),
                            PCWSTR(b.as_ptr()),
                            PCWSTR(t.as_ptr()),
                            MB_YESNO | MB_ICONINFORMATION,
                        );
                        if ans == IDYES {
                            let op = wide("open");
                            let u = wide(&url);
                            let _ = ShellExecuteW(
                                None,
                                PCWSTR(op.as_ptr()),
                                PCWSTR(u.as_ptr()),
                                PCWSTR::null(),
                                PCWSTR::null(),
                                SW_SHOWNORMAL,
                            );
                        }
                    } else {
                        state.send_balloon(&payload.title, &payload.body, payload.warning);
                    }
                }
                return LRESULT(0);
            }
            WM_TRAY_ICON => {
                let ev = (lparam.0 & 0xFFFF) as u32;
                if ev == WM_RBUTTONUP {
                    state.show_context_menu(ptr, false);
                } else if ev == WM_LBUTTONDBLCLK {
                    state.open_settings();
                } else if ev == WM_LBUTTONDOWN {
                    let mode = state.settings.resolved_surface_mode();
                    if matches!(mode, SurfaceMode::Dock | SurfaceMode::Mini) {
                        state.settings.surface_hidden = !state.settings.surface_hidden;
                        state.save_settings();
                        state.redraw_surface(ptr);
                    } else if mode != SurfaceMode::TrayOnly {
                        state.settings.surface_hidden = false;
                        state.redraw_surface(ptr);
                    }
                }
                return LRESULT(0);
            }
            WM_COMMAND => {
                state.handle_command(ptr, wparam.0 & 0xFFFF);
                return LRESULT(0);
            }
            WM_DEVICECHANGE => {
                let code = wparam.0 as u32;
                if code == DBT_DEVICEARRIVAL
                    || code == DBT_DEVICEREMOVECOMPLETE
                    || code == DBT_DEVNODES_CHANGED
                {
                    state.request_scan();
                }
                return LRESULT(0);
            }
            WM_POWERBROADCAST => {
                let code = wparam.0 as u32;
                if code == PBT_APMRESUMEAUTOMATIC || code == PBT_APMRESUMESUSPEND {
                    state.request_scan();
                }
                return LRESULT(0);
            }
            WM_TIMER if wparam.0 == TIMER_TASKBAR_ORDER => {
                state.maintain_taskbar_attachment(ptr);
                return LRESULT(0);
            }
            WM_TIMER if wparam.0 == TIMER_CAPSULE_ANIM => {
                state.step_capsule_animation(ptr);
                return LRESULT(0);
            }
            WM_UPDATE_PROMPT => {
                let raw_ptr = lparam.0 as *mut mousedock_hal::updater::UpdateCheckResult;
                if !raw_ptr.is_null() {
                    let res = *Box::from_raw(raw_ptr);
                    state.save_status = format!("发现新版本 {}", res.latest_tag);
                    state.sync_settings_window();
                    let can_auto = res.download_url.is_some();
                    let title = wide(&format!("发现新版本 {}", res.latest_tag));
                    let body_txt = if can_auto {
                        format!(
                            "当前版本：v{}\n最新版本：{}\n\n是否立即下载（含 SHA-256 完整性校验）并自动替换重启？",
                            res.current_version, res.latest_tag
                        )
                    } else {
                        format!(
                            "当前版本：v{}\n最新版本：{}\n\n是否立即打开 GitHub 发布页下载？",
                            res.current_version, res.latest_tag
                        )
                    };
                    let body = wide(&body_txt);
                    let ans = MessageBoxW(
                        state.settings_hwnd.unwrap_or(state.host_hwnd),
                        PCWSTR(body.as_ptr()),
                        PCWSTR(title.as_ptr()),
                        MB_YESNO | MB_ICONINFORMATION,
                    );
                    if ans == IDYES {
                        if can_auto {
                            let host_raw = state.host_hwnd.0 as isize;
                            state.save_status = "正在下载并校验更新包…".into();
                            state.sync_settings_window();
                            state.send_balloon(
                                "正在下载更新",
                                &format!("正在下载并校验 {}，完成后将自动重启。", res.latest_tag),
                                false,
                            );
                            thread::spawn(move || {
                                match mousedock_hal::updater::download_and_stage_update(&res)
                                    .and_then(|staged| {
                                        mousedock_hal::updater::launch_self_replace(&staged)
                                    }) {
                                    Ok(()) => unsafe {
                                        let _ = PostMessageW(
                                            HWND(host_raw as *mut _),
                                            WM_SELF_UPDATE_EXIT,
                                            WPARAM(0),
                                            LPARAM(0),
                                        );
                                    },
                                    Err(err) => {
                                        let payload = BgToastPayload {
                                            title: "自动更新失败".into(),
                                            body: err,
                                            warning: true,
                                            open_url: Some(res.release_url),
                                        };
                                        let boxed = Box::into_raw(Box::new(payload));
                                        unsafe {
                                            let _ = PostMessageW(
                                                HWND(host_raw as *mut _),
                                                WM_BG_TOAST,
                                                WPARAM(0),
                                                LPARAM(boxed as isize),
                                            );
                                        }
                                    }
                                }
                            });
                        } else {
                            let op = wide("open");
                            let u = wide(&res.release_url);
                            let _ = ShellExecuteW(
                                None,
                                PCWSTR(op.as_ptr()),
                                PCWSTR(u.as_ptr()),
                                PCWSTR::null(),
                                PCWSTR::null(),
                                SW_SHOWNORMAL,
                            );
                        }
                    }
                }
                return LRESULT(0);
            }
            WM_SELF_UPDATE_EXIT => {
                state.handle_command(ptr, CMD_EXIT);
                return LRESULT(0);
            }
            WM_TIMER if wparam.0 == TIMER_AUTO_UPDATE => {
                let _ = KillTimer(hwnd, TIMER_AUTO_UPDATE);
                if state.settings.auto_update {
                    let host_raw = state.host_hwnd.0 as isize;
                    thread::spawn(move || {
                        if let Ok(res) =
                            mousedock_hal::updater::check_latest_release(env!("CARGO_PKG_VERSION"))
                        {
                            if res.has_update {
                                let payload = BgToastPayload {
                                    title: format!("发现新版本 {}", res.latest_tag),
                                    body: format!(
                                        "当前 v{} 可升级至 {}，右键点击“检查更新”即可一键自动更新。",
                                        res.current_version, res.latest_tag
                                    ),
                                    warning: false,
                                    open_url: None,
                                };
                                let boxed = Box::into_raw(Box::new(payload));
                                unsafe {
                                    let _ = PostMessageW(
                                        HWND(host_raw as *mut _),
                                        WM_BG_TOAST,
                                        WPARAM(0),
                                        LPARAM(boxed as isize),
                                    );
                                }
                            }
                        }
                    });
                }
                return LRESULT(0);
            }
            WM_TIMER if wparam.0 == TIMER_IDLE_TRIM => {
                let _ = KillTimer(hwnd, TIMER_IDLE_TRIM);
                if state.settings_hwnd.is_none()
                    && state.flyout_hwnd.is_none()
                    && !state.menu_open
                    && !state.anim_timer_running
                {
                    // 静置先释放 D2D/DWrite 渲染上下文，再修剪物理工作集，大幅压低稳态内存
                    state.renderer = None;
                    trim_working_set_now();
                }
                return LRESULT(0);
            }
            WM_SETTINGCHANGE => {
                state.update_trays();
                state.redraw_surface(ptr);
                return LRESULT(0);
            }
            WM_DESTROY => {
                state.cleanup();
                PostQuitMessage(0);
                return LRESULT(0);
            }
            _ => {}
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

/// 显示窗消息过程：处理任务栏悬停高亮、左/右键弹出菜单、Dock 标题栏按钮/拖拽与滚轮缩放。
unsafe extern "system" fn surface_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if let Some(state) = ptr.as_mut() {
        match msg {
            WM_MOUSEACTIVATE => {
                if state.settings.resolved_surface_mode() == SurfaceMode::Taskbar {
                    return LRESULT(MA_NOACTIVATE as isize);
                }
            }
            WM_SETCURSOR => {
                let hit = (lparam.0 & 0xFFFF) as u32;
                if hit == HTCLIENT && state.settings.resolved_surface_mode() == SurfaceMode::Taskbar
                {
                    if let Ok(cur) = LoadCursorW(None, IDC_HAND) {
                        SetCursor(cur);
                        return LRESULT(1);
                    }
                }
            }
            WM_MOUSEMOVE => {
                if state.settings.resolved_surface_mode() == SurfaceMode::Taskbar {
                    if state.taskbar_pressed {
                        let mut cur = POINT::default();
                        if GetCursorPos(&mut cur).is_ok() {
                            let dx = cur.x - state.tb_drag_start_cursor_x;
                            if state.tb_dragging || dx.abs() >= 6 {
                                if !state.tb_dragging {
                                    state.tb_dragging = true;
                                    if let Some(fhwnd) = state.flyout_hwnd {
                                        flyout_win::begin_close(fhwnd);
                                    }
                                    state.settings.set_taskbar_anchor(TaskbarAnchor::Custom);
                                }
                                if let Some(geo) = taskbar::query_taskbar() {
                                    let mut wr = RECT::default();
                                    if GetWindowRect(hwnd, &mut wr).is_ok() {
                                        let w = (wr.right - wr.left).max(1);
                                        let h = (wr.bottom - wr.top).max(1);
                                        let clamped_x = taskbar::clamp_capsule_x(
                                            &geo,
                                            w,
                                            state.tb_drag_start_win_x + dx,
                                        );
                                        let y = geo.bar_rect.top
                                            + ((geo.bar_rect.bottom - geo.bar_rect.top) - h) / 2;
                                        let (px, py) =
                                            taskbar::screen_to_present_coords(hwnd, clamped_x, y);
                                        let _ = SetWindowPos(
                                            hwnd,
                                            None,
                                            px,
                                            py,
                                            0,
                                            0,
                                            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                                        );
                                        state.last_taskbar_pos = Some((clamped_x, y));
                                        state.settings.taskbar_custom_x = Some(clamped_x as f64);
                                    }
                                }
                            }
                        }
                        return LRESULT(0);
                    }
                    if !state.tracking_mouse_leave {
                        let mut tme = TRACKMOUSEEVENT {
                            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        if TrackMouseEvent(&mut tme).is_ok() {
                            state.tracking_mouse_leave = true;
                        }
                    }
                    let x = (lparam.0 & 0xFFFF) as i16 as i32;
                    let slot = taskbar_slot_from_x(
                        x,
                        state.visible_devices().len(),
                        state.settings.resolved_taskbar_style(),
                        state.dpi_scale(hwnd),
                        state.settings.taskbar_size_percent as f32,
                        state.settings.taskbar_item_gap,
                    );
                    let first_hover = !state.taskbar_hovered;
                    if first_hover {
                        if let Some(s_idx) = slot {
                            state.anim_slot_pos = s_idx as f32;
                        }
                    }
                    let slot_changed = slot != state.hovered_slot;
                    state.taskbar_hovered = true;
                    state.hovered_slot = slot;
                    if first_hover || slot_changed {
                        state.ensure_anim_timer();
                    }
                }
                return LRESULT(0);
            }
            WM_CAPTURECHANGED => {
                if state.tb_dragging {
                    state.tb_dragging = false;
                    state.taskbar_pressed = false;
                    state.save_settings();
                    state.ensure_anim_timer();
                }
                return LRESULT(0);
            }
            WM_MOUSELEAVE => {
                state.tracking_mouse_leave = false;
                if !state.tb_dragging {
                    let changed = state.taskbar_hovered || state.taskbar_pressed || state.hovered_slot.is_some();
                    state.taskbar_hovered = false;
                    state.taskbar_pressed = false;
                    state.hovered_slot = None;
                    if changed {
                        state.ensure_anim_timer();
                    }
                }
                return LRESULT(0);
            }
            WM_RBUTTONUP => {
                if let Some(fhwnd) = state.flyout_hwnd {
                    flyout_win::begin_close(fhwnd);
                }
                let anchor = state.settings.resolved_surface_mode() == SurfaceMode::Taskbar;
                state.show_context_menu(ptr, anchor);
                return LRESULT(0);
            }
            WM_LBUTTONDBLCLK => {
                let mode = state.settings.resolved_surface_mode();
                if mode == SurfaceMode::Edge {
                    state.open_settings();
                }
                return LRESULT(0);
            }
            WM_LBUTTONUP => {
                if state.settings.resolved_surface_mode() == SurfaceMode::Taskbar {
                    let was_dragging = state.tb_dragging;
                    state.tb_dragging = false;
                    state.taskbar_pressed = false;
                    let _ = ReleaseCapture();
                    state.ensure_anim_timer();
                    if was_dragging {
                        state.save_settings();
                    } else {
                        state.toggle_flyout(ptr, Some(hwnd));
                    }
                    return LRESULT(0);
                }
            }
            WM_LBUTTONDOWN => {
                let mode = state.settings.resolved_surface_mode();
                if mode == SurfaceMode::Taskbar {
                    if state.surface_hwnd == Some(hwnd) {
                        let mut cur = POINT::default();
                        let mut wr = RECT::default();
                        if GetCursorPos(&mut cur).is_ok() && GetWindowRect(hwnd, &mut wr).is_ok() {
                            state.tb_drag_start_cursor_x = cur.x;
                            state.tb_drag_start_win_x = wr.left;
                        }
                        state.tb_dragging = false;
                        state.taskbar_pressed = true;
                        SetCapture(hwnd);
                        state.ensure_anim_timer();
                    }
                    return LRESULT(0);
                }
                if mode == SurfaceMode::Dock {
                    let x = (lparam.0 & 0xFFFF) as i16 as i32;
                    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                    if let Some(act) =
                        dock_header_hit_test(x, y, state.surface_width, state.dpi_scale(hwnd))
                    {
                        match act {
                            DockHeaderAction::Refresh => state.request_scan(),
                            DockHeaderAction::Pin => {
                                state.settings.always_on_top = !state.settings.always_on_top;
                                state.save_settings();
                                state.redraw_surface(ptr);
                            }
                            DockHeaderAction::Settings => state.open_settings(),
                            DockHeaderAction::Hide => {
                                state.settings.surface_hidden = true;
                                state.save_settings();
                                state.redraw_surface(ptr);
                            }
                        }
                        return LRESULT(0);
                    }
                }
                if matches!(mode, SurfaceMode::Dock | SurfaceMode::Mini) {
                    let _ = ReleaseCapture();
                    let _ = SendMessageW(
                        hwnd,
                        WM_NCLBUTTONDOWN,
                        WPARAM(HTCAPTION as usize),
                        LPARAM(0),
                    );
                }
                return LRESULT(0);
            }
            WM_MOUSEWHEEL => {
                if state.settings.resolved_surface_mode() == SurfaceMode::Taskbar {
                    let delta = ((wparam.0 >> 16) as i16) as i32;
                    if delta != 0 {
                        let step = if delta > 0 { 5.0 } else { -5.0 };
                        let next = (state.settings.taskbar_size_percent + step).clamp(50.0, 150.0);
                        if (next - state.settings.taskbar_size_percent).abs() > 0.1 {
                            state.settings.taskbar_size_percent = next;
                            state.save_settings();
                            state.redraw_surface(ptr);
                        }
                    }
                }
                return LRESULT(0);
            }
            WM_EXITSIZEMOVE => {
                state.persist_dragged_position();
                return LRESULT(0);
            }
            _ => {}
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _event_thread: u32,
    _event_time: u32,
) {
    let raw = GLOBAL_HOST_HWND.load(Ordering::Relaxed);
    if raw != 0 {
        let _ = PostMessageW(HWND(raw as *mut _), WM_TASKBAR_ZORDER, WPARAM(0), LPARAM(0));
    }
}
