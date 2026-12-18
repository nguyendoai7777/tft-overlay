//! Lớp nhận diện trạng thái reroll TFT (`tft-overlay-vision`).
//!
//! Toàn bộ phần tính toán (`roi`, `diff`, `refresh`, `detector`, `lcu`) là thuần Rust, chạy và test
//! được trên mọi OS. Backend chụp màn hình và lắng nghe input chỉ bật trên Windows (`windows_backend`).

pub mod detector;
pub mod diff;
pub mod lcu;
pub mod refresh;
pub mod roi;

#[cfg(target_os = "windows")]
mod windows_backend;
#[cfg(target_os = "windows")]
mod windows_lcu;

#[cfg(not(target_os = "windows"))]
mod stub;

use std::sync::{Arc, RwLock, mpsc};

use tft_overlay_core::config::Config;
use tft_overlay_core::stats::RollKind;

/// Vùng ảnh RGBA8 nhỏ cắt từ cửa sổ game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    /// Đệm RGBA 4 byte/pixel, độ dài = `width * height * 4`.
    pub pixels: Vec<u8>,
}

impl RgbaImage {
    pub fn new_solid(width: u32, height: u32, rgba: [u8; 4]) -> Self {
        let len = (width as usize).saturating_mul(height as usize);
        let mut pixels = Vec::with_capacity(len * 4);
        for _ in 0..len {
            pixels.extend_from_slice(&rgba);
        }
        Self { width, height, pixels }
    }

    pub fn is_valid(&self) -> bool {
        self.width > 0
            && self.height > 0
            && self.pixels.len() == (self.width as usize) * (self.height as usize) * 4
    }
}

/// Khung toạ độ một vùng chữ nhật trên màn hình (pixel vật lý).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    pub const fn contains(self, px: i32, py: i32) -> bool {
        px >= self.x
            && py >= self.y
            && px < self.x.saturating_add(self.width as i32)
            && py < self.y.saturating_add(self.height as i32)
    }
}

/// Sự kiện do luồng nền gửi về UI overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackerEvent {
    /// Xác nhận vừa có một lượt reroll thật (mất 2 vàng hoặc miễn phí).
    RollDetected(RollKind),
    /// Trạng thái cửa sổ game TFT đang foreground hay không.
    GameActive(bool),
    /// LCU báo bắt đầu trận mới.
    MatchStarted,
    /// LCU báo kết thúc trận.
    MatchEnded,
    /// Người dùng bấm phím tắt bật/tắt chế độ xuyên chuột (click-through).
    ToggleClickThrough,
    /// Người dùng bấm phím tắt ẩn/hiện overlay.
    ToggleVisibility,
}

/// Tay cầm điều khiển luồng theo dõi nền; tự dừng khi drop.
pub struct TrackerHandle {
    config: Arc<RwLock<Config>>,
    #[cfg(target_os = "windows")]
    stop: Arc<std::sync::atomic::AtomicBool>,
}

impl TrackerHandle {
    /// Khởi động luồng theo dõi game; trả về kênh nhận sự kiện và tay cầm dừng.
    pub fn start(config: Config) -> (Self, mpsc::Receiver<TrackerEvent>) {
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(RwLock::new(config));
        #[cfg(target_os = "windows")]
        {
            let stop = windows_backend::spawn(Arc::clone(&shared), tx);
            (Self { config: shared, stop }, rx)
        }
        #[cfg(not(target_os = "windows"))]
        {
            stub::spawn(Arc::clone(&shared), tx);
            (Self { config: shared }, rx)
        }
    }

    /// Cập nhật cấu hình sống (phím tắt, độ lệch ROI) cho luồng nền không cần khởi động lại.
    pub fn update_config(&self, config: Config) {
        if let Ok(mut guard) = self.config.write() {
            *guard = config;
        }
    }
}

#[cfg(target_os = "windows")]
impl Drop for TrackerHandle {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}
