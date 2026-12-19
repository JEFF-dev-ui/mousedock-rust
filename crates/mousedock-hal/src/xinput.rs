use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use mousedock_core::{DeviceInfo, DeviceKind};
use mousedock_protocol::routes::HandledBy;
use windows::core::{PCSTR, PCWSTR};
use windows::Win32::Foundation::FreeLibrary;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct XInputBatteryInformation {
    battery_type: u8,
    battery_level: u8,
}

type FnXInputGetBatteryInformation =
    unsafe extern "system" fn(u32, u8, *mut XInputBatteryInformation) -> u32;

const BATTERY_TYPE_WIRED: u8 = 0x01;
const BATTERY_TYPE_ALKALINE: u8 = 0x02;
const BATTERY_TYPE_NIMH: u8 = 0x03;

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

/// 纯 Win32 `xinput1_4.dll` 读取 Xbox 无线手柄电量档位。
/// 严守 AGENTS.md 红线：XInput 仅报告 4 个离散档位，绝不伪造百分比，只通过 `battery_band` 展示。
pub fn scan_xinput_controllers() -> Vec<DeviceInfo> {
    let mut out = Vec::new();
    let dll_w = wide("xinput1_4.dll");
    unsafe {
        let Ok(hmod) = LoadLibraryW(PCWSTR(dll_w.as_ptr())) else {
            return out;
        };
        let proc_name = b"XInputGetBatteryInformation\0";
        let Some(sym) = GetProcAddress(hmod, PCSTR(proc_name.as_ptr())) else {
            let _ = FreeLibrary(hmod);
            return out;
        };
        let get_bat: FnXInputGetBatteryInformation = std::mem::transmute(sym);

        for slot in 0u32..4 {
            let mut info = XInputBatteryInformation::default();
            if get_bat(slot, 0, &mut info) != 0 {
                continue;
            }
            if info.battery_type == 0 {
                continue;
            }
            let (transport, band) = match info.battery_type {
                BATTERY_TYPE_WIRED => ("USB", "有线"),
                BATTERY_TYPE_ALKALINE | BATTERY_TYPE_NIMH => {
                    let b = match info.battery_level {
                        0 => "耗尽",
                        1 => "低",
                        2 => "中",
                        3 => "高",
                        _ => continue,
                    };
                    ("无线", b)
                }
                _ => continue,
            };

            out.push(DeviceInfo {
                id: format!("XINPUT:SLOT:{slot}"),
                vid: 0x045E,
                pid: 0,
                name: format!("Xbox 手柄 #{}", slot + 1),
                custom_name: String::new(),
                kind: DeviceKind::Controller,
                transport: transport.to_string(),
                handled_by: HandledBy::XInputController.as_str().to_string(),
                level: None,
                battery_band: band.to_string(),
                charging: false,
                stale: false,
                estimated: false,
                connected: true,
                selected: true,
                hidden: false,
                recognition_enabled: true,
                dpi: None,
                tws_battery: None,
                note: "XInput 系统电量档位（非精确百分比）".into(),
                diagnostic: format!("slot={slot} type={} level={}", info.battery_type, info.battery_level),
            });
        }

        let _ = FreeLibrary(hmod);
    }
    out
}
