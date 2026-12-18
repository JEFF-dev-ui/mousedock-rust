use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use mousedock_core::TaskbarAnchor;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::Shell::{
    SHAppBarMessage, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETTASKBARPOS, APPBARDATA,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GetClassNameW, GetForegroundWindow, GetParent, GetWindow,
    GetWindowLongW, GetWindowRect, IsWindow, IsWindowVisible, SetWindowPos, GWL_STYLE, GW_HWNDPREV,
    HWND_NOTOPMOST, HWND_TOP, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER,
    SWP_NOSIZE, WS_CHILD,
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
    pub edge: TaskbarEdge,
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

        Some(TaskbarGeometry {
            hwnd,
            bar_rect,
            tray_rect,
            edge,
        })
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

/// 计算任务栏电量条的屏幕坐标：
/// - `Left`：停靠在任务栏最左侧空位（Win11 居中任务栏最佳黄金空位，参考 Octans 布局）；
/// - `Tray`：紧贴系统通知区外侧；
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
            let raw_x = match anchor {
                TaskbarAnchor::Left => bar.left + 12 + extra_offset,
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
        if foreground_covers_taskbar(fg, hwnd, taskbar_hwnd) {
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
