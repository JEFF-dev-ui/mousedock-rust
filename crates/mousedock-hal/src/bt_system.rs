use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use mousedock_core::{DeviceInfo, DeviceKind};
use mousedock_protocol::routes::{self, HandledBy};
use windows::core::{GUID, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_PropertyW, CM_Get_DevNode_Status, CM_Get_Parent, SetupDiDestroyDeviceInfoList,
    SetupDiEnumDeviceInfo, SetupDiGetClassDevsW, SetupDiGetDeviceInstanceIdW,
    SetupDiGetDeviceRegistryPropertyW, CM_DEVNODE_STATUS_FLAGS, CM_PROB, CR_SUCCESS,
    DIGCF_ALLCLASSES, DIGCF_PRESENT, DN_STARTED, SPDRP_DEVICEDESC, SPDRP_FRIENDLYNAME,
    SP_DEVINFO_DATA,
};
use windows::Win32::Devices::Properties::{
    DEVPROPKEY, DEVPROPTYPE, DEVPROP_TYPE_BOOLEAN, DEVPROP_TYPE_BYTE, DEVPROP_TYPE_UINT32,
};

/// Windows 标准蓝牙电量 PnP 属性键：`{104EA319-6EE2-4701-BD47-8DDBF425BBE5}, 2`（0..=100）。
const DEVPKEY_BLUETOOTH_BATTERY: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5),
    pid: 2,
};

/// Windows 蓝牙真实连接状态 PnP 属性键（`DEVPKEY_Aep_IsConnected` / `System.Devices.Aep.IsConnected`）：
/// 已配对但未连接的蓝牙设备在 Windows 中仍保持 `DN_STARTED` 且缓存旧电量，必须用该属性过滤离线设备。
const DEVPKEY_AEP_IS_CONNECTED: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x83DA6326_97A6_4088_9453_A1923F573B29),
    pid: 15,
};

/// Windows 设备容器 ID，用于把同一蓝牙耳机的多个 PnP 子节点（HFP / A2DP / HID）归并到同一设备。
const DEVPKEY_DEVICE_CONTAINER_ID: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x8C7ED206_3F8A_4827_B3AB_AE9E1FAEFC6C),
    pid: 2,
};

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

/// 通过纯 Win32 SetupAPI + CfgMgr32 读取 Windows 系统已上报的经典蓝牙（BR/EDR）及 BLE 电量。
/// 零 WinRT 依赖，毫秒级完成，直接支持 AirPods / Sony / Bose / 漫步者等系统级蓝牙耳机。
pub fn scan_system_bluetooth_batteries() -> Vec<DeviceInfo> {
    let mut grouped: BTreeMap<String, DeviceInfo> = BTreeMap::new();

    for enumerator in ["BTHENUM", "BTHLE", "BTHLEDEVICE"] {
        scan_enumerator(enumerator, &mut grouped);
    }

    grouped.into_values().collect()
}

fn scan_enumerator(enumerator: &str, out: &mut BTreeMap<String, DeviceInfo>) {
    let enum_w = wide(enumerator);
    unsafe {
        let Ok(dev_info) = SetupDiGetClassDevsW(
            None,
            PCWSTR(enum_w.as_ptr()),
            None,
            DIGCF_PRESENT | DIGCF_ALLCLASSES,
        ) else {
            return;
        };

        let mut idx = 0u32;
        loop {
            let mut dev_data = SP_DEVINFO_DATA {
                cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInfo(dev_info, idx, &mut dev_data).is_err() {
                break;
            }
            idx += 1;

            let mut status = CM_DEVNODE_STATUS_FLAGS(0);
            let mut problem = CM_PROB(0);
            if CM_Get_DevNode_Status(&mut status, &mut problem, dev_data.DevInst, 0) != CR_SUCCESS
                || (status.0 & DN_STARTED.0) == 0
            {
                continue;
            }

            // 严格校验蓝牙真实连接状态：过滤已配对但未连接（缓存了历史旧电量）的离线设备
            match is_bluetooth_devnode_connected(dev_data.DevInst) {
                Some(false) => continue,
                None if enumerator != "BTHENUM" => continue,
                _ => {}
            }

            let Some(level) = read_bt_battery_prop(dev_data.DevInst) else {
                continue;
            };

            let name = read_friendly_name(dev_info, &dev_data).unwrap_or_else(|| "蓝牙设备".into());
            let clean_name = strip_bt_suffix(&name);
            let instance_id = read_instance_id(dev_info, &dev_data);
            let container_key = read_container_id(dev_data.DevInst)
                .map(|c| format!("BTSYS:{c}"))
                .unwrap_or_else(|| format!("BTSYS:{}", instance_id.to_ascii_uppercase()));

            let kind = routes::infer_kind_from_product(&clean_name, DeviceKind::Headset);
            out.entry(container_key.clone())
                .and_modify(|existing| {
                    if existing.level.is_none() {
                        existing.level = Some(level);
                    }
                    if clean_name.len() < existing.name.len() && !clean_name.is_empty() {
                        existing.name = clean_name.clone();
                    }
                })
                .or_insert_with(|| DeviceInfo {
                    id: container_key,
                    vid: 0,
                    pid: 0,
                    name: clean_name,
                    custom_name: String::new(),
                    kind,
                    transport: "蓝牙".to_string(),
                    handled_by: HandledBy::BtSystem.as_str().to_string(),
                    level: Some(level),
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
                    note: "Windows 系统蓝牙电量".into(),
                    diagnostic: format!("DEVPKEY_Bluetooth_Battery={level}% ({enumerator})"),
                });
        }

        let _ = SetupDiDestroyDeviceInfoList(dev_info);
    }
}

/// 查询蓝牙 DevNode 及其父节点（最多向上 3 层）的 `DEVPKEY_Aep_IsConnected` 真实连接状态。
/// 返回 `Some(true)` 表示当前已连接，`Some(false)` 表示仅配对未连接，`None` 表示节点未提供该属性。
pub(crate) unsafe fn is_bluetooth_devnode_connected(mut dev_inst: u32) -> Option<bool> {
    for _ in 0..4 {
        let mut prop_type = DEVPROPTYPE(0);
        let mut buf = [0u8; 4];
        let mut size = buf.len() as u32;
        let cr = CM_Get_DevNode_PropertyW(
            dev_inst,
            &DEVPKEY_AEP_IS_CONNECTED,
            &mut prop_type,
            Some(buf.as_mut_ptr()),
            &mut size,
            0,
        );
        if cr == CR_SUCCESS && size > 0 {
            if prop_type == DEVPROP_TYPE_BOOLEAN || prop_type == DEVPROP_TYPE_BYTE {
                return Some(buf[0] != 0);
            }
            if prop_type == DEVPROP_TYPE_UINT32 && size >= 4 {
                return Some(u32::from_le_bytes(buf) != 0);
            }
        }
        let mut parent = 0u32;
        if CM_Get_Parent(&mut parent, dev_inst, 0) != CR_SUCCESS || parent == 0 || parent == dev_inst
        {
            break;
        }
        dev_inst = parent;
    }
    None
}

unsafe fn read_bt_battery_prop(dev_inst: u32) -> Option<u8> {
    let mut prop_type = DEVPROPTYPE(0);
    let mut buf = [0u8; 8];
    let mut size = buf.len() as u32;
    let cr = CM_Get_DevNode_PropertyW(
        dev_inst,
        &DEVPKEY_BLUETOOTH_BATTERY,
        &mut prop_type,
        Some(buf.as_mut_ptr()),
        &mut size,
        0,
    );
    if cr != CR_SUCCESS || size == 0 {
        return None;
    }
    let val = if prop_type == DEVPROP_TYPE_BYTE {
        buf[0] as u32
    } else if prop_type == DEVPROP_TYPE_UINT32 && size >= 4 {
        u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]])
    } else {
        return None;
    };
    if val <= 100 {
        Some(val as u8)
    } else {
        None
    }
}

unsafe fn read_container_id(dev_inst: u32) -> Option<String> {
    let mut prop_type = DEVPROPTYPE(0);
    let mut buf = [0u8; 16];
    let mut size = buf.len() as u32;
    let cr = CM_Get_DevNode_PropertyW(
        dev_inst,
        &DEVPKEY_DEVICE_CONTAINER_ID,
        &mut prop_type,
        Some(buf.as_mut_ptr()),
        &mut size,
        0,
    );
    if cr != CR_SUCCESS || size != 16 {
        return None;
    }
    if buf.iter().all(|&b| b == 0) {
        return None;
    }
    let mut hex = String::with_capacity(32);
    for b in buf {
        hex.push_str(&format!("{b:02X}"));
    }
    Some(hex)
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

unsafe fn read_friendly_name(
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
            let count = (needed as usize / 2).min(buf.len() / 2);
            let words: Vec<u16> = buf[..count * 2]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            let len = words.iter().position(|&c| c == 0).unwrap_or(words.len());
            let s = String::from_utf8_lossy(&String::from_utf16_lossy(&words[..len]).into_bytes())
                .trim()
                .to_string();
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    None
}

fn strip_bt_suffix(name: &str) -> String {
    let mut s = name.trim().to_string();
    for suffix in [
        " Hands-Free AG Audio",
        " Hands-Free",
        " Stereo",
        " Avrcp Transport",
    ] {
        if let Some(prefix) = s.strip_suffix(suffix) {
            s = prefix.trim().to_string();
        }
    }
    s
}
