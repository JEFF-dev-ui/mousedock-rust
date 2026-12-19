use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use mousedock_core::{DeviceInfo, DeviceKind};
use mousedock_protocol::routes::{self, HandledBy};
use mousedock_protocol::standard_hid;
use windows::core::{GUID, PCWSTR};
use windows::Win32::Devices::Bluetooth::{
    BluetoothGATTGetCharacteristicValue, BluetoothGATTGetCharacteristics, BluetoothGATTGetServices,
    BLUETOOTH_GATT_FLAG_NONE, BTH_LE_GATT_CHARACTERISTIC, BTH_LE_GATT_CHARACTERISTIC_VALUE,
    BTH_LE_GATT_SERVICE,
};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_Status, SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces,
    SetupDiGetClassDevsW, SetupDiGetDeviceInstanceIdW, SetupDiGetDeviceInterfaceDetailW,
    SetupDiGetDeviceRegistryPropertyW, CM_DEVNODE_STATUS_FLAGS, CM_PROB, CR_SUCCESS,
    DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, DN_STARTED, SPDRP_FRIENDLYNAME, SPDRP_DEVICEDESC,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W, SP_DEVINFO_DATA,
};
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, INVALID_HANDLE_VALUE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};

/// Bluetooth LE Battery Service (0x180F) 设备接口 GUID。
/// Windows 会把所有暴露了标准电池服务的已配对 BLE 设备直接注册在该接口类下。
const GUID_BATTERY_SERVICE_INTERFACE: GUID =
    GUID::from_u128(0x0000180F_0000_1000_8000_00805F9B34FB);

const BATTERY_SERVICE_SHORT_UUID: u16 = 0x180F;
const BATTERY_LEVEL_SHORT_UUID: u16 = 0x2A19;

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

/// 通过纯 Win32 SetupAPI + BluetoothApis.dll 原生 GATT API 读取已连接 BLE 设备的标准电池电量。
///
/// 相比 WinRT `Windows.Devices.Enumeration`：
/// - 零 WinRT 异步线程回调与 COM 卸载竞态，彻底避免 0xc0000005 闪退；
/// - 仅枚举当前 `DN_STARTED`（活跃在线）设备，秒级返回；
/// - 不拉起额外 WinRT 运行时 DLL，体积与内存更小。
pub fn scan_paired_ble_batteries() -> Vec<DeviceInfo> {
    let mut out = Vec::new();
    unsafe {
        let Ok(dev_info) = SetupDiGetClassDevsW(
            Some(&GUID_BATTERY_SERVICE_INTERFACE),
            None,
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        ) else {
            return out;
        };

        let mut index = 0u32;
        loop {
            let mut iface_data = SP_DEVICE_INTERFACE_DATA {
                cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInterfaces(
                dev_info,
                None,
                &GUID_BATTERY_SERVICE_INTERFACE,
                index,
                &mut iface_data,
            )
            .is_err()
            {
                break;
            }
            index += 1;

            let mut required = 0u32;
            let _ = SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &iface_data,
                None,
                0,
                Some(&mut required),
                None,
            );
            if required == 0 || required > 4096 {
                continue;
            }

            // 8 字节对齐缓冲区
            let words = (required as usize + 7) / 8;
            let mut detail_buf = vec![0u64; words];
            let detail_ptr = detail_buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail_ptr).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;

            let mut dev_data = SP_DEVINFO_DATA {
                cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &iface_data,
                Some(detail_ptr),
                required,
                None,
                Some(&mut dev_data),
            )
            .is_err()
            {
                continue;
            }

            let mut status = CM_DEVNODE_STATUS_FLAGS(0);
            let mut problem = CM_PROB(0);
            if CM_Get_DevNode_Status(&mut status, &mut problem, dev_data.DevInst, 0) != CR_SUCCESS
                || (status.0 & DN_STARTED.0) == 0
            {
                continue;
            }

            // 过滤仅配对未连接的离线 BLE 设备
            if crate::bt_system::is_bluetooth_devnode_connected(dev_data.DevInst) != Some(true) {
                continue;
            }

            let path = read_interface_path(detail_ptr, required as usize);
            if path.is_empty() {
                continue;
            }

            let instance_id = read_instance_id(dev_info, &dev_data);
            let name = read_device_name(dev_info, &dev_data);
            let Some(name) = name else {
                // 跳过仅有通用服务占位名（如“蓝牙 LE 通用属性服务”）的重复节点，
                // 同设备的真实名称与电量已由 bt_system (DEVPKEY_Bluetooth_Battery) 采集。
                continue;
            };

            let level = read_gatt_battery_level(&path);
            let kind = routes::infer_kind_from_product(&name, DeviceKind::Other);
            if level.is_none() && kind == DeviceKind::Other {
                continue;
            }

            let id = if instance_id.is_empty() {
                format!("BLE:{}", path.to_ascii_uppercase())
            } else {
                format!("BLE:{}", instance_id.to_ascii_uppercase())
            };

            out.push(DeviceInfo {
                id,
                vid: 0,
                pid: 0,
                name,
                custom_name: String::new(),
                kind,
                transport: "蓝牙".to_string(),
                handled_by: if level.is_some() {
                    HandledBy::BleGatt.as_str().to_string()
                } else {
                    HandledBy::None.as_str().to_string()
                },
                level,
                battery_band: String::new(),
                charging: false,
                stale: false,
                estimated: false,
                connected: true,
                selected: true,
                hidden: false,
                recognition_enabled: true,
                dpi: None,
                tws_battery: None,
                note: if level.is_some() {
                    "BLE 标准电池服务".into()
                } else {
                    String::new()
                },
                diagnostic: if level.is_some() {
                    "Win32 BluetoothGATT 0x180F/0x2A19 ok".into()
                } else {
                    "Win32 BluetoothGATT 无读数".into()
                },
            });
        }

        let _ = SetupDiDestroyDeviceInfoList(dev_info);
    }
    out
}

unsafe fn read_gatt_battery_level(path: &str) -> Option<u8> {
    let wide = to_wide(path);
    let handle = CreateFileW(
        PCWSTR(wide.as_ptr()),
        GENERIC_READ.0,
        FILE_SHARE_READ | FILE_SHARE_WRITE,
        None,
        OPEN_EXISTING,
        FILE_FLAGS_AND_ATTRIBUTES(0),
        None,
    )
    .ok()?;
    if handle.is_invalid() || handle == INVALID_HANDLE_VALUE {
        return None;
    }

    let result = (|| -> Option<u8> {
        let mut svc_count = 0u16;
        let _ = BluetoothGATTGetServices(handle, None, &mut svc_count, BLUETOOTH_GATT_FLAG_NONE);
        if svc_count == 0 || svc_count > 64 {
            return None;
        }
        let mut services = vec![BTH_LE_GATT_SERVICE::default(); svc_count as usize];
        let mut actual_svcs = 0u16;
        if BluetoothGATTGetServices(
            handle,
            Some(&mut services),
            &mut actual_svcs,
            BLUETOOTH_GATT_FLAG_NONE,
        )
        .is_err()
        {
            return None;
        }

        for svc in services.iter().take(actual_svcs as usize) {
            let is_battery_svc = svc.ServiceUuid.IsShortUuid.as_bool()
                && svc.ServiceUuid.Value.ShortUuid == BATTERY_SERVICE_SHORT_UUID;
            if !is_battery_svc {
                continue;
            }

            let mut chr_count = 0u16;
            let _ = BluetoothGATTGetCharacteristics(
                handle,
                Some(svc),
                None,
                &mut chr_count,
                BLUETOOTH_GATT_FLAG_NONE,
            );
            if chr_count == 0 || chr_count > 64 {
                continue;
            }
            let mut chars = vec![BTH_LE_GATT_CHARACTERISTIC::default(); chr_count as usize];
            let mut actual_chars = 0u16;
            if BluetoothGATTGetCharacteristics(
                handle,
                Some(svc),
                Some(&mut chars),
                &mut actual_chars,
                BLUETOOTH_GATT_FLAG_NONE,
            )
            .is_err()
            {
                continue;
            }

            for chr in chars.iter().take(actual_chars as usize) {
                let is_level = chr.CharacteristicUuid.IsShortUuid.as_bool()
                    && chr.CharacteristicUuid.Value.ShortUuid == BATTERY_LEVEL_SHORT_UUID;
                if !is_level || !chr.IsReadable.as_bool() {
                    continue;
                }

                let mut val_size = 0u16;
                let _ = BluetoothGATTGetCharacteristicValue(
                    handle,
                    chr,
                    0,
                    None,
                    Some(&mut val_size),
                    BLUETOOTH_GATT_FLAG_NONE,
                );
                if val_size == 0 || val_size > 1024 {
                    continue;
                }
                let words = (val_size as usize + 7) / 8;
                let mut val_buf = vec![0u64; words];
                let val_ptr = val_buf.as_mut_ptr() as *mut BTH_LE_GATT_CHARACTERISTIC_VALUE;
                let mut actual_size = 0u16;
                if BluetoothGATTGetCharacteristicValue(
                    handle,
                    chr,
                    val_size as u32,
                    Some(val_ptr),
                    Some(&mut actual_size),
                    BLUETOOTH_GATT_FLAG_NONE,
                )
                .is_ok()
                {
                    let data_len = (*val_ptr).DataSize as usize;
                    if data_len > 0 && data_len <= 64 {
                        let data_ptr = std::ptr::addr_of!((*val_ptr).Data) as *const u8;
                        let bytes = std::slice::from_raw_parts(data_ptr, data_len);
                        if let Some(reading) = standard_hid::parse_ble_battery_level(bytes) {
                            return Some(reading.level);
                        }
                    }
                }
            }
        }
        None
    })();

    let _ = CloseHandle(handle);
    result
}

unsafe fn read_interface_path(
    detail: *const SP_DEVICE_INTERFACE_DETAIL_DATA_W,
    total_bytes: usize,
) -> String {
    let base = detail as *const u8;
    let path_ptr = std::ptr::addr_of!((*detail).DevicePath) as *const u16;
    let offset = (path_ptr as usize).saturating_sub(base as usize);
    if total_bytes <= offset {
        return String::new();
    }
    let max_u16 = (total_bytes - offset) / 2;
    let slice = std::slice::from_raw_parts(path_ptr, max_u16);
    let len = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    String::from_utf16_lossy(&slice[..len])
}

unsafe fn read_instance_id(
    dev_info: windows::Win32::Devices::DeviceAndDriverInstallation::HDEVINFO,
    dev_data: &SP_DEVINFO_DATA,
) -> String {
    let mut buf = [0u16; 512];
    if SetupDiGetDeviceInstanceIdW(dev_info, dev_data, Some(&mut buf), None).is_ok() {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len])
    } else {
        String::new()
    }
}

unsafe fn read_device_name(
    dev_info: windows::Win32::Devices::DeviceAndDriverInstallation::HDEVINFO,
    dev_data: &SP_DEVINFO_DATA,
) -> Option<String> {
    for prop in [SPDRP_FRIENDLYNAME, SPDRP_DEVICEDESC] {
        let mut buf = [0u8; 512];
        let mut needed = 0u32;
        if SetupDiGetDeviceRegistryPropertyW(
            dev_info,
            dev_data,
            prop,
            None,
            Some(&mut buf),
            Some(&mut needed),
        )
        .is_ok()
        {
            let u16_count = (needed as usize / 2).min(buf.len() / 2);
            let words: Vec<u16> = buf[..u16_count * 2]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            let len = words.iter().position(|&c| c == 0).unwrap_or(words.len());
            let s = String::from_utf16_lossy(&words[..len]).trim().to_string();
            if !s.is_empty()
                && !s.eq_ignore_ascii_case("Bluetooth LE Generic Attribute Service")
                && !s.contains("通用属性服务")
                && !s.contains("Generic Attribute")
            {
                return Some(s);
            }
        }
    }
    None
}
