use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::BatteryReading;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedEntry {
    level: u8,
    estimated: bool,
    #[serde(default)]
    reader: String,
}

/// 跨轮次/跨进程物理实例电量缓存（兼容设备休眠时顶上上次有效值并显式标 `stale = true`）。
#[derive(Debug, Default)]
pub struct BatteryCache {
    path: Option<PathBuf>,
    fallback_path: Option<PathBuf>,
    entries: BTreeMap<String, CachedEntry>,
}

impl BatteryCache {
    pub fn load_from_dir(dir: &Path) -> Self {
        let path = dir.join("battery-cache-rust.json");
        let fallback_path = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .map(|p| p.join("battery-cache-rust.json"))
            .filter(|fb| fb != &path)
            .or_else(|| {
                std::env::var_os("LOCALAPPDATA")
                    .map(PathBuf::from)
                    .map(|p| p.join("MouseDock").join("battery-cache-rust.json"))
                    .filter(|fb| fb != &path)
            });
        let entries = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<BTreeMap<String, CachedEntry>>(&s).ok())
            .or_else(|| {
                fallback_path
                    .as_ref()
                    .and_then(|fb| fs::read_to_string(fb).ok())
                    .and_then(|s| serde_json::from_str::<BTreeMap<String, CachedEntry>>(&s).ok())
            })
            .unwrap_or_default();
        Self {
            path: Some(path),
            fallback_path,
            entries,
        }
    }

    pub fn record(&mut self, device_id: &str, reading: BatteryReading) {
        self.record_with_reader(device_id, reading, None);
    }

    pub fn record_with_reader(
        &mut self,
        device_id: &str,
        reading: BatteryReading,
        reader: Option<&str>,
    ) {
        if reading.stale || reading.level > 100 {
            return;
        }
        let prev_reader = self
            .entries
            .get(device_id)
            .map(|e| e.reader.clone())
            .unwrap_or_default();
        let next_reader = reader
            .filter(|r| !r.is_empty() && *r != "None")
            .map(String::from)
            .unwrap_or(prev_reader);
        let next = CachedEntry {
            level: reading.level,
            estimated: reading.estimated,
            reader: next_reader,
        };
        let changed = self
            .entries
            .get(device_id)
            .map(|old| {
                old.level != next.level
                    || old.estimated != next.estimated
                    || old.reader != next.reader
            })
            .unwrap_or(true);
        if changed {
            self.entries.insert(device_id.to_string(), next);
            self.save();
        }
    }

    /// 返回该物理实例上次成功读到电量所用的读取器名称（用于下次启动/重连优先直达）。
    pub fn hint_reader(&self, device_id: &str) -> Option<&str> {
        self.entries
            .get(device_id)
            .map(|e| e.reader.as_str())
            .filter(|r| !r.is_empty() && *r != "None")
    }

    /// 休眠兜底读数：强制标记 `stale = true` 且 `charging = false`，绝不冒充新鲜实时值。
    pub fn fallback_stale(&self, device_id: &str) -> Option<BatteryReading> {
        let e = self.entries.get(device_id)?;
        if e.level > 100 {
            return None;
        }
        Some(BatteryReading {
            level: e.level,
            charging: false,
            stale: true,
            estimated: e.estimated,
        })
    }

    pub fn forget(&mut self, device_id: &str) {
        if self.entries.remove(device_id).is_some() {
            self.save();
        }
    }

    fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        let Ok(json) = serde_json::to_string_pretty(&self.entries) else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if fs::write(path, &json).is_err() {
            if let Some(fb) = &self.fallback_path {
                if let Some(parent) = fb.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let _ = fs::write(fb, &json);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_marks_stale_and_clears_charging() {
        let mut cache = BatteryCache::default();
        cache.record("dev-a", BatteryReading::verified(77, true).unwrap());
        let stale = cache.fallback_stale("dev-a").unwrap();
        assert_eq!(stale.level, 77);
        assert!(stale.stale);
        assert!(!stale.charging);
    }

    #[test]
    fn records_and_returns_reader_hint_while_ignoring_none() {
        let mut cache = BatteryCache::default();
        cache.record_with_reader(
            "dev-b",
            BatteryReading::verified(92, false).unwrap(),
            Some("MchoseK87"),
        );
        assert_eq!(cache.hint_reader("dev-b"), Some("MchoseK87"));

        // 再次写入 None 或 "None" 不会覆盖掉已记住的有效读取器
        cache.record_with_reader(
            "dev-b",
            BatteryReading::verified(90, false).unwrap(),
            Some("None"),
        );
        assert_eq!(cache.hint_reader("dev-b"), Some("MchoseK87"));
    }
}
