//! Máy trạng thái xác nhận reroll với cơ chế debounce chống đếm đúp.

use std::time::{Duration, Instant};

use tft_overlay_core::stats::RollKind;

use crate::RgbaImage;
use crate::diff::is_shop_changed;
use crate::refresh::classify_refresh_button;

/// Khoảng cách tối thiểu giữa hai cú roll liên tiếp để tránh đếm đúp do giữ phím / double-click.
pub const DEFAULT_DEBOUNCE: Duration = Duration::from_millis(220);

/// Ảnh chụp trạng thái HUD ngay trước và sau một cú trigger reroll.
#[derive(Debug, Clone)]
pub struct RollSample {
    pub refresh_before: RgbaImage,
    pub shop_before: RgbaImage,
    pub shop_after: RgbaImage,
}

#[derive(Debug)]
pub struct RollDetector {
    debounce: Duration,
    last_roll_at: Option<Instant>,
}

impl Default for RollDetector {
    fn default() -> Self {
        Self::new(DEFAULT_DEBOUNCE)
    }
}

impl RollDetector {
    pub const fn new(debounce: Duration) -> Self {
        Self {
            debounce,
            last_roll_at: None,
        }
    }

    /// Đánh giá một mẫu chụp trước/sau trigger tại mốc thời gian `now`.
    /// Trả `Some(RollKind)` nếu shop thực sự thay đổi và không nằm trong khoảng debounce.
    pub fn evaluate(&mut self, sample: &RollSample, now: Instant) -> Option<RollKind> {
        if let Some(prev) = self.last_roll_at
            && now.saturating_duration_since(prev) < self.debounce
        {
            return None;
        }
        if !is_shop_changed(&sample.shop_before, &sample.shop_after) {
            return None;
        }
        let kind = classify_refresh_button(&sample.refresh_before);
        self.last_roll_at = Some(now);
        Some(kind)
    }

    pub fn reset(&mut self) {
        self.last_roll_at = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paid_button() -> RgbaImage {
        let mut img = RgbaImage::new_solid(80, 30, [20, 30, 45, 255]);
        for px in img.pixels.as_chunks_mut::<4>().0.iter_mut().take(120) {
            px.copy_from_slice(&[230, 185, 40, 255]);
        }
        img
    }

    fn free_button() -> RgbaImage {
        let mut img = RgbaImage::new_solid(80, 30, [20, 30, 45, 255]);
        for px in img.pixels.as_chunks_mut::<4>().0.iter_mut().take(200) {
            px.copy_from_slice(&[40, 215, 190, 255]);
        }
        img
    }

    #[test]
    fn detector_distinguishes_paid_free_and_debounces() {
        let mut detector = RollDetector::default();
        let t0 = Instant::now();

        let shop_a = RgbaImage::new_solid(100, 20, [20, 20, 20, 255]);
        let shop_b = RgbaImage::new_solid(100, 20, [160, 120, 80, 255]);

        // Bấm hụt (shop không đổi) => None.
        let miss = RollSample {
            refresh_before: paid_button(),
            shop_before: shop_a.clone(),
            shop_after: shop_a.clone(),
        };
        assert_eq!(detector.evaluate(&miss, t0), None);

        // Roll mất tiền => Paid.
        let paid = RollSample {
            refresh_before: paid_button(),
            shop_before: shop_a.clone(),
            shop_after: shop_b.clone(),
        };
        assert_eq!(detector.evaluate(&paid, t0), Some(RollKind::Paid));

        // Bấm lại sau 100ms (trong ngưỡng debounce 220ms) => bị chặn.
        assert_eq!(
            detector.evaluate(&paid, t0 + Duration::from_millis(100)),
            None
        );

        // Roll miễn phí sau 300ms => Free.
        let free = RollSample {
            refresh_before: free_button(),
            shop_before: shop_b,
            shop_after: shop_a,
        };
        assert_eq!(
            detector.evaluate(&free, t0 + Duration::from_millis(300)),
            Some(RollKind::Free)
        );
    }
}
