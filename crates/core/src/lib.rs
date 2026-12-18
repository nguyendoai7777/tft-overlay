//! Lõi thuần của `tft-overlay`: thống kê reroll (T-1), cấu hình, lịch sử trận và i18n.

pub mod config;
pub mod history;
pub mod i18n;
pub mod paths;
pub mod stats;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
