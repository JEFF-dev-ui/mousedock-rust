use std::collections::HashMap;

use crate::model::BatteryReading;

/// 连续两次同型有效帧确认器。
///
/// 对应 ARCHITECTURE.md 约定：
/// 多数品牌读取器要求连续两次一致回应才落库，单次回包只进诊断，避免偶发脏帧误报。
#[derive(Debug, Default)]
pub struct FrameConsensus {
    pending: HashMap<String, (u8, bool)>,
    confirmed: HashMap<String, BatteryReading>,
}

impl FrameConsensus {
    pub fn new() -> Self {
        Self::default()
    }

    /// 提交一次候选有效帧。只有连续两次 `(level, charging)` 完全一致时才返回 `Some(confirmed)`。
    pub fn observe(&mut self, device_key: &str, candidate: BatteryReading) -> Option<BatteryReading> {
        let pair = (candidate.level, candidate.charging);
        if let Some(&prev) = self.pending.get(device_key) {
            if prev == pair {
                self.confirmed.insert(device_key.to_string(), candidate);
                return Some(candidate);
            }
        }
        self.pending.insert(device_key.to_string(), pair);
        None
    }

    /// 若该设备已通过双帧确认，直接返回确认值；否则不伪造数据。
    pub fn confirmed(&self, device_key: &str) -> Option<BatteryReading> {
        self.confirmed.get(device_key).copied()
    }

    pub fn forget(&mut self, device_key: &str) {
        self.pending.remove(device_key);
        self.confirmed.remove(device_key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_two_identical_frames_before_confirming() {
        let mut c = FrameConsensus::new();
        let r1 = BatteryReading::verified(72, false).unwrap();
        assert!(c.observe("dev1", r1).is_none());
        assert!(c.confirmed("dev1").is_none());

        let r2 = BatteryReading::verified(72, false).unwrap();
        assert_eq!(c.observe("dev1", r2), Some(r2));
        assert_eq!(c.confirmed("dev1"), Some(r2));
    }

    #[test]
    fn rejects_jitter_between_frames() {
        let mut c = FrameConsensus::new();
        assert!(c
            .observe("dev1", BatteryReading::verified(72, false).unwrap())
            .is_none());
        assert!(c
            .observe("dev1", BatteryReading::verified(73, false).unwrap())
            .is_none());
        assert!(c.confirmed("dev1").is_none());
    }
}
