pub mod audio;
pub mod autostart;
pub mod ble;
pub mod bt_system;
pub mod dpi;
pub mod hid_enum;
pub mod hid_io;
pub mod probe;
pub mod readers;
pub mod readers_expansion;
pub mod updater;
pub mod xinput;

use mousedock_core::{AppSettings, BatteryCache, BatteryReading, DeviceInfo};

/// 执行一轮完整的硬件发现与电量读取（HID + 经典/系统蓝牙 + BLE GATT + XInput 手柄），无持久化缓存。
pub fn scan_all_devices(settings: &AppSettings) -> Vec<DeviceInfo> {
    scan_all_devices_with_cache(settings, None)
}

/// 带跨轮次休眠兜底缓存的完整扫描：
/// - 严守安全模式：`safe_mode == true` 绝不发厂商主动查询帧；
/// - 尊重用户取消识别列表：`disabled_recognition_device_ids` 跳过主动读取；
/// - 在线但休眠暂未回包的已知设备使用上次确认值并显式标记 `stale = true`。
pub fn scan_all_devices_with_cache(
    settings: &AppSettings,
    mut cache: Option<&mut BatteryCache>,
) -> Vec<DeviceInfo> {
    let mut devices = hid_enum::enumerate_and_query_with_cache(
        settings.safe_mode,
        &settings.disabled_recognition_device_ids,
        cache.as_deref(),
    );

    // 1) 经典蓝牙 & 系统蓝牙 PnP 电池属性（覆盖 AirPods / Sony / Bose 等 BR/EDR 耳机与系统蓝牙外设）
    for bt_dev in bt_system::scan_system_bluetooth_batteries() {
        merge_or_push(&mut devices, bt_dev);
    }

    // 2) Win32 原生 BLE GATT 0x180F/0x2A19 电池服务
    for ble_dev in ble::scan_paired_ble_batteries() {
        merge_or_push(&mut devices, ble_dev);
    }

    // 3) Xbox / XInput 无线手柄（仅提供官方 4 档位，不伪造百分比）
    for pad in xinput::scan_xinput_controllers() {
        merge_or_push(&mut devices, pad);
    }

    // 4) 休眠兜底缓存 + 用户偏好（自定义名称、隐藏、取消识别、勾选）
    for dev in &mut devices {
        if let Some(custom) = settings.device_names.get(&dev.id) {
            dev.custom_name = custom.clone();
        }
        dev.hidden = settings
            .hidden_device_ids
            .iter()
            .any(|id| id.eq_ignore_ascii_case(&dev.id));
        dev.recognition_enabled = !settings
            .disabled_recognition_device_ids
            .iter()
            .any(|id| id.eq_ignore_ascii_case(&dev.id));
        if !settings.selected_device_ids.is_empty() {
            dev.selected = settings
                .selected_device_ids
                .iter()
                .any(|id| id.eq_ignore_ascii_case(&dev.id));
        }

        if let Some(cache_ref) = cache.as_deref_mut() {
            if !dev.recognition_enabled {
                continue;
            }
            if let Some(level) = dev.level {
                if !dev.stale {
                    cache_ref.record_with_reader(
                        &dev.id,
                        BatteryReading {
                            level,
                            charging: dev.charging,
                            stale: false,
                            estimated: dev.estimated,
                        },
                        Some(&dev.handled_by),
                    );
                }
            } else if dev.battery_band.is_empty() {
                if let Some(stale) = cache_ref.fallback_stale(&dev.id) {
                    dev.level = Some(stale.level);
                    dev.charging = false;
                    dev.stale = true;
                    dev.estimated = stale.estimated;
                }
            }
        }
    }

    // 兜底：若历史配置中的 SelectedDeviceIds 非空，但与当前硬件实例键一条都不匹配，
    // 自动回退为全部选中，杜绝“已识别电量却全被过滤、任务栏只显示 —”的假空态。
    if !settings.selected_device_ids.is_empty()
        && !devices.is_empty()
        && devices.iter().all(|d| !d.selected)
    {
        for dev in &mut devices {
            dev.selected = true;
        }
    }

    // 5) 双模连接去重（如插 USB 线充 + 2.4G 接收器同时在线时自动折叠为单卡，优先保留实时/有线/充电）
    let mut devices = mousedock_core::deduplicate_dual_mode_devices(devices);

    devices.sort_by(|a, b| {
        (b.level.is_some() || !b.battery_band.is_empty())
            .cmp(&(a.level.is_some() || !a.battery_band.is_empty()))
            .then_with(|| a.display_name().cmp(b.display_name()))
            .then_with(|| a.id.cmp(&b.id))
    });

    devices
}

fn merge_or_push(devices: &mut Vec<DeviceInfo>, incoming: DeviceInfo) {
    if let Some(existing) = devices.iter_mut().find(|d| {
        d.id.eq_ignore_ascii_case(&incoming.id)
            || (!incoming.name.is_empty()
                && d.transport == incoming.transport
                && d.name.eq_ignore_ascii_case(&incoming.name))
    }) {
        // 如果新通道提供了更优的精确电量，则补充到既有设备
        if existing.level.is_none() && incoming.level.is_some() {
            existing.level = incoming.level;
            existing.charging = incoming.charging;
            existing.handled_by = incoming.handled_by;
            existing.note = incoming.note;
            existing.diagnostic = incoming.diagnostic;
        }
        return;
    }
    devices.push(incoming);
}
