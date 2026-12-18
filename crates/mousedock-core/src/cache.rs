use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::BatteryReading;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct CachedEntry {
    level: u8,
    estimated: bool,
}

/// 跨轮次/跨进程物理实例电量缓存（兼容设备休眠时顶上上次有效值并显式标 `stale = true`）。
#[derive(Debug, Default)]
pub struct BatteryCache {
    path: Option<PathBuf>,
    entries: BTreeMap<String, CachedEntry>,
}

impl BatteryCache {
    pub fn load_from_dir(dir: &Path) -> Self {
        let path = dir.join("battery-cache-rust.json");
        let entries = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<BTreeMap<String, CachedEntry>>(&s).ok())
            .unwrap_or_default();
        Self {
            path: Some(path),
            entries,
        }
    }

    pub fn record(&mut self, device_id: &str, reading: BatteryReading) {
        if reading.stale || reading.level > 100 {
            return;
        }
        let next = CachedEntry {
            level: reading.level,
            estimated: reading.estimated,
        };
        let changed = self
            .entries
            .get(device_id)
            .map(|old| old.level != next.level || old.estimated != next.estimated)
            .unwrap_or(true);
        if changed {
            self.entries.insert(device_id.to_string(), next);
            self.save();
        }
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
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.entries) {
            let _ = fs::write(path, json);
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
}
