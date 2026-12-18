//! Mô hình thống kê reroll TFT (T-1): chỉ gồm 2 loại — mất 2 vàng và miễn phí.

use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Giá một lượt reroll mất tiền trong TFT hiện tại (T-1).
pub const PAID_ROLL_GOLD: u32 = 2;

/// Phân loại một lượt reroll đã xác nhận.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RollKind {
    /// Roll mất 2 vàng.
    Paid,
    /// Roll miễn phí (0 vàng).
    Free,
}

impl RollKind {
    /// Chi phí vàng của lượt roll này.
    pub const fn gold_cost(self) -> u32 {
        match self {
            Self::Paid => PAID_ROLL_GOLD,
            Self::Free => 0,
        }
    }
}

/// Bộ đếm reroll của một trận đang diễn ra.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RollStats {
    pub paid_rolls: u32,
    pub free_rolls: u32,
}

impl RollStats {
    /// Tổng số lượt đã roll (mất tiền + miễn phí).
    pub const fn total_rolls(&self) -> u32 {
        self.paid_rolls.saturating_add(self.free_rolls)
    }

    /// Tổng lượng vàng đã tiêu cho reroll.
    pub const fn gold_spent(&self) -> u32 {
        self.paid_rolls.saturating_mul(PAID_ROLL_GOLD)
    }

    /// Ghi nhận thêm một lượt roll.
    pub fn record(&mut self, kind: RollKind) {
        match kind {
            RollKind::Paid => self.paid_rolls = self.paid_rolls.saturating_add(1),
            RollKind::Free => self.free_rolls = self.free_rolls.saturating_add(1),
        }
    }

    /// Đặt lại toàn bộ bộ đếm về 0.
    pub fn reset(&mut self) {
        self.paid_rolls = 0;
        self.free_rolls = 0;
    }
}

/// Bản ghi một trận TFT đã lưu vào lịch sử.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchRecord {
    pub finished_at_unix: u64,
    pub paid_rolls: u32,
    pub free_rolls: u32,
}

impl MatchRecord {
    /// Tạo bản ghi từ bộ đếm hiện tại với mốc thời gian hiện hành (UTC unix seconds).
    pub fn from_stats(stats: RollStats) -> Self {
        let finished_at_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        Self {
            finished_at_unix,
            paid_rolls: stats.paid_rolls,
            free_rolls: stats.free_rolls,
        }
    }

    pub const fn total_rolls(&self) -> u32 {
        self.paid_rolls.saturating_add(self.free_rolls)
    }

    pub const fn gold_spent(&self) -> u32 {
        self.paid_rolls.saturating_mul(PAID_ROLL_GOLD)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_record_and_reset() {
        let mut stats = RollStats::default();
        assert_eq!(stats.total_rolls(), 0);
        assert_eq!(stats.gold_spent(), 0);

        stats.record(RollKind::Paid);
        stats.record(RollKind::Paid);
        stats.record(RollKind::Free);

        assert_eq!(stats.paid_rolls, 2);
        assert_eq!(stats.free_rolls, 1);
        assert_eq!(stats.total_rolls(), 3);
        assert_eq!(stats.gold_spent(), 4);

        stats.reset();
        assert_eq!(stats, RollStats::default());
    }

    #[test]
    fn match_record_computes_totals() {
        let record = MatchRecord {
            finished_at_unix: 1_760_000_000,
            paid_rolls: 18,
            free_rolls: 5,
        };
        assert_eq!(record.total_rolls(), 23);
        assert_eq!(record.gold_spent(), 36);
    }
}
