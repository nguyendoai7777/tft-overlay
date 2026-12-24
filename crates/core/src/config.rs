//! Cấu hình ứng dụng (`config.json`, khoá camelCase).

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// Ngôn ngữ hiển thị giao diện.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    Vi,
    En,
}

impl Language {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Vi => "vi",
            Self::En => "en",
        }
    }
}

/// Cấu hình người dùng của `tft-overlay`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    /// Phím tắt reroll trong TFT (mặc định `"D"`).
    pub roll_key: String,
    /// Phím tắt ẩn/hiện overlay.
    pub toggle_overlay_key: String,
    /// Phím tắt bật/tắt xuyên chuột (click-through).
    pub lock_key: String,
    /// Bật xuyên chuột khi đang chơi game.
    pub click_through: bool,
    /// Bật nền trong suốt cho overlay (D-10).
    pub translucent: bool,
    /// Overlay đang thu gọn (chỉ còn ba con số).
    pub collapsed: bool,
    /// Tự đặt lại bộ đếm khi LCU báo vào trận mới.
    pub auto_reset_on_match: bool,
    /// Vị trí lưu của cửa sổ overlay (px logic).
    pub window_x: Option<f32>,
    pub window_y: Option<f32>,
    /// Ngôn ngữ giao diện.
    pub language: Language,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            roll_key: "D".to_owned(),
            toggle_overlay_key: "F8".to_owned(),
            lock_key: "F9".to_owned(),
            click_through: false,
            translucent: true,
            collapsed: false,
            auto_reset_on_match: true,
            window_x: None,
            window_y: None,
            language: Language::Vi,
        }
    }
}

impl Config {
    /// Chuẩn hoá tên phím tắt roll về chữ hoa không khoảng trắng.
    pub fn normalized_roll_key(&self) -> String {
        let trimmed = self.roll_key.trim().to_ascii_uppercase();
        if trimmed.is_empty() {
            "D".to_owned()
        } else {
            trimmed
        }
    }

    /// Tên phím người dùng vừa bấm (`"d"`, `"space"`, `"f5"`) ⇒ tên lưu trong cấu hình; `None` khi không gán được:
    /// phím ngoài danh sách bộ nghe phím hỗ trợ, hoặc đang là phím tắt của overlay.
    pub fn roll_key_from(&self, pressed: &str) -> Option<String> {
        let key = pressed.trim().to_ascii_uppercase();
        let single = key.len() == 1 && key.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
        let function = key
            .strip_prefix('F')
            .is_some_and(|n| !n.starts_with('0') && n.parse::<u8>().is_ok_and(|n| (1..=12).contains(&n)));
        let taken = [&self.toggle_overlay_key, &self.lock_key].iter().any(|k| k.eq_ignore_ascii_case(&key));
        ((single || function || key == "SPACE" || key == "TAB") && !taken).then_some(key)
    }
}

/// Đọc cấu hình từ tệp JSON; thiếu tệp trả về mặc định.
pub fn load(path: &Path) -> Result<Config, String> {
    if !path.exists() {
        return Ok(Config::default());
    }
    let raw = fs::read_to_string(path).map_err(|e| format!("read config: {e}"))?;
    serde_json::from_str(&raw).map_err(|e| format!("parse config: {e}"))
}

/// Lưu cấu hình ra tệp JSON (tạo thư mục cha nếu chưa có).
pub fn save(path: &Path, config: &Config) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create config dir: {e}"))?;
    }
    let json = serde_json::to_string_pretty(config).map_err(|e| format!("serialize config: {e}"))?;
    fs::write(path, json).map_err(|e| format!("write config: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roll_key_accepts_only_supported_free_keys() {
        let cfg = Config::default();
        for (pressed, saved) in [("d", "D"), ("f", "F"), ("5", "5"), ("space", "SPACE"), ("tab", "TAB"), ("f12", "F12")] {
            assert_eq!(cfg.roll_key_from(pressed).as_deref(), Some(saved));
        }
        for pressed in ["f8", "f9", "f13", "f0", "f05", "enter", "escape", "đ", ";", ""] {
            assert_eq!(cfg.roll_key_from(pressed), None, "{pressed}");
        }
    }

    #[test]
    fn config_json_round_trip() {
        let cfg = Config {
            roll_key: "f".to_owned(),
            translucent: false,
            window_x: Some(120.0),
            window_y: Some(48.0),
            language: Language::En,
            ..Config::default()
        };
        let text = serde_json::to_string(&cfg).expect("serialize");
        assert!(text.contains("\"rollKey\""));
        assert!(text.contains("\"autoResetOnMatch\""));
        let decoded: Config = serde_json::from_str(&text).expect("deserialize");
        assert_eq!(decoded, cfg);
        assert_eq!(decoded.normalized_roll_key(), "F");
    }
}
