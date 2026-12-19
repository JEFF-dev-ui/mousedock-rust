use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use mousedock_core::{TaskbarAnchor, TaskbarMonitorMode};
use windows::core::{PCWSTR, VARIANT};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, ScreenToClient, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_MULTITHREADED,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation, TreeScope_Descendants, UIA_ButtonControlTypeId,
    UIA_ControlTypePropertyId,
};
use windows::Win32::UI::Shell::{
    SHAppBarMessage, SHQueryUserNotificationState, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETSTATE,
    ABM_GETTASKBARPOS, ABS_AUTOHIDE, APPBARDATA, QUNS_BUSY, QUNS_PRESENTATION_MODE,
    QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GetClassNameW, GetForegroundWindow, GetParent, GetWindow,
    GetWindowLongW, GetWindowRect, IsIconic, IsWindow, IsWindowVisible, SetWindowPos, GWL_STYLE,
    GW_HWNDPREV, HWND_NOTOPMOST, HWND_TOP, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOOWNERZORDER, SWP_NOSIZE, WS_CHILD,
};

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskbarEdge {
    Left,
    Top,
    Right,
    Bottom,
}

#[derive(Debug, Clone, Copy)]
pub struct TaskbarGeometry {
    pub hwnd: HWND,
    pub bar_rect: RECT,
    pub tray_rect: Option<RECT>,
    pub icons_rect: Option<RECT>,
    pub edge: TaskbarEdge,
}

#[derive(Clone, Copy)]
struct IconsCache {
    bar_hwnd: isize,
    bar_rect: RECT,
    icons_rect: Option<RECT>,
    updated_at: Instant,
}

static ICONS_CACHE: OnceLock<Mutex<Option<IconsCache>>> = OnceLock::new();
static ICONS_QUERY_IN_FLIGHT: AtomicBool = AtomicBool::new(false);

/// 纯 Win32 读取任务栏应用图标组估算边界（`Start` + `ReBarWindow32`）：
/// 当安全软件（如 360）拦截未签名进程的 UIA 跨进程枚举时，仍可通过纯 Win32 `FindWindowExW` + `GetWindowRect`
/// 精确推导出 Win11 居中/左对齐任务栏的应用图标组左右区间，不压挡开始按钮与最右侧应用图标。
unsafe fn estimate_taskbar_icons_rect_win32(
    bar_hwnd: HWND,
    bar_rect: RECT,
    tray_rect: Option<RECT>,
) -> Option<RECT> {
    let start_cls = wide("Start");
    let rebar_cls = wide("ReBarWindow32");
    let start_rect = FindWindowExW(bar_hwnd, HWND::default(), PCWSTR(start_cls.as_ptr()), None)
        .ok()
        .and_then(|h| {
            let mut r = RECT::default();
            GetWindowRect(h, &mut r).ok().map(|()| r)
        })
        .filter(|r| r.right > r.left);
    let rebar_rect = FindWindowExW(bar_hwnd, HWND::default(), PCWSTR(rebar_cls.as_ptr()), None)
        .ok()
        .and_then(|h| {
            let mut r = RECT::default();
            GetWindowRect(h, &mut r).ok().map(|()| r)
        })
        .filter(|r| r.right > r.left);

    let bar_mid = bar_rect.left + (bar_rect.right - bar_rect.left) / 2;
    let tray_left = tray_rect.map(|r| r.left).unwrap_or(bar_rect.right - 160);

    if let Some(sr) = start_rect {
        if sr.left > bar_rect.left + 80 {
            // Win11 居中任务栏：图标组关于屏幕中心对称，Start 窗口略内缩约 28px，对称补齐右侧边距
            let left = (sr.left - 28).max(bar_rect.left + 8);
            let sym_right = bar_mid + (bar_mid - sr.left) + 32;
            let right = rebar_rect
                .map(|rr| sym_right.max(rr.right))
                .unwrap_or(sym_right)
                .min(tray_left - 8);
            if right > left {
                return Some(RECT {
                    left,
                    top: bar_rect.top,
                    right,
                    bottom: bar_rect.bottom,
                });
            }
        } else if let Some(rr) = rebar_rect {
            // 左对齐任务栏
            return Some(RECT {
                left: sr.left.max(bar_rect.left),
                top: bar_rect.top,
                right: rr.right.min(tray_left - 8),
                bottom: bar_rect.bottom,
            });
        }
    }
    None
}

fn get_cached_or_refresh_icons(bar_hwnd: HWND, bar_rect: RECT, tray_rect: Option<RECT>) -> Option<RECT> {
    let lock = ICONS_CACHE.get_or_init(|| Mutex::new(None));
    let mut cached_rect = None;
    let mut need_refresh = true;
    if let Ok(guard) = lock.lock() {
        if let Some(c) = *guard {
            if c.bar_hwnd == bar_hwnd.0 as isize && c.bar_rect == bar_rect {
                cached_rect = c.icons_rect;
                if c.updated_at.elapsed() < Duration::from_secs(10) {
                    need_refresh = false;
                }
            }
        }
    }

    if need_refresh && !ICONS_QUERY_IN_FLIGHT.swap(true, Ordering::SeqCst) {
        let hwnd_raw = bar_hwnd.0 as isize;
        std::thread::spawn(move || {
            let detected = unsafe {
                let h = HWND(hwnd_raw as *mut _);
                read_taskbar_icons_rect_uia(h, bar_rect, tray_rect)
                    .or_else(|| estimate_taskbar_icons_rect_win32(h, bar_rect, tray_rect))
            };
            let lock = ICONS_CACHE.get_or_init(|| Mutex::new(None));
            if let Ok(mut guard) = lock.lock() {
                *guard = Some(IconsCache {
                    bar_hwnd: hwnd_raw,
                    bar_rect,
                    icons_rect: detected,
                    updated_at: Instant::now(),
                });
            }
            ICONS_QUERY_IN_FLIGHT.store(false, Ordering::SeqCst);
        });
    }

    cached_rect.or_else(|| unsafe { estimate_taskbar_icons_rect_win32(bar_hwnd, bar_rect, tray_rect) })
}

/// 在后台线程通过系统内置 UI Automation 读取 Win11 任务栏应用图标组真实左右边界，
/// 绝不阻塞 UI 线程，支持 `IconsLeft`（图标左侧）与 `IconsRight`（图标右侧）精准停靠。
unsafe fn read_taskbar_icons_rect_uia(
    bar_hwnd: HWND,
    bar_rect: RECT,
    tray_rect: Option<RECT>,
) -> Option<RECT> {
    let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
    let need_uninit = hr.is_ok();
    let result = (|| -> Option<RECT> {
        let uia: IUIAutomation =
            CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok()?;
        let root = uia.ElementFromHandle(bar_hwnd).ok()?;
        let var = VARIANT::from(UIA_ButtonControlTypeId.0 as i32);
        let cond = uia
            .CreatePropertyCondition(UIA_ControlTypePropertyId, &var)
            .ok()?;
        let arr = root.FindAll(TreeScope_Descendants, &cond).ok()?;
        let len = arr.Length().ok()?;

        let bar_w = (bar_rect.right - bar_rect.left).max(1);
        let tray_left = tray_rect.map(|r| r.left).unwrap_or(bar_rect.right - 140);
        // Win11 左下角小组件（天气/新闻）通常位于 bar.left + 0..160，当任务栏居中时需排除它
        let mut left = i32::MAX;
        let mut right = i32::MIN;
        let mut count = 0u32;

        for i in 0..len {
            let Ok(el) = arr.GetElement(i) else { continue };
            if el.CurrentIsOffscreen().ok().map(|b| b.as_bool()).unwrap_or(false) {
                continue;
            }
            let Ok(r) = el.CurrentBoundingRectangle() else { continue };
            let w = r.right - r.left;
            let h = r.bottom - r.top;
            if w <= 0 || h <= 0 || w > bar_w / 2 {
                continue;
            }
            // 排除右侧系统托盘区按钮
            if r.left >= tray_left - 4 {
                continue;
            }
            // 仅保留落在任务栏纵向范围内的按钮
            if r.bottom <= bar_rect.top || r.top >= bar_rect.bottom {
                continue;
            }
            // 判断是否是应用/开始/搜索按钮（排除左上角天气小组件入口）
            let aid = el
                .CurrentAutomationId()
                .ok()
                .map(|b| b.to_string())
                .unwrap_or_default();
            let cls = el
                .CurrentClassName()
                .ok()
                .map(|b| b.to_string())
                .unwrap_or_default();
            if aid.contains("WidgetsButton")
                || aid.contains("SystemTray")
                || aid.contains("NotifyItem")
                || cls.starts_with("SystemTray.")
            {
                continue;
            }
            let is_core_icon = aid.starts_with("Appid:")
                || matches!(
                    aid.as_str(),
                    "StartButton" | "SearchButton" | "TaskViewButton" | "ChatButton"
                )
                || cls.contains("TaskListButton")
                || cls.contains("ToggleButton");
            if !is_core_icon {
                continue;
            }

            if r.left < left {
                left = r.left;
            }
            if r.right > right {
                right = r.right;
            }
            count += 1;
        }

        if count > 0 && left < right {
            Some(RECT {
                left,
                top: bar_rect.top,
                right,
                bottom: bar_rect.bottom,
            })
        } else {
            None
        }
    })();

    if need_uninit {
        CoUninitialize();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_all_five_taskbar_anchors_without_overlapping_icons_or_tray() {
        let geo = TaskbarGeometry {
            hwnd: HWND::default(),
            bar_rect: RECT {
                left: 0,
                top: 1380,
                right: 2560,
                bottom: 1440,
            },
            tray_rect: Some(RECT {
                left: 2040,
                top: 1380,
                right: 2560,
                bottom: 1440,
            }),
            icons_rect: Some(RECT {
                left: 840,
                top: 1380,
                right: 1720,
                bottom: 1440,
            }),
            edge: TaskbarEdge::Bottom,
        };
        let (lx, _) = compute_capsule_position(&geo, 180, 45, TaskbarAnchor::Left, None, 0);
        let (ilx, _) = compute_capsule_position(&geo, 180, 45, TaskbarAnchor::IconsLeft, None, 0);
        let (irx, _) = compute_capsule_position(&geo, 180, 45, TaskbarAnchor::IconsRight, None, 0);
        let (tx, _) = compute_capsule_position(&geo, 180, 45, TaskbarAnchor::Tray, None, 0);
        let (cx, _) = compute_capsule_position(&geo, 180, 45, TaskbarAnchor::Custom, Some(420), 0);

        assert_eq!(lx, 12);
        assert_eq!(ilx + 180, 840 - 8);
        assert_eq!(irx, 1720 + 8);
        assert_eq!(tx + 180, 2040 - 8);
        assert_eq!(cx, 420);
    }

    #[test]
    fn distinguishes_true_fullscreen_from_maximized_window() {
        let mon = RECT {
            left: 0,
            top: 0,
            right: 2560,
            bottom: 1440,
        };
        // 普通最大化窗口只占工作区（底部留给任务栏 60px），不应判定为全屏
        let maximized = RECT {
            left: 0,
            top: 0,
            right: 2560,
            bottom: 1380,
        };
        assert!(!rect_covers_monitor(maximized, mon));

        // 真正全屏视频/F11/无边框全屏游戏覆盖完整显示器（允许 2px 边框容差）
        let fullscreen = RECT {
            left: 0,
            top: 0,
            right: 2560,
            bottom: 1440,
        };
        assert!(rect_covers_monitor(fullscreen, mon));
        let borderless_1px = RECT {
            left: 1,
            top: 0,
            right: 2559,
            bottom: 1440,
        };
        assert!(rect_covers_monitor(borderless_1px, mon));
    }
}

/// 轻量纯 Win32 查询主任务栏与系统通知区位置（零阻塞风险）。
pub fn query_taskbar() -> Option<TaskbarGeometry> {
    unsafe {
        let cls = wide("Shell_TrayWnd");
        let hwnd = FindWindowW(PCWSTR(cls.as_ptr()), None).ok()?;
        if hwnd.0.is_null() {
            return None;
        }
        let mut bar_rect = RECT::default();
        GetWindowRect(hwnd, &mut bar_rect).ok()?;

        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: hwnd,
            ..Default::default()
        };
        let edge = if SHAppBarMessage(ABM_GETTASKBARPOS, &mut abd) != 0 {
            match abd.uEdge {
                ABE_LEFT => TaskbarEdge::Left,
                ABE_TOP => TaskbarEdge::Top,
                ABE_RIGHT => TaskbarEdge::Right,
                _ => TaskbarEdge::Bottom,
            }
        } else if (bar_rect.bottom - bar_rect.top) > (bar_rect.right - bar_rect.left) {
            if bar_rect.left <= 0 {
                TaskbarEdge::Left
            } else {
                TaskbarEdge::Right
            }
        } else if bar_rect.top <= 0 {
            TaskbarEdge::Top
        } else {
            TaskbarEdge::Bottom
        };

        let tray_cls = wide("TrayNotifyWnd");
        let tray_rect = FindWindowExW(hwnd, HWND::default(), PCWSTR(tray_cls.as_ptr()), None)
            .ok()
            .and_then(|tray_hwnd| {
                if tray_hwnd.0.is_null() {
                    return None;
                }
                let mut r = RECT::default();
                GetWindowRect(tray_hwnd, &mut r).ok().map(|()| r)
            });

        let icons_rect = get_cached_or_refresh_icons(hwnd, bar_rect, tray_rect);

        Some(TaskbarGeometry {
            hwnd,
            bar_rect,
            tray_rect,
            icons_rect,
            edge,
        })
    }
}

/// 检测系统是否开启了“自动隐藏任务栏”。
pub fn is_taskbar_auto_hidden() -> bool {
    unsafe {
        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            ..Default::default()
        };
        (SHAppBarMessage(ABM_GETSTATE, &mut abd) & (ABS_AUTOHIDE as usize)) != 0
    }
}

/// 判断目标任务栏在开启自动隐藏时当前是否已缩进屏幕边缘外（隐藏状态）。
pub fn is_taskbar_currently_slid_out(geo: &TaskbarGeometry) -> bool {
    if !is_taskbar_auto_hidden() {
        return false;
    }
    unsafe {
        if !IsWindowVisible(geo.hwnd).as_bool() {
            return true;
        }
        let mon = MonitorFromWindow(geo.hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(mon, &mut mi).as_bool() {
            return false;
        }
        let mr = mi.rcMonitor;
        let br = geo.bar_rect;
        let visible_h = (br.bottom.min(mr.bottom) - br.top.max(mr.top)).max(0);
        let visible_w = (br.right.min(mr.right) - br.left.max(mr.left)).max(0);
        match geo.edge {
            TaskbarEdge::Bottom | TaskbarEdge::Top => visible_h <= 8,
            TaskbarEdge::Left | TaskbarEdge::Right => visible_w <= 8,
        }
    }
}

fn rect_covers_monitor(fg: RECT, mon: RECT) -> bool {
    fg.left <= mon.left + 2
        && fg.top <= mon.top + 2
        && fg.right >= mon.right - 2
        && fg.bottom >= mon.bottom - 2
}

unsafe fn is_shell_or_desktop_class(hwnd: HWND) -> bool {
    let mut cls_buf = [0u16; 64];
    let n = GetClassNameW(hwnd, &mut cls_buf) as usize;
    let cls = String::from_utf16_lossy(&cls_buf[..n]);
    matches!(
        cls.as_str(),
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "NotifyIconOverflowWindow"
            | "TopLevelWindowForOverflowXamlIsland"
            | "Windows.UI.Core.CoreWindow"
            | "XamlExplorerHostIslandWindow"
            | "MouseDockRustHostWnd"
            | "MouseDockRustSurfaceWnd"
            | "MouseDockRustFlyoutWnd"
            | "MouseDockRustSettingsWnd"
    )
}

/// 精确判断目标任务栏所在显示器当前是否被全屏视频/游戏/F11 浏览器覆盖：
/// - 排除桌面、任务栏、开始菜单及 MouseDock 自身窗口；
/// - 对比完整显示器边界 `rcMonitor`（绝不误伤只占 `rcWork` 的普通最大化窗口）；
/// - 同时叠加系统 `SHQueryUserNotificationState` 的 D3D 独占全屏检测。
pub fn is_taskbar_covered_by_fullscreen(taskbar_hwnd: HWND, strip_hwnd: HWND) -> bool {
    unsafe {
        if taskbar_hwnd.0.is_null() || !IsWindow(taskbar_hwnd).as_bool() {
            return false;
        }
        let fg = GetForegroundWindow();
        if fg.0.is_null()
            || fg == strip_hwnd
            || fg == taskbar_hwnd
            || !IsWindowVisible(fg).as_bool()
            || IsIconic(fg).as_bool()
            || is_shell_or_desktop_class(fg)
        {
            return false;
        }

        let bar_mon = MonitorFromWindow(taskbar_hwnd, MONITOR_DEFAULTTONEAREST);
        let fg_mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        if bar_mon != fg_mon {
            return false;
        }

        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let mut fg_rect = RECT::default();
        if GetMonitorInfoW(bar_mon, &mut mi).as_bool()
            && GetWindowRect(fg, &mut fg_rect).is_ok()
            && rect_covers_monitor(fg_rect, mi.rcMonitor)
        {
            return true;
        }

        SHQueryUserNotificationState()
            .map(|st| st == QUNS_RUNNING_D3D_FULL_SCREEN || st == QUNS_PRESENTATION_MODE)
            .unwrap_or(false)
    }
}

/// 通过系统原生 `SHQueryUserNotificationState` + 前台全屏几何检测判断全屏游戏/视频免打扰状态。
pub fn is_fullscreen_busy() -> bool {
    unsafe {
        let quns = SHQueryUserNotificationState()
            .map(|st| {
                st == QUNS_BUSY
                    || st == QUNS_RUNNING_D3D_FULL_SCREEN
                    || st == QUNS_PRESENTATION_MODE
            })
            .unwrap_or(false);
        if quns {
            return true;
        }
        let fg = GetForegroundWindow();
        if fg.0.is_null()
            || !IsWindowVisible(fg).as_bool()
            || IsIconic(fg).as_bool()
            || is_shell_or_desktop_class(fg)
        {
            return false;
        }
        let mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let mut fg_rect = RECT::default();
        GetMonitorInfoW(mon, &mut mi).as_bool()
            && GetWindowRect(fg, &mut fg_rect).is_ok()
            && rect_covers_monitor(fg_rect, mi.rcMonitor)
    }
}

/// 枚举全部副显示器任务栏（`Shell_SecondaryTrayWnd`），支持多屏独立停靠显示。
pub fn query_secondary_taskbars() -> Vec<TaskbarGeometry> {
    let mut out = Vec::new();
    let cls = wide("Shell_SecondaryTrayWnd");
    unsafe {
        let mut prev = HWND::default();
        for _ in 0..16 {
            let Ok(hwnd) = FindWindowExW(HWND::default(), prev, PCWSTR(cls.as_ptr()), None) else {
                break;
            };
            if hwnd.0.is_null() {
                break;
            }
            prev = hwnd;
            if !IsWindowVisible(hwnd).as_bool() {
                continue;
            }
            let mut bar_rect = RECT::default();
            if GetWindowRect(hwnd, &mut bar_rect).is_err() {
                continue;
            }
            if bar_rect.right <= bar_rect.left || bar_rect.bottom <= bar_rect.top {
                continue;
            }
            let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let edge = if GetMonitorInfoW(mon, &mut mi).as_bool() {
                let mr = mi.rcMonitor;
                if (bar_rect.bottom - bar_rect.top) > (bar_rect.right - bar_rect.left) {
                    if (bar_rect.left - mr.left).abs() < (mr.right - bar_rect.right).abs() {
                        TaskbarEdge::Left
                    } else {
                        TaskbarEdge::Right
                    }
                } else if (bar_rect.top - mr.top).abs() < (mr.bottom - bar_rect.bottom).abs() {
                    TaskbarEdge::Top
                } else {
                    TaskbarEdge::Bottom
                }
            } else {
                TaskbarEdge::Bottom
            };
            // 副任务栏通常没有完整 TrayNotifyWnd，留出右侧时钟区安全边距
            let clock_cls = wide("ClockButton");
            let tray_rect = FindWindowExW(hwnd, HWND::default(), PCWSTR(clock_cls.as_ptr()), None)
                .ok()
                .and_then(|ch| {
                    let mut r = RECT::default();
                    GetWindowRect(ch, &mut r).ok().map(|()| r)
                })
                .filter(|r| r.right > r.left);
            out.push(TaskbarGeometry {
                hwnd,
                bar_rect,
                tray_rect,
                icons_rect: None,
                edge,
            });
        }
    }
    out
}

/// 按多显示器策略返回目标任务栏列表（选 `Secondary` 但单屏无副任务栏时安全回退主任务栏）。
pub fn query_all_taskbars(mode: TaskbarMonitorMode) -> Vec<TaskbarGeometry> {
    match mode {
        TaskbarMonitorMode::Primary => query_taskbar().into_iter().collect(),
        TaskbarMonitorMode::All => {
            let mut list = Vec::new();
            if let Some(primary) = query_taskbar() {
                list.push(primary);
            }
            list.extend(query_secondary_taskbars());
            list
        }
        TaskbarMonitorMode::Secondary => {
            let sec = query_secondary_taskbars();
            if sec.is_empty() {
                query_taskbar().into_iter().collect()
            } else {
                sec
            }
        }
    }
}

/// 计算任务栏电量胶囊在当前任务栏内的允许 X 范围（绝不遮挡右侧系统托盘）。
pub fn clamp_capsule_x(geo: &TaskbarGeometry, width: i32, desired_x: i32) -> i32 {
    let bar = geo.bar_rect;
    let min_x = bar.left + 8;
    let max_right = geo
        .tray_rect
        .map(|r| r.left - 6)
        .unwrap_or(bar.right - 160);
    let max_x = (max_right - width).max(min_x);
    desired_x.clamp(min_x, max_x)
}

/// 计算任务栏电量条的屏幕坐标（支持全部 5 种停靠模式）：
/// - `Left`：停靠任务栏最左侧空位；
/// - `IconsLeft`：紧贴应用图标组左侧；
/// - `IconsRight`：紧贴应用图标组右侧；
/// - `Tray`：紧贴系统托盘左侧；
/// - `Custom`：使用用户按住拖拽保存的自定义 X 坐标（自动限位不越界、不遮托盘）。
pub fn compute_capsule_position(
    geo: &TaskbarGeometry,
    width: i32,
    height: i32,
    anchor: TaskbarAnchor,
    custom_x: Option<i32>,
    extra_offset: i32,
) -> (i32, i32) {
    let bar = geo.bar_rect;
    let gap = 8 + extra_offset;
    match geo.edge {
        TaskbarEdge::Bottom | TaskbarEdge::Top => {
            let y = bar.top + ((bar.bottom - bar.top) - height) / 2;
            let bar_mid = bar.left + (bar.right - bar.left) / 2;
            let raw_x = match anchor {
                TaskbarAnchor::Left => bar.left + 12 + extra_offset,
                TaskbarAnchor::IconsLeft => {
                    if let Some(icons) = geo.icons_rect {
                        icons.left - width - gap
                    } else {
                        bar_mid - 260 - width - gap
                    }
                }
                TaskbarAnchor::IconsRight => {
                    if let Some(icons) = geo.icons_rect {
                        icons.right + gap
                    } else {
                        bar_mid + 260 + gap
                    }
                }
                TaskbarAnchor::Custom => custom_x.unwrap_or(bar.left + 12),
                TaskbarAnchor::Tray => {
                    let anchor_right = geo.tray_rect.map(|r| r.left).unwrap_or(bar.right - 160);
                    anchor_right - width - gap
                }
            };
            (clamp_capsule_x(geo, width, raw_x), y)
        }
        TaskbarEdge::Left | TaskbarEdge::Right => {
            let x = bar.left + ((bar.right - bar.left) - width) / 2;
            let anchor_bottom = geo.tray_rect.map(|r| r.top).unwrap_or(bar.bottom - 160);
            let y = (anchor_bottom - height - gap)
                .clamp(bar.top + 8, (bar.bottom - height - 8).max(bar.top));
            (x, y)
        }
    }
}

/// 判断窗口当前是否有效且作为原生 `WS_CHILD` 挂载在目标任务栏下。
pub fn is_attached_to(hwnd: HWND, taskbar_hwnd: HWND) -> bool {
    unsafe {
        if hwnd.0.is_null()
            || taskbar_hwnd.0.is_null()
            || !IsWindow(hwnd).as_bool()
            || !IsWindow(taskbar_hwnd).as_bool()
        {
            return false;
        }
        let parent = GetParent(hwnd).unwrap_or_default();
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        parent == taskbar_hwnd && (style & WS_CHILD.0) != 0
    }
}

/// 将屏幕坐标转换为当前父窗口（`Shell_TrayWnd`）的客户区坐标；非子窗口原样返回屏幕坐标。
pub fn screen_to_present_coords(hwnd: HWND, screen_x: i32, screen_y: i32) -> (i32, i32) {
    unsafe {
        let parent = GetParent(hwnd).unwrap_or_default();
        if parent.0.is_null() {
            return (screen_x, screen_y);
        }
        let mut pt = POINT {
            x: screen_x,
            y: screen_y,
        };
        if ScreenToClient(parent, &mut pt).as_bool() {
            (pt.x, pt.y)
        } else {
            (screen_x, screen_y)
        }
    }
}

/// 检测前台是否存在全屏应用覆盖了任务栏（用于全屏视频/游戏自动退让）。
unsafe fn foreground_covers_taskbar(fg: HWND, strip: HWND, taskbar: HWND) -> bool {
    if fg.0.is_null() || fg == strip || fg == taskbar || !IsWindowVisible(fg).as_bool() {
        return false;
    }
    let mut cls_buf = [0u16; 64];
    let n = GetClassNameW(fg, &mut cls_buf) as usize;
    let cls = String::from_utf16_lossy(&cls_buf[..n]);
    if matches!(
        cls.as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    ) {
        return false;
    }
    let mut fg_rect = RECT::default();
    let mut bar_rect = RECT::default();
    if GetWindowRect(fg, &mut fg_rect).is_err() || GetWindowRect(taskbar, &mut bar_rect).is_err() {
        return false;
    }
    let covers_geom = fg_rect.left <= bar_rect.left
        && fg_rect.right >= bar_rect.right
        && fg_rect.top <= bar_rect.top
        && fg_rect.bottom >= bar_rect.bottom;
    if !covers_geom {
        return false;
    }
    // 确认该全屏窗口在 Z-order 上确实排在任务栏之前
    let mut above = GetWindow(taskbar, GW_HWNDPREV).unwrap_or_default();
    for _ in 0..128 {
        if above.0.is_null() {
            break;
        }
        if above == fg {
            return true;
        }
        above = GetWindow(above, GW_HWNDPREV).unwrap_or_default();
    }
    false
}

/// 确保任务栏电量窗口永不被点击任务栏遮挡：
/// - 若已作为子窗口挂载，置为子窗口最顶层（高于 Win11 DesktopWindowContentBridge）；
/// - 若以独立浮层运行，在任务栏可见且无全屏应用覆盖时，只要发现 `Shell_TrayWnd` 跑到了我们上方，
///   立即零延迟将窗口置回 `Shell_TrayWnd` 正上方（配合 SetWinEventHook 点击任务栏瞬间触发）。
pub fn ensure_taskbar_order(hwnd: HWND, taskbar_hwnd: HWND) {
    unsafe {
        if hwnd.0.is_null() || taskbar_hwnd.0.is_null() || !IsWindow(hwnd).as_bool() {
            return;
        }
        if is_attached_to(hwnd, taskbar_hwnd) {
            if GetWindow(hwnd, GW_HWNDPREV)
                .map(|prev| !prev.0.is_null())
                .unwrap_or(false)
            {
                let _ = SetWindowPos(
                    hwnd,
                    HWND_TOP,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
            return;
        }

        if !IsWindowVisible(taskbar_hwnd).as_bool() {
            let _ = SetWindowPos(
                hwnd,
                HWND_NOTOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            );
            return;
        }

        let fg = GetForegroundWindow();
        if is_taskbar_covered_by_fullscreen(taskbar_hwnd, hwnd)
            || foreground_covers_taskbar(fg, hwnd, taskbar_hwnd)
        {
            let _ = SetWindowPos(
                hwnd,
                HWND_NOTOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            );
            return;
        }

        // 检查 Shell_TrayWnd 是否跑到了我们前面；只要在前面，立刻顶回任务栏正上方
        let mut taskbar_above_us = false;
        let mut above = GetWindow(hwnd, GW_HWNDPREV).unwrap_or_default();
        for _ in 0..256 {
            if above.0.is_null() {
                break;
            }
            if above == taskbar_hwnd {
                taskbar_above_us = true;
                break;
            }
            above = GetWindow(above, GW_HWNDPREV).unwrap_or_default();
        }
        if taskbar_above_us {
            // 先置顶，再紧贴任务栏前一个窗口下方（确保高于任务栏但尽量不压住系统开始菜单弹层）
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            );
        }
    }
}
