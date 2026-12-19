use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};

use windows::core::PCWSTR;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "MouseDock";
const TASK_NAME: &str = "MouseDockRust";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

fn run_schtasks(args: &[&str]) -> bool {
    Command::new("schtasks.exe")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn is_task_enabled() -> bool {
    run_schtasks(&["/Query", "/TN", TASK_NAME])
}

fn create_user_logon_task(exe_path: &str) -> bool {
    let tr = format!("\"{exe_path}\" --tray");
    run_schtasks(&[
        "/Create",
        "/TN",
        TASK_NAME,
        "/SC",
        "ONLOGON",
        "/RL",
        "LIMITED",
        "/F",
        "/TR",
        &tr,
    ])
}

fn delete_user_logon_task() {
    let _ = run_schtasks(&["/Delete", "/TN", TASK_NAME, "/F"]);
}

fn is_reg_enabled() -> bool {
    let key_w = to_wide(RUN_KEY);
    let val_w = to_wide(VALUE_NAME);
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
        let mut size = 0u32;
        let exists = RegQueryValueExW(
            hkey,
            PCWSTR(val_w.as_ptr()),
            None,
            None,
            None,
            Some(&mut size),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        exists
    }
}

fn set_reg_run(enabled: bool, exe_path: Option<&str>) {
    let key_w = to_wide(RUN_KEY);
    let val_w = to_wide(VALUE_NAME);
    let mut hkey = HKEY::default();
    unsafe {
        let open_res = if enabled {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(key_w.as_ptr()),
                0,
                None,
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut hkey,
                None,
            )
        } else {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(key_w.as_ptr()),
                0,
                KEY_SET_VALUE,
                &mut hkey,
            )
        };
        if open_res.is_err() {
            return;
        }
        if enabled {
            if let Some(exe) = exe_path {
                let cmd = format!("\"{exe}\" --tray");
                let cmd_w = to_wide(&cmd);
                let bytes = std::slice::from_raw_parts(
                    cmd_w.as_ptr() as *const u8,
                    cmd_w.len() * std::mem::size_of::<u16>(),
                );
                let _ = RegSetValueExW(hkey, PCWSTR(val_w.as_ptr()), 0, REG_SZ, Some(bytes));
            }
        } else {
            let _ = RegDeleteValueW(hkey, PCWSTR(val_w.as_ptr()));
        }
        let _ = RegCloseKey(hkey);
    }
}

pub fn is_enabled(is_test_profile: bool) -> bool {
    if is_test_profile {
        return false;
    }
    is_task_enabled() || is_reg_enabled()
}

/// 同步开机自启状态：
/// - 开启时优先创建免管理员权限的当前用户级 Windows 计划任务（`LogonTrigger`，`/RL LIMITED`），
///   成功后清理旧 `HKCU\Run` 注册表项避免双开；若环境限制计划任务则自动回退 `HKCU\Run`。
/// - 关闭时同时清理计划任务与 `HKCU\Run` 注册表项。
pub fn sync(enabled: bool, is_test_profile: bool) {
    if is_test_profile {
        return;
    }
    if enabled {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let exe_str = exe.to_string_lossy().to_string();
        if create_user_logon_task(&exe_str) {
            set_reg_run(false, None);
        } else {
            set_reg_run(true, Some(&exe_str));
        }
    } else {
        set_reg_run(false, None);
        delete_user_logon_task();
    }
}
