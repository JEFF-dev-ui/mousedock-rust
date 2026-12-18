pub mod d2d;
pub mod flyout;
pub mod glyphs;
pub mod surfaces;
pub mod taskbar;
pub mod tray_icon;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::Ime::{ImmAssociateContext, HIMC};

/// 对非文本输入窗口解绑 IME，阻断中文输入法 DLL 注入常驻进程（省 10–30 MB 隐性内存）。
pub fn disable_ime(hwnd: HWND) {
    unsafe {
        let _ = ImmAssociateContext(hwnd, HIMC::default());
    }
}
