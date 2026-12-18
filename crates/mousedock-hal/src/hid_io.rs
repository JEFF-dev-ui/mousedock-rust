use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use windows::core::PCWSTR;
use windows::Win32::Devices::HumanInterfaceDevice::{
    HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetFeature, HidD_GetPreparsedData,
    HidD_GetProductString, HidD_SetFeature, HidP_GetCaps, HIDD_ATTRIBUTES, HIDP_CAPS,
    PHIDP_PREPARSED_DATA,
};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE, HANDLE,
    INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_FLAGS_AND_ATTRIBUTES, FILE_FLAG_OVERLAPPED,
    FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Threading::{CreateEventW, ResetEvent, WaitForSingleObject};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

pub fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

#[derive(Debug, Clone, Copy, Default)]
pub struct HidCapsInfo {
    pub usage: u16,
    pub usage_page: u16,
    pub input_len: u16,
    pub output_len: u16,
    pub feature_len: u16,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct HidAttrs {
    pub vid: u16,
    pub pid: u16,
    pub version: u16,
}

/// RAII HID 句柄封装，自动关闭 HANDLE 与 OVERLAPPED 事件句柄。
pub struct HidHandle {
    handle: HANDLE,
    event: Option<HANDLE>,
}

impl HidHandle {
    pub fn open_metadata(path: &str) -> Option<Self> {
        Self::open_raw(path, 0, FILE_FLAGS_AND_ATTRIBUTES(0), false)
    }

    pub fn open_rw_sync(path: &str) -> Option<Self> {
        Self::open_raw(
            path,
            GENERIC_READ.0 | GENERIC_WRITE.0,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            false,
        )
    }

    pub fn open_rw_overlapped(path: &str) -> Option<Self> {
        Self::open_raw(
            path,
            GENERIC_READ.0 | GENERIC_WRITE.0,
            FILE_FLAG_OVERLAPPED,
            true,
        )
    }

    fn open_raw(
        path: &str,
        access: u32,
        flags: FILE_FLAGS_AND_ATTRIBUTES,
        with_event: bool,
    ) -> Option<Self> {
        let wide = to_wide(path);
        let handle = unsafe {
            CreateFileW(
                PCWSTR(wide.as_ptr()),
                access,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                flags,
                None,
            )
            .ok()?
        };
        if handle.is_invalid() || handle == INVALID_HANDLE_VALUE {
            return None;
        }
        let event = if with_event {
            let ev = unsafe { CreateEventW(None, true, false, None).ok() };
            if ev.is_none() {
                unsafe {
                    let _ = CloseHandle(handle);
                }
                return None;
            }
            ev
        } else {
            None
        };
        Some(Self { handle, event })
    }

    pub fn raw(&self) -> HANDLE {
        self.handle
    }

    pub fn attributes(&self) -> Option<HidAttrs> {
        let mut attr = HIDD_ATTRIBUTES {
            Size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32,
            ..Default::default()
        };
        let ok = unsafe { HidD_GetAttributes(self.handle, &mut attr).as_bool() };
        if ok {
            Some(HidAttrs {
                vid: attr.VendorID,
                pid: attr.ProductID,
                version: attr.VersionNumber,
            })
        } else {
            None
        }
    }

    pub fn caps(&self) -> Option<HidCapsInfo> {
        let mut prep = PHIDP_PREPARSED_DATA::default();
        let ok = unsafe { HidD_GetPreparsedData(self.handle, &mut prep).as_bool() };
        if !ok {
            return None;
        }
        let mut caps = HIDP_CAPS::default();
        let status = unsafe { HidP_GetCaps(prep, &mut caps) };
        unsafe {
            let _ = HidD_FreePreparsedData(prep);
        }
        if status.is_ok() {
            Some(HidCapsInfo {
                usage: caps.Usage,
                usage_page: caps.UsagePage,
                input_len: caps.InputReportByteLength,
                output_len: caps.OutputReportByteLength,
                feature_len: caps.FeatureReportByteLength,
            })
        } else {
            None
        }
    }

    pub fn product_string(&self) -> Option<String> {
        let mut buf = [0u16; 128];
        let ok = unsafe {
            HidD_GetProductString(
                self.handle,
                buf.as_mut_ptr() as *mut _,
                (buf.len() * 2) as u32,
            )
            .as_bool()
        };
        if !ok {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let s = String::from_utf16_lossy(&buf[..end]).trim().to_string();
        if s.is_empty() {
            None
        } else {
            Some(s)
        }
    }

    pub fn set_feature(&self, buf: &[u8]) -> bool {
        unsafe { HidD_SetFeature(self.handle, buf.as_ptr() as *const _, buf.len() as u32).as_bool() }
    }

    pub fn get_feature(&self, buf: &mut [u8]) -> bool {
        unsafe {
            HidD_GetFeature(self.handle, buf.as_mut_ptr() as *mut _, buf.len() as u32).as_bool()
        }
    }

    /// 严格安全限时 OVERLAPPED 写入（超时必等 CancelIoEx 完成，防止驱动 UAF）。
    pub fn write_timeout(&self, data: &[u8], timeout_ms: u32) -> bool {
        let Some(ev) = self.event else {
            return false;
        };
        // 堆上固定缓冲区，保证驱动在 CancelIoEx 彻底返回前地址有效
        let buf = data.to_vec();
        let mut ov = Box::new(OVERLAPPED {
            hEvent: ev,
            ..Default::default()
        });
        unsafe {
            let _ = ResetEvent(ev);
            let res = WriteFile(self.handle, Some(&buf), None, Some(&mut *ov));
            let pending = match res {
                Ok(()) => true,
                Err(_) => GetLastError() == ERROR_IO_PENDING,
            };
            if !pending {
                return false;
            }
            if WaitForSingleObject(ev, timeout_ms) != WAIT_OBJECT_0 {
                let _ = CancelIoEx(self.handle, Some(&*ov));
                let mut ignored = 0u32;
                let _ = GetOverlappedResult(self.handle, &*ov, &mut ignored, true);
                return false;
            }
            let mut transferred = 0u32;
            GetOverlappedResult(self.handle, &*ov, &mut transferred, false).is_ok()
                && transferred as usize == buf.len()
        }
    }

    /// 严格安全限时 OVERLAPPED 读取（超时必等 CancelIoEx 完成，防止驱动 UAF）。
    pub fn read_timeout(&self, len: usize, timeout_ms: u32) -> Option<Vec<u8>> {
        let ev = self.event?;
        if len == 0 || len > 4096 {
            return None;
        }
        let mut buf = vec![0u8; len];
        let mut ov = Box::new(OVERLAPPED {
            hEvent: ev,
            ..Default::default()
        });
        unsafe {
            let _ = ResetEvent(ev);
            let res = ReadFile(self.handle, Some(&mut buf), None, Some(&mut *ov));
            let pending = match res {
                Ok(()) => true,
                Err(_) => GetLastError() == ERROR_IO_PENDING,
            };
            if !pending {
                return None;
            }
            if WaitForSingleObject(ev, timeout_ms) != WAIT_OBJECT_0 {
                let _ = CancelIoEx(self.handle, Some(&*ov));
                let mut ignored = 0u32;
                let _ = GetOverlappedResult(self.handle, &*ov, &mut ignored, true);
                return None;
            }
            let mut transferred = 0u32;
            if GetOverlappedResult(self.handle, &*ov, &mut transferred, false).is_err() {
                return None;
            }
            let count = (transferred as usize).min(buf.len());
            if count == 0 {
                return None;
            }
            buf.truncate(count);
            Some(buf)
        }
    }
}

impl Drop for HidHandle {
    fn drop(&mut self) {
        unsafe {
            if let Some(ev) = self.event.take() {
                let _ = CloseHandle(ev);
            }
            if !self.handle.is_invalid() {
                let _ = CloseHandle(self.handle);
            }
        }
    }
}
