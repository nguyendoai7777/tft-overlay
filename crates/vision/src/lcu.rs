//! Đọc `lockfile` của League Client (LCU API chỉ đọc) và máy trạng thái vòng đời trận đấu.

use std::path::PathBuf;

use crate::TrackerEvent;

/// Thông tin kết nối local từ tệp `lockfile` của League Client (`name:pid:port:password:protocol`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockfileInfo {
    pub process_name: String,
    pub pid: u32,
    pub port: u16,
    pub password: String,
    pub protocol: String,
}

/// Phân tích nội dung tệp `lockfile` của Riot League Client.
pub fn parse_lockfile(content: &str) -> Option<LockfileInfo> {
    let parts: Vec<&str> = content.trim().split(':').collect();
    if parts.len() != 5 {
        return None;
    }
    let pid = parts[1].parse::<u32>().ok()?;
    let port = parts[2].parse::<u16>().ok()?;
    if parts[0].is_empty() || parts[3].is_empty() || parts[4].is_empty() {
        return None;
    }
    Some(LockfileInfo {
        process_name: parts[0].to_owned(),
        pid,
        port,
        password: parts[3].to_owned(),
        protocol: parts[4].to_owned(),
    })
}

/// Danh sách đường dẫn ứng viên cho tệp `lockfile` của League Client.
pub fn lockfile_candidates() -> Vec<PathBuf> {
    let mut list = Vec::new();
    if let Ok(custom) = std::env::var("TFT_OVERLAY_LCU_LOCKFILE") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            list.push(PathBuf::from(trimmed));
        }
    }
    #[cfg(target_os = "windows")]
    {
        for drive in ["C", "D", "E"] {
            list.push(PathBuf::from(format!(
                "{drive}:\\Riot Games\\League of Legends\\lockfile"
            )));
        }
    }
    #[cfg(target_os = "macos")]
    {
        list.push(PathBuf::from(
            "/Applications/League of Legends.app/Contents/LoL/lockfile",
        ));
    }
    list
}

/// Tìm và đọc `lockfile` đầu tiên hợp lệ trên máy.
pub fn discover_lockfile() -> Option<LockfileInfo> {
    for path in lockfile_candidates() {
        if let Ok(content) = std::fs::read_to_string(&path)
            && let Some(info) = parse_lockfile(&content)
        {
            return Some(info);
        }
    }
    None
}

/// Tạo giá trị header `Authorization: Basic ...` cho tài khoản `riot:<password>` (Base64 thuần Rust).
pub fn basic_auth_header(password: &str) -> String {
    let raw = format!("riot:{password}");
    format!("Basic {}", encode_base64(raw.as_bytes()))
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 { u32::from(chunk[1]) } else { 0 };
        let b2 = if chunk.len() > 2 { u32::from(chunk[2]) } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Trạng thái gameflow trả về từ `/lol-gameflow/v1/gameflow-phase`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum GameflowPhase {
    #[default]
    None,
    Lobby,
    Matchmaking,
    ReadyCheck,
    ChampSelect,
    GameStart,
    InProgress,
    WaitingForStats,
    PreEndOfGame,
    EndOfGame,
    Reconnect,
    Other,
}

impl GameflowPhase {
    /// Phân tích chuỗi JSON phase (vd `"\"InProgress\""` hoặc `"InProgress"`).
    pub fn parse(raw: &str) -> Self {
        match raw.trim().trim_matches('"') {
            "None" => Self::None,
            "Lobby" => Self::Lobby,
            "Matchmaking" => Self::Matchmaking,
            "ReadyCheck" => Self::ReadyCheck,
            "ChampSelect" => Self::ChampSelect,
            "GameStart" => Self::GameStart,
            "InProgress" => Self::InProgress,
            "WaitingForStats" => Self::WaitingForStats,
            "PreEndOfGame" => Self::PreEndOfGame,
            "EndOfGame" => Self::EndOfGame,
            "Reconnect" => Self::Reconnect,
            _ => Self::Other,
        }
    }

    pub const fn is_in_match(self) -> bool {
        matches!(self, Self::GameStart | Self::InProgress | Self::Reconnect)
    }
}

/// Theo dõi chuyển pha trận đấu để phát ra `MatchStarted` / `MatchEnded` đúng một lần mỗi trận.
#[derive(Debug, Default)]
pub struct MatchLifecycleTracker {
    in_match: bool,
}

impl MatchLifecycleTracker {
    pub fn on_phase(&mut self, phase: GameflowPhase) -> Option<TrackerEvent> {
        let now_in_match = phase.is_in_match();
        if !self.in_match && now_in_match {
            self.in_match = true;
            return Some(TrackerEvent::MatchStarted);
        }
        if self.in_match
            && matches!(
                phase,
                GameflowPhase::WaitingForStats
                    | GameflowPhase::PreEndOfGame
                    | GameflowPhase::EndOfGame
                    | GameflowPhase::Lobby
                    | GameflowPhase::None
            )
        {
            self.in_match = false;
            return Some(TrackerEvent::MatchEnded);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_valid_and_invalid_lockfile() {
        let info = parse_lockfile("LeagueClient:12345:54321:secret_pass:https\n").expect("valid");
        assert_eq!(info.process_name, "LeagueClient");
        assert_eq!(info.pid, 12345);
        assert_eq!(info.port, 54321);
        assert_eq!(info.password, "secret_pass");
        assert_eq!(info.protocol, "https");

        assert!(parse_lockfile("invalid:content").is_none());
    }

    #[test]
    fn basic_auth_encodes_riot_credentials() {
        assert_eq!(basic_auth_header("secret"), "Basic cmlvdDpzZWNyZXQ=");
        assert_eq!(basic_auth_header("a"), "Basic cmlvdDph");
    }

    #[test]
    fn lifecycle_emits_start_and_end_once() {
        let mut tracker = MatchLifecycleTracker::default();
        assert_eq!(tracker.on_phase(GameflowPhase::Lobby), None);
        assert_eq!(
            tracker.on_phase(GameflowPhase::parse("\"InProgress\"")),
            Some(TrackerEvent::MatchStarted)
        );
        // Lặp lại InProgress không phát thêm sự kiện.
        assert_eq!(tracker.on_phase(GameflowPhase::InProgress), None);
        assert_eq!(
            tracker.on_phase(GameflowPhase::EndOfGame),
            Some(TrackerEvent::MatchEnded)
        );
        assert_eq!(tracker.on_phase(GameflowPhase::Lobby), None);
    }
}
