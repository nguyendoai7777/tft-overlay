//! Đường dẫn thư mục cấu hình và dữ liệu của `tft-overlay` theo OS.

use std::env;
use std::path::PathBuf;

/// Tên thư mục cấu hình: bản debug tách riêng (`tft-overlay.dev`) để không đè bản cài thật.
pub const APP_DIR: &str = if cfg!(debug_assertions) {
    "tft-overlay.dev"
} else {
    "tft-overlay"
};

/// Thư mục chứa cấu hình và lịch sử trận.
pub fn app_dir() -> Result<PathBuf, String> {
    if let Ok(custom) = env::var("TFT_OVERLAY_CONFIG_DIR") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return Ok(PathBuf::from(trimmed));
        }
    }
    #[cfg(target_os = "windows")]
    let base = env::var_os("APPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| "APPDATA is not set".to_owned())?;

    #[cfg(target_os = "macos")]
    let base = env::var_os("HOME")
        .map(|h| PathBuf::from(h).join("Library/Application Support"))
        .ok_or_else(|| "HOME is not set".to_owned())?;

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let base = env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .ok_or_else(|| "HOME is not set".to_owned())?;

    Ok(base.join(APP_DIR))
}

pub fn config_file() -> Result<PathBuf, String> {
    Ok(app_dir()?.join("config.json"))
}

pub fn history_file() -> Result<PathBuf, String> {
    Ok(app_dir()?.join("history.json"))
}
