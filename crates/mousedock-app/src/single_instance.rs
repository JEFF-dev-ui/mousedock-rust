use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use mousedock_core::SettingsStore;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, OpenEventW, SetEvent, EVENT_MODIFY_STATE,
};

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

pub struct SingleInstanceGuard {
    mutex: HANDLE,
    wake_event: HANDLE,
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        unsafe {
            if !self.wake_event.is_invalid() {
                let _ = CloseHandle(self.wake_event);
            }
            if !self.mutex.is_invalid() {
                let _ = CloseHandle(self.mutex);
            }
        }
    }
}

fn instance_suffix(store: &SettingsStore) -> String {
    if !store.is_test_profile() {
        return String::new();
    }
    // 简单 FNV-1a 哈希实现便携测试目录隔离
    let mut hash = 0xcbf29ce484222325u64;
    for b in store.dir().to_string_lossy().to_ascii_uppercase().bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!(".Portable.{hash:016X}")
}

pub fn acquire(store: &SettingsStore, quiet_startup: bool) -> Option<SingleInstanceGuard> {
    let suffix = instance_suffix(store);
    let mutex_name = wide(&format!("MouseDock.Rust.SingleInstance{suffix}"));
    let event_name = wide(&format!("MouseDock.Rust.ShowPanel{suffix}"));

    unsafe {
        let mutex = CreateMutexW(None, true, PCWSTR(mutex_name.as_ptr())).ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if !quiet_startup {
                if let Ok(ev) = OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(event_name.as_ptr())) {
                    let _ = SetEvent(ev);
                    let _ = CloseHandle(ev);
                }
            }
            let _ = CloseHandle(mutex);
            return None;
        }
        let wake_event =
            CreateEventW(None, false, false, PCWSTR(event_name.as_ptr())).unwrap_or_default();
        Some(SingleInstanceGuard { mutex, wake_event })
    }
}
