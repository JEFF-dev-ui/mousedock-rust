use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::{SurfaceMode, TaskbarAnchor, TaskbarMonitorMode, TaskbarStyle};

/// 持久化配置（字段名与原 C# %APPDATA%\MouseDock\settings.json 保持兼容，
/// 忽略已移除的桌宠/壁纸/角色大图字段，反序列化不报错）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct AppSettings {
    pub version: u32,
    /// 最近一次由 Rust 版成功落盘的时间戳（毫秒），用于在多路径/注册表兜底间自动选择最新一份设置。
    pub saved_at_unix: u64,
    pub last_started_app_version: String,
    pub theme_id: String,
    pub surface_mode: String,
    pub surface_hidden: bool,
    pub multi_tray: bool,
    pub auto_start: bool,
    pub safe_mode: bool,
    pub auto_update: bool,
    pub refresh_seconds: u32,
    pub low_battery_warn: u8,
    pub notify_charge_completed: bool,
    pub always_on_top: bool,
    pub click_through: bool,
    pub opacity: f64,
    pub taskbar_follow_icons: bool,
    pub taskbar_pin_to_tray: bool,
    pub taskbar_icon_offset: f64,
    pub taskbar_size_percent: f64,
    pub taskbar_style: String,
    pub taskbar_anchor: String,
    pub taskbar_custom_x: Option<f64>,
    /// 任务栏胶囊底板透明度（0 = 纯透明融入，100 = 实心不透明；无论多少均保留隐形点击范围防穿透）。
    pub taskbar_bg_opacity: u8,
    /// 任务栏胶囊图标与电量文字的紧凑间距微调（逻辑像素 `-6..=4`，负值更紧凑，默认 `0`）。
    pub taskbar_item_gap: i8,
    /// 多显示器任务栏显示策略：`primary`（默认）/ `all`（主副屏全部）/ `secondary`（仅副屏）。
    pub taskbar_monitor_mode: String,
    /// 全屏游戏/视频时自动临时隐藏悬浮卡片/迷你条/边缘窗（退出全屏自动恢复）。
    pub fullscreen_auto_hide: bool,
    /// 自定义任务栏文字颜色（`#RRGGBB`，空串表示自动跟随系统深浅色）。
    pub taskbar_text_color: String,
    /// 自定义低电量告警颜色（`#RRGGBB`，空串表示跟随主题）。
    pub low_battery_color: String,
    /// 自定义充电中强调颜色（`#RRGGBB`，空串表示跟随主题）。
    pub charging_color: String,
    pub continuous_battery_ring: bool,
    pub edge_vertical_position: f64,
    pub edge_inset: f64,
    pub selected_device_ids: Vec<String>,
    pub hidden_device_ids: Vec<String>,
    pub disabled_recognition_device_ids: Vec<String>,
    pub device_names: BTreeMap<String, String>,
    pub dock_x: Option<f64>,
    pub dock_y: Option<f64>,
    pub mini_x: Option<f64>,
    pub mini_y: Option<f64>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            version: 9,
            saved_at_unix: 0,
            last_started_app_version: String::new(),
            theme_id: "dusk".to_string(),
            surface_mode: "taskbar".to_string(),
            surface_hidden: false,
            multi_tray: false,
            auto_start: false,
            safe_mode: false,
            auto_update: true,
            refresh_seconds: 30,
            low_battery_warn: 20,
            notify_charge_completed: true,
            always_on_top: true,
            click_through: false,
            opacity: 0.96,
            taskbar_follow_icons: true,
            taskbar_pin_to_tray: false,
            taskbar_icon_offset: 0.0,
            taskbar_size_percent: 100.0,
            taskbar_style: "capsule".to_string(),
            taskbar_anchor: "left".to_string(),
            taskbar_custom_x: None,
            taskbar_bg_opacity: 75,
            taskbar_item_gap: 0,
            taskbar_monitor_mode: "primary".to_string(),
            fullscreen_auto_hide: true,
            taskbar_text_color: String::new(),
            low_battery_color: String::new(),
            charging_color: String::new(),
            continuous_battery_ring: false,
            edge_vertical_position: 0.5,
            edge_inset: 10.0,
            selected_device_ids: Vec::new(),
            hidden_device_ids: Vec::new(),
            disabled_recognition_device_ids: Vec::new(),
            device_names: BTreeMap::new(),
            dock_x: None,
            dock_y: None,
            mini_x: None,
            mini_y: None,
        }
    }
}

impl AppSettings {
    pub fn resolved_surface_mode(&self) -> SurfaceMode {
        SurfaceMode::from_setting(&self.surface_mode)
    }

    pub fn set_surface_mode(&mut self, mode: SurfaceMode) {
        self.surface_mode = mode.as_setting().to_string();
    }

    pub fn resolved_taskbar_style(&self) -> TaskbarStyle {
        TaskbarStyle::from_setting(&self.taskbar_style)
    }

    pub fn set_taskbar_style(&mut self, style: TaskbarStyle) {
        self.taskbar_style = style.as_setting().to_string();
    }

    pub fn resolved_taskbar_anchor(&self) -> TaskbarAnchor {
        TaskbarAnchor::from_setting(&self.taskbar_anchor)
    }

    pub fn set_taskbar_anchor(&mut self, anchor: TaskbarAnchor) {
        self.taskbar_anchor = anchor.as_setting().to_string();
    }

    pub fn resolved_taskbar_monitor_mode(&self) -> TaskbarMonitorMode {
        TaskbarMonitorMode::from_setting(&self.taskbar_monitor_mode)
    }

    pub fn set_taskbar_monitor_mode(&mut self, mode: TaskbarMonitorMode) {
        self.taskbar_monitor_mode = mode.as_setting().to_string();
    }

    pub fn normalized_refresh_seconds(&self) -> u64 {
        self.refresh_seconds.clamp(10, 300) as u64
    }

    /// 从 JSON 反序列化并执行容错与一次性版本迁移：
    /// - 自动剥离顶层值为 `null` 的字段（兼容原版 C# 输出的 `"LowBatteryColor": null` / `"ChargingColor": null` 等，
    ///   避免 `serde_json` 因显式 `null` 拒绝反序列化而退回出厂默认配置）；
    /// - v7/v8 -> v9 将旧默认 "ring" 升级为带完整点击范围的 "capsule"；
    /// - 清理旧版 C# 不兼容格式的 SelectedDeviceIds（如 `instance-*` / `ble-*`），
    ///   避免老用户升级后所有已识别设备被过滤掉而任务栏只显示 `—`；
    /// - 用户在 v9 下手动选择的样式与设备筛选将被持久化保留，不再覆盖。
    pub fn from_json_str(text: &str) -> Result<Self, serde_json::Error> {
        let mut raw: serde_json::Value = serde_json::from_str(text)?;
        if let Some(obj) = raw.as_object_mut() {
            obj.retain(|_, v| !v.is_null());
        }
        let mut parsed: Self = serde_json::from_value(raw)?;
        if parsed.version < 9 {
            if parsed.taskbar_style.eq_ignore_ascii_case("ring")
                || parsed.taskbar_style.trim().is_empty()
            {
                parsed.taskbar_style = "capsule".to_string();
            }
            parsed.selected_device_ids.retain(|id| {
                let low = id.trim().to_ascii_lowercase();
                !low.starts_with("instance-") && !low.starts_with("ble-")
            });
            parsed.version = 9;
        }
        Ok(parsed)
    }
}

#[cfg(windows)]
mod hkcu_backup {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    const HKEY_CURRENT_USER: isize = -2147483647; // 0x80000001u32 as isize
    const KEY_READ: u32 = 0x20019;
    const KEY_SET_VALUE: u32 = 0x0002;
    const REG_SZ: u32 = 1;
    const SUBKEY: &str = r"Software\MouseDock";
    const VALUE_NAME: &str = "SettingsJson";

    #[link(name = "advapi32")]
    extern "system" {
        fn RegCreateKeyExW(
            hkey: isize,
            subkey: *const u16,
            reserved: u32,
            class: *const u16,
            options: u32,
            sam: u32,
            security: *const u8,
            result: *mut isize,
            disposition: *mut u32,
        ) -> i32;
        fn RegOpenKeyExW(
            hkey: isize,
            subkey: *const u16,
            options: u32,
            sam: u32,
            result: *mut isize,
        ) -> i32;
        fn RegSetValueExW(
            hkey: isize,
            value_name: *const u16,
            reserved: u32,
            kind: u32,
            data: *const u8,
            cb_data: u32,
        ) -> i32;
        fn RegQueryValueExW(
            hkey: isize,
            value_name: *const u16,
            reserved: *mut u32,
            kind: *mut u32,
            data: *mut u8,
            cb_data: *mut u32,
        ) -> i32;
        fn RegCloseKey(hkey: isize) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    pub fn write_json(json: &str) -> Result<(), String> {
        let sub_w = wide(SUBKEY);
        let val_w = wide(VALUE_NAME);
        let data_w = wide(json);
        let mut hkey: isize = 0;
        unsafe {
            let rc = RegCreateKeyExW(
                HKEY_CURRENT_USER,
                sub_w.as_ptr(),
                0,
                std::ptr::null(),
                0,
                KEY_SET_VALUE,
                std::ptr::null(),
                &mut hkey,
                std::ptr::null_mut(),
            );
            if rc != 0 {
                return Err(format!("打开用户注册表失败 (code {rc})"));
            }
            let cb = (data_w.len() * std::mem::size_of::<u16>()) as u32;
            let rc2 = RegSetValueExW(
                hkey,
                val_w.as_ptr(),
                0,
                REG_SZ,
                data_w.as_ptr() as *const u8,
                cb,
            );
            let _ = RegCloseKey(hkey);
            if rc2 != 0 {
                return Err(format!("写入用户注册表失败 (code {rc2})"));
            }
        }
        Ok(())
    }

    pub fn read_json() -> Option<String> {
        let sub_w = wide(SUBKEY);
        let val_w = wide(VALUE_NAME);
        let mut hkey: isize = 0;
        unsafe {
            if RegOpenKeyExW(HKEY_CURRENT_USER, sub_w.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
                return None;
            }
            let mut kind = 0u32;
            let mut cb = 0u32;
            let rc = RegQueryValueExW(
                hkey,
                val_w.as_ptr(),
                std::ptr::null_mut(),
                &mut kind,
                std::ptr::null_mut(),
                &mut cb,
            );
            if rc != 0 || kind != REG_SZ || cb < 2 || cb > 512 * 1024 {
                let _ = RegCloseKey(hkey);
                return None;
            }
            let mut buf = vec![0u16; (cb as usize + 1) / 2];
            let mut cb2 = (buf.len() * 2) as u32;
            let rc2 = RegQueryValueExW(
                hkey,
                val_w.as_ptr(),
                std::ptr::null_mut(),
                &mut kind,
                buf.as_mut_ptr() as *mut u8,
                &mut cb2,
            );
            let _ = RegCloseKey(hkey);
            if rc2 != 0 {
                return None;
            }
            let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            String::from_utf16(&buf[..n]).ok()
        }
    }
}

#[cfg(not(windows))]
mod hkcu_backup {
    pub fn write_json(_json: &str) -> Result<(), String> {
        Err("non-windows".into())
    }
    pub fn read_json() -> Option<String> {
        None
    }
}

/// 配置文件目录解析与原子读写，兼容 `MOUSEDOCK_DATA_DIR` 与 `test-portable.flag`。
#[derive(Debug, Clone)]
pub struct SettingsStore {
    dir: PathBuf,
    portable_test: bool,
}

impl SettingsStore {
    pub fn detect() -> Self {
        if let Ok(override_dir) = std::env::var("MOUSEDOCK_DATA_DIR") {
            if !override_dir.trim().is_empty() {
                return Self {
                    dir: PathBuf::from(override_dir),
                    portable_test: true,
                };
            }
        }

        if let Ok(exe) = std::env::current_exe() {
            if let Some(parent) = exe.parent() {
                if parent.join("test-portable.flag").exists() {
                    return Self {
                        dir: parent.join("data"),
                        portable_test: true,
                    };
                }
            }
        }

        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        Self {
            dir: base.join("MouseDock"),
            portable_test: false,
        }
    }

    pub fn from_dir(dir: PathBuf, portable_test: bool) -> Self {
        Self { dir, portable_test }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn file_path(&self) -> PathBuf {
        self.dir.join("settings.json")
    }

    pub fn is_test_profile(&self) -> bool {
        self.portable_test
    }

    fn fallback_file_paths(&self) -> Vec<PathBuf> {
        if self.portable_test {
            return Vec::new();
        }
        let mut list = Vec::new();
        // 优先尝试程序所在目录（例如 D 盘目录通常不被安全软件的 C:\Users\AppData 规则拦截）
        if let Ok(exe) = std::env::current_exe() {
            if let Some(parent) = exe.parent() {
                list.push(parent.join("mousedock-settings.json"));
            }
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            list.push(local.join("MouseDock").join("settings-rust.json"));
        }
        list
    }

    pub fn load(&self) -> (AppSettings, bool) {
        let mut candidates: Vec<(u64, u8, AppSettings)> = Vec::new();

        // 优先级权重（saved_at_unix 相同时）：主文件 3 > LocalAppData/同级 2 > 注册表 1
        if let Ok(text) = fs::read_to_string(self.file_path()) {
            if let Ok(parsed) = AppSettings::from_json_str(&text) {
                candidates.push((parsed.saved_at_unix, 3, parsed));
            }
        }
        for fb in self.fallback_file_paths() {
            if let Ok(text) = fs::read_to_string(&fb) {
                if let Ok(parsed) = AppSettings::from_json_str(&text) {
                    candidates.push((parsed.saved_at_unix, 2, parsed));
                }
            }
        }
        if !self.portable_test {
            if let Some(text) = hkcu_backup::read_json() {
                if let Ok(parsed) = AppSettings::from_json_str(&text) {
                    candidates.push((parsed.saved_at_unix, 1, parsed));
                }
            }
        }

        if let Some((_, _, best)) = candidates
            .into_iter()
            .max_by_key(|(ts, prio, _)| (*ts, *prio))
        {
            return (best, true);
        }
        (AppSettings::default(), false)
    }

    fn write_json_file(path: &Path, json: &str) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败: {e}"))?;
        }
        let tmp = path.with_extension(format!(
            "{}.{}.tmp",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        if let Err(tmp_err) = fs::write(&tmp, json) {
            return fs::write(path, json).map_err(|direct_err| {
                format!("写入配置失败: {tmp_err} / 直接写入亦失败: {direct_err}")
            });
        }
        if let Err(err) = fs::rename(&tmp, path) {
            let _ = fs::remove_file(path);
            if let Err(err2) = fs::rename(&tmp, path) {
                let _ = fs::remove_file(&tmp);
                return fs::write(path, json).map_err(|direct_err| {
                    format!("替换配置文件失败: {err} / {err2} / {direct_err}")
                });
            }
        }
        Ok(())
    }

    /// 多级防丢持久化：
    /// 1. 优先写主配置 `%APPDATA%\MouseDock\settings.json`；
    /// 2. 若安全软件（如 360 主动防御）拦截 `AppData\Roaming` 写入（os error 5），自动回退至
    ///    `%LOCALAPPDATA%\MouseDock\settings-rust.json` 与程序同级文件；
    /// 3. 非便携模式下同时镜像保存一份到当前用户注册表 `HKCU\Software\MouseDock\SettingsJson`，
    ///    保证无论 EXE 更新或更换位置，所有用户设置 100% 永不丢失。
    pub fn try_save(&self, settings: &AppSettings) -> Result<(), String> {
        let mut stamped = settings.clone();
        stamped.saved_at_unix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(1)
            .max(1);
        let json = serde_json::to_string_pretty(&stamped)
            .map_err(|e| format!("序列化配置失败: {e}"))?;

        let mut any_ok = false;
        let mut last_err = String::new();

        match Self::write_json_file(&self.file_path(), &json) {
            Ok(()) => any_ok = true,
            Err(e) => {
                last_err = e;
                for fb in self.fallback_file_paths() {
                    if Self::write_json_file(&fb, &json).is_ok() {
                        any_ok = true;
                        break;
                    }
                }
            }
        }

        if !self.portable_test {
            if hkcu_backup::write_json(&json).is_ok() {
                any_ok = true;
            }
        }

        if any_ok {
            Ok(())
        } else {
            Err(last_err)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_legacy_csharp_settings_and_ignores_pet_fields() {
        let legacy_json = r#"{
            "Version": 7,
            "SurfaceMode": "pet",
            "DesktopPetEnabled": true,
            "DesktopPetCharacter": "keqing",
            "LowBatteryWarn": 25,
            "SafeMode": true,
            "DeviceNames": { "id-1": "主力鼠标" }
        }"#;
        let parsed: AppSettings = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(parsed.low_battery_warn, 25);
        assert!(parsed.safe_mode);
        assert_eq!(
            parsed.device_names.get("id-1").map(String::as_str),
            Some("主力鼠标")
        );
        // 已移除的 "pet" 自动回落到任务栏胶囊模式
        assert_eq!(parsed.resolved_surface_mode(), SurfaceMode::Taskbar);
    }

    #[test]
    fn upgrades_v8_default_ring_to_capsule_once_and_respects_v9_choice() {
        let v8_loaded = AppSettings::from_json_str(
            r#"{
                "Version": 7,
                "TaskbarStyle": "ring",
                "SelectedDeviceIds": ["ble-c791bae134c0", "instance-14dd4a9523d4c55a7b7b18fb"]
            }"#,
        )
        .unwrap();
        assert_eq!(v8_loaded.version, 9);
        assert_eq!(v8_loaded.resolved_taskbar_style(), TaskbarStyle::Capsule);
        assert!(v8_loaded.selected_device_ids.is_empty());

        let v9_loaded =
            AppSettings::from_json_str(r#"{ "Version": 9, "TaskbarStyle": "ring" }"#).unwrap();
        assert_eq!(v9_loaded.version, 9);
        assert_eq!(v9_loaded.resolved_taskbar_style(), TaskbarStyle::Ring);
    }

    #[test]
    fn loads_legacy_csharp_settings_with_explicit_null_colors_and_fields() {
        let real_legacy = r#"{
            "Version": 7,
            "ThemeId": "pine",
            "LowBatteryColor": null,
            "ChargingColor": null,
            "TaskbarTextColor": null,
            "TaskbarStyle": "ring",
            "LowBatteryWarn": 10,
            "AlwaysOnTop": true
        }"#;
        let parsed = AppSettings::from_json_str(real_legacy).unwrap();
        assert_eq!(parsed.theme_id, "pine");
        assert_eq!(parsed.low_battery_warn, 10);
        assert!(parsed.low_battery_color.is_empty());
        assert!(parsed.charging_color.is_empty());
        assert!(parsed.always_on_top);
    }

    #[test]
    fn portable_store_round_trip_persists_changes() {
        let base = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(std::env::temp_dir);
        let dir = base.join(format!("mousedock-settings-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = SettingsStore::from_dir(dir.clone(), true);
        let mut s = AppSettings::default();
        s.theme_id = "cloud".into();
        s.taskbar_bg_opacity = 25;
        s.taskbar_item_gap = -4;
        store.try_save(&s).unwrap();
        let (loaded, found) = store.load();
        assert!(found);
        assert_eq!(loaded.theme_id, "cloud");
        assert_eq!(loaded.taskbar_bg_opacity, 25);
        assert_eq!(loaded.taskbar_item_gap, -4);
        assert!(loaded.saved_at_unix > 0);
        let _ = fs::remove_dir_all(&dir);
    }
}
