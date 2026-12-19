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

    /// 从 JSON 反序列化并执行一次性版本迁移：
    /// - v7/v8 -> v9 将旧默认 "ring" 升级为带完整点击范围的 "capsule"；
    /// - 清理旧版 C# 不兼容格式的 SelectedDeviceIds（如 `instance-*` / `ble-*`），
    ///   避免老用户升级后所有已识别设备被过滤掉而任务栏只显示 `—`；
    /// - 用户在 v9 下手动选择的样式与设备筛选将被持久化保留，不再覆盖。
    pub fn from_json_str(text: &str) -> Result<Self, serde_json::Error> {
        let mut parsed: Self = serde_json::from_str(text)?;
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

    /// 原子写盘（优先临时文件 + rename；若安全软件拦截 `.tmp` 创建则自动回退直接覆写 `settings.json`）。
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
        if let Err(tmp_err) = fs::write(&tmp, &json) {
            // 部分环境/防护软件会禁止未签名程序新建 .tmp 文件，自动尝试直接覆写既有 settings.json
            return fs::write(&path, &json)
                .map_err(|direct_err| format!("写入配置失败: {tmp_err} / 直接写入亦失败: {direct_err}"));
        }
        if let Err(err) = fs::rename(&tmp, &path) {
            let _ = fs::remove_file(&path);
            if let Err(err2) = fs::rename(&tmp, &path) {
                let _ = fs::remove_file(&tmp);
                return fs::write(&path, &json)
                    .map_err(|direct_err| format!("替换配置文件失败: {err} / {err2} / {direct_err}"));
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
}
