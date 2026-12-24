//! Backend Windows: vòng lặp chụp HUD liên tục khi game foreground, ghép với phím / click thành sự kiện roll.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use tft_overlay_core::config::Config;

use crate::detector::{Observation, RollTracker};
use crate::lcu::MatchLifecycleTracker;
use crate::roi::{HudRois, compute_rois};
use crate::windows_capture::{capture_screen_rect, foreground_tft_rect};
use crate::windows_input::{self, HookSignal};
use crate::{Rect, RgbaImage, TrackerEvent, windows_lcu};

/// Nhịp chụp khi game đang mở: đủ dày để thấy từng shop khi bấm liên thanh.
const FRAME_INTERVAL: Duration = Duration::from_millis(16);
const IDLE_INTERVAL: Duration = Duration::from_millis(150);
const LCU_POLL_INTERVAL: Duration = Duration::from_secs(2);
/// Vừa quay lại game thì màn hình còn có thể là cửa sổ cũ hoặc khung hình cũ: chưa lấy làm mốc shop.
const CAPTURE_GRACE: Duration = Duration::from_millis(250);
/// Bỏ qua sự kiện sát lúc chuyển cửa sổ: chúng có thể thuộc cửa sổ trước.
const INPUT_GRACE: Duration = Duration::from_millis(500);
/// Game mở chừng này, Windows có ghi nhận phím / chuột mà hook không nhận được gì ⇒ bị chặn.
const INPUT_BLOCKED_AFTER: Duration = Duration::from_secs(8);

pub fn spawn(config: Arc<RwLock<Config>>, tx: mpsc::Sender<TrackerEvent>) -> Arc<AtomicBool> {
    let stop = Arc::new(AtomicBool::new(false));
    let signals = windows_input::spawn(Arc::clone(&stop));

    let (lcu_stop, lcu_tx) = (Arc::clone(&stop), tx.clone());
    thread::Builder::new()
        .name("tft-lcu".into())
        .spawn(move || run_lcu_loop(lcu_tx, lcu_stop))
        .ok();

    let vision_stop = Arc::clone(&stop);
    thread::Builder::new()
        .name("tft-vision".into())
        .spawn(move || run_vision_loop(config, signals, tx, vision_stop))
        .ok();

    stop
}

/// Hỏi LCU ở luồng riêng: một lần gọi có thể chờ tới vài trăm ms, để chung sẽ lỡ khung hình shop.
fn run_lcu_loop(tx: mpsc::Sender<TrackerEvent>, stop: Arc<AtomicBool>) {
    let mut lifecycle = MatchLifecycleTracker::default();
    while !stop.load(Ordering::Relaxed) {
        if let Some(phase) = windows_lcu::poll_phase()
            && let Some(event) = lifecycle.on_phase(phase)
            && tx.send(event).is_err()
        {
            return;
        }
        thread::sleep(LCU_POLL_INTERVAL);
    }
}

/// Hook có nhận được sự kiện nào kể từ khi game lên foreground không.
struct InputProbe {
    since: Instant,
    /// (số sự kiện hook, mốc input của Windows) lúc bắt đầu theo dõi.
    at_start: Option<(u32, u32)>,
    alive: bool,
    blocked: bool,
}

impl InputProbe {
    /// `alive`: hook đã từng nhận được sự kiện khi game đang mở, không cần dò lại.
    fn new(alive: bool) -> Self {
        Self { since: Instant::now(), at_start: None, alive, blocked: false }
    }

    /// Trả `Some(false)` một lần khi nhận được sự kiện đầu tiên, `Some(true)` một lần khi đã chờ quá lâu.
    fn poll(&mut self, events_seen: u32, last_input: u32) -> Option<bool> {
        let elapsed = self.since.elapsed();
        if self.alive || elapsed < INPUT_GRACE {
            return None;
        }
        let (events_before, input_before) = *self.at_start.get_or_insert((events_seen, last_input));
        if events_before != events_seen {
            self.alive = true;
            self.blocked = false;
            return Some(false);
        }
        if !self.blocked && elapsed >= INPUT_BLOCKED_AFTER && input_before != last_input {
            self.blocked = true;
            return Some(true);
        }
        None
    }
}

fn run_vision_loop(
    config: Arc<RwLock<Config>>,
    signals: mpsc::Receiver<HookSignal>,
    tx: mpsc::Sender<TrackerEvent>,
    stop: Arc<AtomicBool>,
) {
    let mut tracker = RollTracker::default();
    let mut session: Option<InputProbe> = None;
    let mut hook_works = false;
    #[cfg(debug_assertions)]
    let mut recorder = crate::debug_recorder::Recorder::new();

    while !stop.load(Ordering::Relaxed) {
        let frame_start = Instant::now();
        let cfg = config.read().map(|g| g.clone()).unwrap_or_default();
        windows_input::set_keys(&cfg);

        let window = foreground_tft_rect();
        if window.is_some() != session.is_some() {
            tracker.reset();
            session = window.map(|_| InputProbe::new(hook_works));
            let _ = tx.send(TrackerEvent::GameActive(window.is_some()));
            #[cfg(debug_assertions)]
            recorder.note(&format!("ACTIVE {window:?}"));
        }
        let rois = window.map(compute_rois);

        if let (Some(probe), Some(rois)) = (session.as_mut(), rois) {
            if let Some(blocked) = probe.poll(windows_input::events_seen(), windows_input::last_system_input()) {
                let _ = tx.send(TrackerEvent::InputBlocked(blocked));
                #[cfg(debug_assertions)]
                recorder.note(&format!("INPUT_BLOCKED {blocked}"));
            }
            hook_works |= probe.alive;
            tracker.set_count_without_press(probe.blocked);
            if probe.since.elapsed() >= CAPTURE_GRACE
                && let Some((shop, refresh)) = capture_hud(rois)
            {
                let seen = tracker.observe(&shop, &refresh, Instant::now());
                if let Observation::Roll(kind) = seen {
                    let _ = tx.send(TrackerEvent::RollDetected(kind));
                }
                #[cfg(debug_assertions)]
                recorder.frame(seen, tracker.last_price_tag(), &shop, &refresh);
            }
        }

        let interval = if rois.is_some() { FRAME_INTERVAL } else { IDLE_INTERVAL };
        let wait = interval.saturating_sub(frame_start.elapsed()).max(Duration::from_millis(1));
        let mut next = signals.recv_timeout(wait);
        loop {
            match next {
                Ok(signal) => {
                    if let Some(press) = handle_signal(signal, rois, &tx) {
                        tracker.press(Instant::now());
                        #[cfg(debug_assertions)]
                        recorder.note(&format!("PRESS {press}"));
                        #[cfg(not(debug_assertions))]
                        let _ = press;
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => break,
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
            next = signals.try_recv().map_err(|_| mpsc::RecvTimeoutError::Timeout);
        }
    }
}

/// Xử lý phím tắt overlay; trả tên kiểu bấm nếu đó là một cú yêu cầu roll.
fn handle_signal(
    signal: HookSignal,
    rois: Option<HudRois>,
    tx: &mpsc::Sender<TrackerEvent>,
) -> Option<&'static str> {
    match signal {
        HookSignal::ToggleClickThrough => {
            let _ = tx.send(TrackerEvent::ToggleClickThrough);
            None
        }
        HookSignal::ToggleVisibility => {
            let _ = tx.send(TrackerEvent::ToggleVisibility);
            None
        }
        HookSignal::RollKeyDown => rois.map(|_| "key"),
        HookSignal::LeftClick(x, y) => rois?.refresh_button.contains(x, y).then_some("click"),
    }
}

/// Chụp một lần rồi cắt ra (shop, nút Đổi lại) để cả hai thuộc cùng một khung hình.
fn capture_hud(rois: HudRois) -> Option<(RgbaImage, RgbaImage)> {
    let bounds = rois.bounds();
    let image = capture_screen_rect(bounds)?;
    let cut = |r: Rect| image.crop((r.x - bounds.x) as u32, (r.y - bounds.y) as u32, r.width, r.height);
    Some((cut(rois.shop_strip)?, cut(rois.refresh_button)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_player_is_not_mistaken_for_blocked_input() {
        let long_ago = Instant::now().checked_sub(INPUT_BLOCKED_AFTER).unwrap();
        let mut probe = InputProbe { since: long_ago, ..InputProbe::new(false) };
        assert_eq!(probe.poll(7, 100), None);
        assert_eq!(probe.poll(7, 100), None);
        assert_eq!(probe.poll(7, 200), Some(true));
        assert_eq!(probe.poll(8, 300), Some(false));
        assert!(!probe.blocked);
    }

    /// Đo thời gian một lần chụp HUD ở màn thật: `cargo test -p tft-overlay-vision capture_speed -- --ignored --nocapture`.
    #[test]
    #[ignore = "chụp màn hình thật"]
    fn capture_speed() {
        let rois = compute_rois(Rect { x: 0, y: 0, width: 1920, height: 1080 });
        let mut tracker = RollTracker::default();
        let start = Instant::now();
        for _ in 0..200 {
            let (shop, refresh) = capture_hud(rois).expect("capture");
            tracker.observe(&shop, &refresh, Instant::now());
        }
        println!("avg per frame: {:?}", start.elapsed() / 200);
    }

    /// Hook có nhận sự kiện không (rê chuột trong 5 giây): cùng cách chạy, tên `hook_receives_events`.
    #[test]
    #[ignore = "cần người rê chuột"]
    fn hook_receives_events() {
        let _signals = windows_input::spawn(Arc::new(AtomicBool::new(false)));
        thread::sleep(Duration::from_secs(5));
        println!("events seen: {}", windows_input::events_seen());
    }
}
