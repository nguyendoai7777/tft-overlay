//! Nhánh dự phòng trên Linux / macOS: không chụp màn hình game, UI hoạt động ở chế độ thủ công / mô phỏng.

use std::sync::{Arc, RwLock, mpsc};

use tft_overlay_core::config::Config;

use crate::TrackerEvent;

pub fn spawn(_config: Arc<RwLock<Config>>, tx: mpsc::Sender<TrackerEvent>) {
    let _ = tx.send(TrackerEvent::GameActive(false));
}
