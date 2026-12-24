//! Đếm reroll: ghép từng lần shop đổi thấy trên màn hình với hàng đợi cú bấm D / click nút Đổi lại.
//!
//! Shop chỉ đổi sau khi server trả lời (vài chục tới vài trăm ms), nên không so ảnh ở một mốc cố định sau cú bấm: cú bấm
//! vào hàng đợi, mỗi lần shop đổi lấy ra một cú. Bấm liên thanh thì các cú chờ nhau trong hàng, không cú nào cắt cú nào.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use tft_overlay_core::stats::RollKind;

use crate::RgbaImage;
use crate::refresh::{classify_refresh_button, is_refresh_button_enabled, is_refresh_button_visible};
use crate::shop::{ShopPrint, SlotChanges};

/// Cú bấm quá hạn này mà shop chưa đổi ⇒ bấm hụt (hết tiền, đang gõ chat).
const PRESS_TTL: Duration = Duration::from_millis(1500);
/// Số ô phải hiện tướng khác để coi là cả shop đã làm mới (roll có thể ra lại đúng tướng cũ ở một hai ô).
const MIN_REFILLED_SLOTS: usize = 3;
/// Một hai ô đổi lẻ được giữ lại chừng này để chờ các ô còn lại lật xong.
const PARTIAL_HOLD: Duration = Duration::from_millis(300);

struct Baseline {
    shop: ShopPrint,
    /// Nút Đổi lại khi shop này còn trên màn: giá của cú roll kế tiếp.
    refresh: RgbaImage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Observation {
    Unchanged,
    /// Một lượt roll thật.
    Roll(RollKind),
    /// Shop đổi cả dải mà không có cú bấm nào (đầu vòng tự làm mới).
    AutoRefresh,
}

#[derive(Default)]
pub struct RollTracker {
    baseline: Option<Baseline>,
    previous: Option<ShopPrint>,
    partial_since: Option<Instant>,
    presses: VecDeque<Instant>,
    count_without_press: bool,
    last_price_tag: Option<RgbaImage>,
}

impl RollTracker {
    /// Chỉ bật khi đã chắc hệ thống không giao phím / chuột cho ta: đếm mọi lần shop đổi, kể cả shop đầu vòng.
    pub fn set_count_without_press(&mut self, enabled: bool) {
        self.count_without_press = enabled;
    }

    /// Ảnh nút đã dùng để tính giá ở lần shop đổi gần nhất (bản debug ghi lại để đối chiếu).
    #[cfg(all(debug_assertions, target_os = "windows"))]
    pub fn last_price_tag(&self) -> Option<&RgbaImage> {
        self.last_price_tag.as_ref()
    }

    pub fn press(&mut self, now: Instant) {
        self.presses.push_back(now);
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Nhận một khung hình (shop + nút Đổi lại chụp cùng lúc).
    pub fn observe(&mut self, shop: &RgbaImage, refresh: &RgbaImage, now: Instant) -> Observation {
        let Some(current) = ShopPrint::read(shop) else {
            return Observation::Unchanged;
        };
        let Some(previous) = self.previous.replace(current.clone()) else {
            return Observation::Unchanged;
        };
        while self.presses.front().is_some_and(|at| now.saturating_duration_since(*at) > PRESS_TTL) {
            self.presses.pop_front();
        }

        // Không thấy nút (kéo tướng đi bán, chuyển cảnh, loading) ⇒ giữ nguyên mốc. Rê chuột làm nút sáng lên cũng có thể
        // trượt phép thử này, nên vừa có cú bấm thì vẫn xét tiếp.
        let visible = is_refresh_button_visible(refresh);
        if !visible && self.presses.is_empty() {
            return Observation::Unchanged;
        }
        let Some(baseline) = self.baseline.as_mut() else {
            if visible {
                self.baseline = Some(Baseline { shop: current, refresh: refresh.clone() });
            }
            return Observation::Unchanged;
        };

        let changes = current.settled_changes(&previous, &baseline.shop);
        if changes == SlotChanges::default() {
            self.partial_since = None;
            // Chỉ lấy lại ảnh nút khi không ô nào đang lật: giữa hoạt ảnh nút đã sang giá của cú sau.
            if visible && current.settled_changes(&current, &baseline.shop) == SlotChanges::default() {
                baseline.refresh = refresh.clone();
            }
            return Observation::Unchanged;
        }
        if (1..MIN_REFILLED_SLOTS).contains(&changes.refilled)
            && now.saturating_duration_since(*self.partial_since.get_or_insert(now)) < PARTIAL_HOLD
        {
            return Observation::Unchanged;
        }

        self.partial_since = None;
        baseline.shop = current;
        let price_tag = if visible {
            std::mem::replace(&mut baseline.refresh, refresh.clone())
        } else {
            baseline.refresh.clone()
        };
        if changes.refilled < MIN_REFILLED_SLOTS {
            return Observation::Unchanged;
        }
        let rolled = self.presses.pop_front().is_some()
            || (self.count_without_press && visible && is_refresh_button_enabled(&price_tag));
        let seen = if rolled {
            Observation::Roll(classify_refresh_button(&price_tag))
        } else {
            Observation::AutoRefresh
        };
        self.last_price_tag = Some(price_tag);
        seen
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shop::fake_shop;

    const FRAME: Duration = Duration::from_millis(16);

    use crate::refresh::{free_button as free, paid_button as paid};

    struct Sim {
        tracker: RollTracker,
        now: Instant,
        rolls: Vec<RollKind>,
        auto: usize,
    }

    impl Sim {
        fn new(input_blocked: bool) -> Self {
            let mut tracker = RollTracker::default();
            tracker.set_count_without_press(input_blocked);
            Self { tracker, now: Instant::now(), rolls: Vec::new(), auto: 0 }
        }

        fn show(&mut self, shop: [u32; 5], refresh: &RgbaImage, millis: u64) {
            let shop = fake_shop(shop, 1.0);
            let end = self.now + Duration::from_millis(millis);
            while self.now < end {
                match self.tracker.observe(&shop, refresh, self.now) {
                    Observation::Roll(kind) => self.rolls.push(kind),
                    Observation::AutoRefresh => self.auto += 1,
                    Observation::Unchanged => {}
                }
                self.now += FRAME;
            }
        }

        fn press(&mut self) {
            self.tracker.press(self.now);
        }
    }

    fn shop(seed: u32) -> [u32; 5] {
        std::array::from_fn(|i| seed * 10 + i as u32 + 1)
    }

    #[test]
    fn roll_is_counted_even_when_server_answers_late() {
        let mut sim = Sim::new(false);
        sim.show(shop(0), &paid(), 100);
        sim.press();
        sim.show(shop(0), &paid(), 400);
        sim.show(shop(1), &paid(), 600);
        assert_eq!(sim.rolls, [RollKind::Paid]);
    }

    #[test]
    fn rapid_rolls_are_all_counted() {
        let mut sim = Sim::new(false);
        sim.show(shop(0), &paid(), 100);
        // Bấm mỗi 80 ms, shop trả lời trễ hai nhịp.
        for i in 0..20u32 {
            sim.press();
            sim.show(shop(i.saturating_sub(1)), &paid(), 80);
        }
        sim.show(shop(19), &paid(), 80);
        sim.show(shop(20), &paid(), 80);
        assert_eq!(sim.rolls.len(), 20);
    }

    #[test]
    fn free_roll_uses_price_before_the_roll() {
        let mut sim = Sim::new(false);
        sim.show(shop(0), &free(), 100);
        sim.press();
        sim.show(shop(1), &paid(), 200);
        sim.press();
        sim.show(shop(2), &paid(), 200);
        assert_eq!(sim.rolls, [RollKind::Free, RollKind::Paid]);
    }

    #[test]
    fn round_start_refresh_without_press_is_not_a_roll() {
        let mut sim = Sim::new(false);
        sim.show(shop(0), &paid(), 100);
        sim.show(shop(1), &paid(), 200);
        assert_eq!((sim.rolls.len(), sim.auto), (0, 1));
    }

    #[test]
    fn missed_press_and_purchases_are_not_rolls() {
        let mut sim = Sim::new(false);
        sim.show([1, 2, 3, 4, 5], &paid(), 100);
        sim.press();
        sim.show([0, 2, 3, 4, 5], &paid(), 100);
        sim.show([0, 0, 0, 0, 0], &paid(), 100);
        assert_eq!((sim.rolls.len(), sim.auto), (0, 0));
        sim.press();
        sim.show([6, 7, 8, 9, 10], &paid(), 100);
        assert_eq!(sim.rolls.len(), 1);
    }

    #[test]
    fn slots_flipping_one_by_one_count_once() {
        let mut sim = Sim::new(false);
        sim.show([1, 2, 3, 4, 5], &paid(), 100);
        sim.press();
        sim.press();
        for step in 1..=5usize {
            let partly = std::array::from_fn(|i| if i < step { i as u32 + 11 } else { i as u32 + 1 });
            sim.show(partly, &paid(), 48);
        }
        sim.show([11, 12, 13, 14, 15], &paid(), 500);
        assert_eq!(sim.rolls.len(), 1);
    }

    #[test]
    fn hidden_button_freezes_the_shop() {
        let hidden = RgbaImage::new_solid(80, 30, [120, 90, 60, 255]);
        let mut sim = Sim::new(true);
        sim.show(shop(0), &paid(), 100);
        sim.show(shop(5), &hidden, 300);
        sim.show(shop(0), &paid(), 100);
        assert_eq!((sim.rolls.len(), sim.auto), (0, 0));
    }

    #[test]
    fn shop_changes_are_counted_when_input_is_blocked() {
        let mut sim = Sim::new(true);
        for i in 0..6 {
            sim.show(shop(i), &paid(), 100);
        }
        assert_eq!(sim.rolls.len(), 5);
    }
}
