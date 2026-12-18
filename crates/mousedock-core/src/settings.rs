use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::{SurfaceMode, TaskbarStyle};

/// 持久化配置（字段名与原 C# %APPDATA%\MouseDock\settings.json 保持兼容，
/// 忽略已移除的桌宠/壁纸/角色大图字段，反序列化不报错）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct AppSettings {
    pub version: u32,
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

    pub fn normalized_refresh_seconds(&self) -> u64 {
        self.refresh_seconds.clamp(10, 300) as u64
    }

    /// 从 JSON 反序列化并执行一次性版本迁移：
    /// v8 -> v9 将旧默认 "ring" 升级为带完整点击范围的 "capsule"，
    /// 用户在 v9 下手动选择的样式将被持久化保留，不再覆盖。
    pub fn from_json_str(text: &str) -> Result<Self, serde_json::Error> {
        let mut parsed: Self = serde_json::from_str(text)?;
        if parsed.version < 9 {
            if parsed.taskbar_style.eq_ignore_ascii_case("ring")
                || parsed.taskbar_style.trim().is_empty()
            {
                parsed.taskbar_style = "capsule".to_string();
            }
            parsed.version = 9;
        }
        Ok(parsed)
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

    pub fn load(&self) -> (AppSettings, bool) {
        let path = self.file_path();
        if let Ok(text) = fs::read_to_string(&path) {
            if let Ok(parsed) = AppSettings::from_json_str(&text) {
                return (parsed, true);
            }
        }
        (AppSettings::default(), false)
    }

    /// 原子写盘（临时文件 + rename），返回真实写入结果。
    pub fn try_save(&self, settings: &AppSettings) -> Result<(), String> {
        fs::create_dir_all(&self.dir).map_err(|e| format!("创建配置目录失败: {e}"))?;
        let path = self.file_path();
        let tmp = self.dir.join(format!(
            "settings.{}.{}.tmp",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let json =
            serde_json::to_string_pretty(settings).map_err(|e| format!("序列化配置失败: {e}"))?;
        fs::write(&tmp, json).map_err(|e| format!("写入临时配置失败: {e}"))?;
        if let Err(err) = fs::rename(&tmp, &path) {
            // Windows 上若目标已存在，先删除旧文件或回退覆盖写入
            let _ = fs::remove_file(&path);
            if let Err(err2) = fs::rename(&tmp, &path) {
                let _ = fs::remove_file(&tmp);
                return Err(format!("替换配置文件失败: {err} / {err2}"));
            }
        }
        Ok(())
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
        let v8_loaded =
            AppSettings::from_json_str(r#"{ "Version": 8, "TaskbarStyle": "ring" }"#).unwrap();
        assert_eq!(v8_loaded.version, 9);
        assert_eq!(v8_loaded.resolved_taskbar_style(), TaskbarStyle::Capsule);

        let v9_loaded =
            AppSettings::from_json_str(r#"{ "Version": 9, "TaskbarStyle": "ring" }"#).unwrap();
        assert_eq!(v9_loaded.version, 9);
        assert_eq!(v9_loaded.resolved_taskbar_style(), TaskbarStyle::Ring);
    }
}
