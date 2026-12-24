//! Lưu trữ lịch sử các trận TFT gần đây (`history.json`).

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::stats::{MatchRecord, RollStats};

/// Số bản ghi trận tối đa giữ trong lịch sử.
pub const MAX_HISTORY_RECORDS: usize = 50;

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MatchHistory {
    pub records: Vec<MatchRecord>,
}

impl MatchHistory {
    /// Thêm bản ghi trận mới lên đầu danh sách (bỏ qua nếu trận chưa roll lần nào).
    pub fn push_stats(&mut self, stats: RollStats) -> bool {
        if stats.total_rolls() == 0 {
            return false;
        }
        self.push_record(MatchRecord::from_stats(stats));
        true
    }

    pub fn push_record(&mut self, record: MatchRecord) {
        self.records.insert(0, record);
        if self.records.len() > MAX_HISTORY_RECORDS {
            self.records.truncate(MAX_HISTORY_RECORDS);
        }
    }

    /// Trung bình lượng vàng tiêu cho reroll trên mỗi trận đã lưu.
    pub fn average_gold_spent(&self) -> f32 {
        if self.records.is_empty() {
            return 0.0;
        }
        let sum: u64 = self.records.iter().map(|r| u64::from(r.gold_spent())).sum();
        sum as f32 / self.records.len() as f32
    }

    /// Xoá một trận theo vị trí trong danh sách.
    pub fn remove(&mut self, index: usize) {
        if index < self.records.len() {
            self.records.remove(index);
        }
    }

    pub fn clear(&mut self) {
        self.records.clear();
    }
}

pub fn load(path: &Path) -> Result<MatchHistory, String> {
    if !path.exists() {
        return Ok(MatchHistory::default());
    }
    let raw = fs::read_to_string(path).map_err(|e| format!("read history: {e}"))?;
    serde_json::from_str(&raw).map_err(|e| format!("parse history: {e}"))
}

pub fn save(path: &Path, history: &MatchHistory) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create history dir: {e}"))?;
    }
    let json = serde_json::to_string_pretty(history).map_err(|e| format!("serialize history: {e}"))?;
    fs::write(path, json).map_err(|e| format!("write history: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_ignores_empty_match_and_computes_avg() {
        let mut h = MatchHistory::default();
        assert!(!h.push_stats(RollStats::default()));
        assert!(h.records.is_empty());

        h.push_record(MatchRecord {
            finished_at_unix: 100,
            paid_rolls: 10,
            free_rolls: 2,
        });
        h.push_record(MatchRecord {
            finished_at_unix: 200,
            paid_rolls: 20,
            free_rolls: 0,
        });
        assert_eq!(h.records.len(), 2);
        assert_eq!(h.records[0].finished_at_unix, 200);
        assert!((h.average_gold_spent() - 30.0).abs() < 0.01);
        h.remove(5);
        h.remove(0);
        assert_eq!(h.records.len(), 1);
        assert_eq!(h.records[0].finished_at_unix, 100);
    }
}
