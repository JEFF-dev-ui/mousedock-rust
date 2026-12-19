use std::collections::BTreeMap;

use mousedock_core::{DeviceInfo, DeviceKind};
use mousedock_protocol::routes::{self, HandledBy};
use windows::core::GUID;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_Status, CM_Get_Device_IDW, CM_Get_Parent, SetupDiDestroyDeviceInfoList,
    SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInstanceIdW,
    SetupDiGetDeviceInterfaceDetailW, CM_DEVNODE_STATUS_FLAGS, CM_PROB, CR_SUCCESS,
    DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, DN_STARTED, SP_DEVICE_INTERFACE_DATA,
    SP_DEVICE_INTERFACE_DETAIL_DATA_W, SP_DEVINFO_DATA,
};

use crate::hid_io::{HidCapsInfo, HidHandle};
use crate::readers;

const GUID_DEVINTERFACE_HID: GUID = GUID::from_u128(0x4D1E55B2_F16F_11CF_88CB_001111000030);

#[derive(Debug, Clone)]
pub struct HidCollection {
    pub path: String,
    pub instance_id: String,
    pub vid: u16,
    pub pid: u16,
    pub product: String,
    pub caps: HidCapsInfo,
}

#[derive(Debug, Default)]
struct DeviceBucket {
    scope_key: String,
    vid: u16,
    pid: u16,
    product: String,
    transport_hint: String,
    collections: Vec<HidCollection>,
    mouse_count: u32,
    keyboard_count: u32,
    controller_count: u32,
    headset_count: u32,
    vendor_count: u32,
}

impl DeviceBucket {
    fn infer_kind(&self) -> DeviceKind {
        if self.mouse_count > 0 && self.keyboard_count == 0 {
            return DeviceKind::Mouse;
        }
        if self.controller_count > 0 {
            return DeviceKind::Controller;
        }
        if self.headset_count > 0 {
            return DeviceKind::Headset;
        }
        if self.keyboard_count > 0 && self.mouse_count == 0 {
            return DeviceKind::Keyboard;
        }
        routes::infer_kind_from_product(
            &self.product,
            if self.mouse_count > 0 {
                DeviceKind::Mouse
            } else if self.keyboard_count > 0 {
                DeviceKind::Keyboard
            } else {
                DeviceKind::Other
            },
        )
    }

    fn is_interesting(&self) -> bool {
        self.mouse_count > 0
            || self.keyboard_count > 0
            || self.controller_count > 0
            || self.headset_count > 0
            || routes::is_known(self.vid, self.pid, &self.product)
    }
}

/// 枚举当前正在运行的 HID 顶层集合，按物理父节点归并成设备并执行电量读取。
pub fn enumerate_and_query(safe_mode: bool, disabled_ids: &[String]) -> Vec<DeviceInfo> {
    enumerate_and_query_with_cache(safe_mode, disabled_ids, None)
}

/// 带协议命中提示缓存的 HID 枚举与电量读取（加速冷启动与休眠唤醒首显）。
pub fn enumerate_and_query_with_cache(
    safe_mode: bool,
    disabled_ids: &[String],
    cache: Option<&mousedock_core::BatteryCache>,
) -> Vec<DeviceInfo> {
    let mut buckets: BTreeMap<String, DeviceBucket> = BTreeMap::new();

    unsafe {
        let Ok(dev_info) = SetupDiGetClassDevsW(
            Some(&GUID_DEVINTERFACE_HID),
            None,
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        ) else {
            return Vec::new();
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
                &GUID_DEVINTERFACE_HID,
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

            // 仅保留 DN_STARTED（正在运行）的设备节点，过滤幽灵历史设备
            let mut status = CM_DEVNODE_STATUS_FLAGS(0);
            let mut problem = CM_PROB(0);
            if CM_Get_DevNode_Status(&mut status, &mut problem, dev_data.DevInst, 0) != CR_SUCCESS
                || (status.0 & DN_STARTED.0) == 0
            {
                continue;
            }

            let path = read_interface_path(detail_ptr, required as usize);
            if path.is_empty() {
                continue;
            }

            let instance_id = read_instance_id(dev_info, &dev_data);
            if is_internal_bus_device(&path, &instance_id) {
                continue;
            }
            let upper_inst = instance_id.to_ascii_uppercase();
            let upper_path = path.to_ascii_uppercase();
            if (upper_inst.contains("BTHLE")
                || upper_inst.contains("BTHENUM")
                || upper_path.contains("BTHLE")
                || upper_path.contains("BTHENUM"))
                && crate::bt_system::is_bluetooth_devnode_connected(dev_data.DevInst) == Some(false)
            {
                continue;
            }
            let scope_key = resolve_physical_scope(dev_data.DevInst, &instance_id, &path);

            let Some(handle) = HidHandle::open_metadata(&path) else {
                continue;
            };
            let Some(attrs) = handle.attributes() else {
                continue;
            };
            let Some(caps) = handle.caps() else {
                continue;
            };
            let product = handle.product_string().unwrap_or_default();

            let bucket = buckets.entry(scope_key.clone()).or_insert_with(|| {
                let transport_hint = infer_transport_from_path(&path, &instance_id);
                DeviceBucket {
                    scope_key: scope_key.clone(),
                    vid: attrs.vid,
                    pid: attrs.pid,
                    product: product.clone(),
                    transport_hint,
                    ..Default::default()
                }
            });

            if bucket.product.is_empty() && !product.is_empty() {
                bucket.product = product.clone();
            }

            classify_collection(caps, bucket);
            bucket.collections.push(HidCollection {
                path,
                instance_id,
                vid: attrs.vid,
                pid: attrs.pid,
                product,
                caps,
            });
        }

        let _ = SetupDiDestroyDeviceInfoList(dev_info);
    }

    let mut result = Vec::new();
    for bucket in buckets.into_values() {
        if routes::is_non_battery_dock(bucket.vid, bucket.pid, &bucket.product) {
            continue;
        }
        if !bucket.is_interesting() {
            continue;
        }
        // 过滤明显内置触摸板/纯系统控制键等无名且不在路由表里的集合
        let route = routes::find(bucket.vid, bucket.pid, &bucket.product);
        let is_bt = bucket.transport_hint == "蓝牙";
        let has_std_battery = bucket
            .collections
            .iter()
            .any(|c| c.caps.usage_page == 0x06 || c.caps.usage_page == 0x0C || c.caps.usage_page == 0x84);
        if route.is_none() && !is_bt && !has_std_battery && bucket.vendor_count == 0 {
            continue;
        }

        let mut kind = route.map(|r| r.kind).unwrap_or_else(|| bucket.infer_kind());
        let mut transport = route
            .and_then(|r| r.transport)
            .unwrap_or(if bucket.transport_hint.is_empty() {
                "USB"
            } else {
                bucket.transport_hint.as_str()
            })
            .to_string();
        let mut name = if !bucket.product.is_empty() {
            bucket.product.clone()
        } else {
            format!("HID {:04X}:{:04X}", bucket.vid, bucket.pid)
        };

        let mut level: Option<u8> = None;
        let mut battery_band = String::new();
        let mut charging = false;
        let mut stale = false;
        let mut estimated = false;
        let mut handled_by = HandledBy::None;
        let mut note = String::new();
        let mut diagnostic = String::new();

        let recognition_disabled = disabled_ids
            .iter()
            .any(|id| id.eq_ignore_ascii_case(&bucket.scope_key));

        // 1) 优先尝试标准只读 HID 电池（安全模式也允许；已取消识别的设备跳过）
        if !recognition_disabled {
            if let Some(std_read) = readers::try_read_standard_hid(&bucket.collections) {
                level = Some(std_read.level);
                charging = std_read.charging;
                handled_by = HandledBy::StandardHid;
                diagnostic.push_str("StandardHid ok");
            }
        }

        // 2) 非安全模式且未被取消识别、命中 IsKnown 白名单时，执行厂商只读查询帧
        if level.is_none()
            && !safe_mode
            && !recognition_disabled
            && routes::is_known(bucket.vid, bucket.pid, &bucket.product)
        {
            let hint = cache.and_then(|c| c.hint_reader(&bucket.scope_key));
            if let Some(q) = readers::query_vendor_with_hint(
                bucket.vid,
                bucket.pid,
                &bucket.product,
                &bucket.collections,
                hint,
            ) {
                if let Some(r) = q.reading {
                    level = Some(r.level);
                    charging = r.charging;
                    stale = r.stale;
                    estimated = r.estimated;
                } else {
                    charging = q.charging_override;
                }
                if let Some(band) = q.battery_band {
                    battery_band = band.to_string();
                }
                if let Some(better_name) = q.device_name {
                    if !better_name.is_empty() {
                        name = better_name;
                    }
                }
                if let Some(better_kind) = q.kind_override {
                    kind = better_kind;
                }
                if let Some(better_transport) = q.transport_override {
                    transport = better_transport.to_string();
                }
                handled_by = q.handled_by;
                note = q.note;
                diagnostic = q.diagnostic;
            }
        }

        // 未命中任何已知电池通道且不是蓝牙/已知厂商的普通有线外设不污染主列表
        if level.is_none() && battery_band.is_empty() && route.is_none() && !is_bt {
            continue;
        }

        result.push(DeviceInfo {
            id: bucket.scope_key,
            vid: bucket.vid,
            pid: bucket.pid,
            name,
            custom_name: String::new(),
            kind,
            transport,
            handled_by: handled_by.as_str().to_string(),
            level,
            battery_band,
            charging,
            stale,
            estimated,
            connected: true,
            selected: true,
            hidden: false,
            recognition_enabled: true,
            dpi: None,
            tws_battery: None,
            note,
            diagnostic,
        });
    }

    result
}

fn classify_collection(caps: HidCapsInfo, bucket: &mut DeviceBucket) {
    match (caps.usage_page, caps.usage) {
        (0x01, 0x02) => bucket.mouse_count += 1,
        (0x01, 0x06 | 0x07) => bucket.keyboard_count += 1,
        (0x01, 0x04 | 0x05) => bucket.controller_count += 1,
        (0x0B, _) | (0x0C, 0x01) => {
            if routes::infer_kind_from_product(&bucket.product, DeviceKind::Other)
                == DeviceKind::Headset
            {
                bucket.headset_count += 1;
            }
        }
        (up, _) if up >= 0xFF00 => bucket.vendor_count += 1,
        _ => {}
    }
}

fn is_internal_bus_device(path: &str, instance_id: &str) -> bool {
    let up = format!("{path} {instance_id}").to_ascii_uppercase();
    // 跳过笔记本内置 I2C/ACPI 控制器（如华硕主板 ITE51368 Aura/键盘灯控 HIDI2C）
    up.contains("HID\\ITE")
        || up.contains("ACPI\\")
        || up.contains("HIDI2C")
        || up.contains("HID\\ELAN")
        || up.contains("HID\\MSFT")
        || up.contains("HID\\SYN")
}

fn infer_transport_from_path(path: &str, instance_id: &str) -> String {
    let up = format!("{path} {instance_id}").to_ascii_uppercase();
    if up.contains("BTHENUM") || up.contains("BTHLE") || up.contains("{00001812") {
        "蓝牙".to_string()
    } else if up.contains("RECEIVER") || up.contains("DONGLE") {
        "2.4G".to_string()
    } else {
        "USB".to_string()
    }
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

/// 通过 `CM_Get_Parent` 向上找到物理 USB / 蓝牙父设备节点，实现 `InstanceScope` 物理实例隔离。
unsafe fn resolve_physical_scope(dev_inst: u32, instance_id: &str, path: &str) -> String {
    let mut cur = dev_inst;
    let mut best = instance_id.to_string();
    for _ in 0..3 {
        let mut parent = 0u32;
        if CM_Get_Parent(&mut parent, cur, 0) != CR_SUCCESS {
            break;
        }
        let mut buf = [0u16; 512];
        if CM_Get_Device_IDW(parent, &mut buf, 0) != CR_SUCCESS {
            break;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let id = String::from_utf16_lossy(&buf[..len]);
        let up = id.to_ascii_uppercase();
        // 停在 USB\VID_... 或 BTHLEDEVICE / BTHENUM 物理设备层，不继续往上爬到 USB HUB/ROOT
        if up.starts_with("USB\\ROOT_HUB") || up.starts_with("PCI\\") || up.starts_with("ACPI\\")
        {
            break;
        }
        if up.starts_with("USB\\VID_")
            || up.starts_with("BTHLEDEVICE\\")
            || up.starts_with("BTHENUM\\")
        {
            best = id;
            if !up.contains("&MI_") {
                break;
            }
        }
        cur = parent;
    }
    if best.is_empty() {
        path.to_ascii_uppercase()
    } else {
        best.to_ascii_uppercase()
    }
}

/// 枚举当前所有正在运行的非内部 HID 顶层集合（供 DPI 读写与 `--probe` 诊断复用）。
pub fn enumerate_hid_collections() -> Vec<HidCollection> {
    let mut out = Vec::new();
    unsafe {
        let Ok(dev_info) = SetupDiGetClassDevsW(
            Some(&GUID_DEVINTERFACE_HID),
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
                &GUID_DEVINTERFACE_HID,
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
            let path = read_interface_path(detail_ptr, required as usize);
            if path.is_empty() {
                continue;
            }
            let instance_id = read_instance_id(dev_info, &dev_data);
            if is_internal_bus_device(&path, &instance_id) {
                continue;
            }
            let Some(handle) = HidHandle::open_metadata(&path) else {
                continue;
            };
            let Some(attrs) = handle.attributes() else {
                continue;
            };
            let Some(caps) = handle.caps() else {
                continue;
            };
            let product = handle.product_string().unwrap_or_default();
            out.push(HidCollection {
                path,
                instance_id,
                vid: attrs.vid,
                pid: attrs.pid,
                product,
                caps,
            });
        }
        let _ = SetupDiDestroyDeviceInfoList(dev_info);
    }
    out
}
