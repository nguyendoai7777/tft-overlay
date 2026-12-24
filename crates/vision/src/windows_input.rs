//! Lắng nghe phím / chuột toàn cục **chỉ đọc** (`WH_KEYBOARD_LL` + `WH_MOUSE_LL`, luôn `CallNextHookEx`).
//!
//! Windows không giao sự kiện cho hook khi cửa sổ đang foreground có mức toàn vẹn cao hơn ta (UIPI), dù cài hook vẫn báo
//! thành công — gặp thật khi exe nằm trong thư mục mang nhãn Low nên chạy ở mức Low. `events_seen` đếm mọi sự kiện, kể cả rê chuột, để bên gọi biết hook có thật sự nhận được gì không.

use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::{Arc, OnceLock, RwLock, mpsc};
use std::thread;

use tft_overlay_core::config::Config;
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, HHOOK, KBDLLHOOKSTRUCT, MSG, MSLLHOOKSTRUCT,
    SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, WH_KEYBOARD_LL, WH_MOUSE_LL,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_SYSKEYDOWN,
};

static EVENTS_SEEN: AtomicU32 = AtomicU32::new(0);

/// Tổng số sự kiện phím / chuột hook đã nhận (tràn thì quay vòng, chỉ dùng để so khác nhau).
pub fn events_seen() -> u32 {
    EVENTS_SEEN.load(Ordering::Relaxed)
}

/// Mốc phím / chuột gần nhất của cả phiên Windows, không đi qua hook: mốc này đổi mà `events_seen` đứng yên ⇒ hook bị chặn.
pub fn last_system_input() -> u32 {
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: `info` hợp lệ và `cbSize` đúng cỡ; hàm chỉ ghi vào struct này.
    unsafe { GetLastInputInfo(&mut info) };
    info.dwTime
}

#[derive(Debug, Clone, Copy)]
pub enum HookSignal {
    RollKeyDown,
    LeftClick(i32, i32),
    ToggleClickThrough,
    ToggleVisibility,
}

struct SharedHookState {
    roll_vk: AtomicI32,
    lock_vk: AtomicI32,
    toggle_vk: AtomicI32,
    tx: RwLock<Option<mpsc::Sender<HookSignal>>>,
}

static HOOK_STATE: OnceLock<SharedHookState> = OnceLock::new();

fn hook_state() -> &'static SharedHookState {
    HOOK_STATE.get_or_init(|| SharedHookState {
        roll_vk: AtomicI32::new(i32::from(b'D')),
        lock_vk: AtomicI32::new(0x78),   // F9
        toggle_vk: AtomicI32::new(0x77), // F8
        tx: RwLock::new(None),
    })
}

fn send_hook_signal(sig: HookSignal) {
    if let Ok(guard) = hook_state().tx.read()
        && let Some(tx) = guard.as_ref()
    {
        let _ = tx.send(sig);
    }
}

pub fn spawn(stop: Arc<AtomicBool>) -> mpsc::Receiver<HookSignal> {
    let (tx, rx) = mpsc::channel();
    if let Ok(mut guard) = hook_state().tx.write() {
        *guard = Some(tx);
    }
    thread::Builder::new()
        .name("tft-input-hook".into())
        .spawn(move || run_input_hook(stop))
        .ok();
    rx
}

/// Nạp phím tắt đang cấu hình cho hook.
pub fn set_keys(cfg: &Config) {
    let state = hook_state();
    let vk = |key: &str| key_name_to_vk(&key.trim().to_ascii_uppercase());
    state.roll_vk.store(vk(&cfg.normalized_roll_key()), Ordering::Relaxed);
    state.lock_vk.store(vk(&cfg.lock_key), Ordering::Relaxed);
    state.toggle_vk.store(vk(&cfg.toggle_overlay_key), Ordering::Relaxed);
}

fn run_input_hook(stop: Arc<AtomicBool>) {
    // SAFETY: cài hook toàn cục chỉ đọc trên luồng có vòng lặp `GetMessageW` chuẩn Win32
    // (không dùng `sleep` để tránh vượt `LowLevelHooksTimeout` khi có `WH_MOUSE_LL` 1000Hz).
    unsafe {
        let kb_hook: HHOOK = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), null_mut(), 0);
        let ms_hook: HHOOK = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), null_mut(), 0);
        if kb_hook.is_null() || ms_hook.is_null() {
            log::warn!("cannot install input hooks (keyboard {}, mouse {})", !kb_hook.is_null(), !ms_hook.is_null());
        }

        let mut msg: MSG = std::mem::zeroed();
        while !stop.load(Ordering::Relaxed) && GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        if !kb_hook.is_null() {
            UnhookWindowsHookEx(kb_hook);
        }
        if !ms_hook.is_null() {
            UnhookWindowsHookEx(ms_hook);
        }
    }
    if let Ok(mut guard) = hook_state().tx.write() {
        *guard = None;
    }
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && lparam != 0 {
        // SAFETY: `lparam` trỏ tới `KBDLLHOOKSTRUCT` hợp lệ do Windows truyền khi `code >= 0`.
        let info = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        EVENTS_SEEN.fetch_add(1, Ordering::Relaxed);
        let vk = info.vkCode as i32;
        let msg = wparam as u32;
        let state = hook_state();

        if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
            if vk == state.roll_vk.load(Ordering::Relaxed) {
                send_hook_signal(HookSignal::RollKeyDown);
            } else if vk == state.lock_vk.load(Ordering::Relaxed) {
                send_hook_signal(HookSignal::ToggleClickThrough);
            } else if vk == state.toggle_vk.load(Ordering::Relaxed) {
                send_hook_signal(HookSignal::ToggleVisibility);
            }
        }
    }
    // SAFETY: luôn chuyển tiếp nguyên vẹn sự kiện phím cho hệ thống (chỉ đọc).
    unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        EVENTS_SEEN.fetch_add(1, Ordering::Relaxed);
    }
    if code >= 0 && lparam != 0 && (wparam as u32) == WM_LBUTTONDOWN {
        // SAFETY: `lparam` trỏ tới `MSLLHOOKSTRUCT` hợp lệ do Windows truyền khi `code >= 0`.
        let info = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
        send_hook_signal(HookSignal::LeftClick(info.pt.x, info.pt.y));
    }
    // SAFETY: luôn chuyển tiếp nguyên vẹn sự kiện chuột cho hệ thống (chỉ đọc).
    unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
}

fn key_name_to_vk(key: &str) -> i32 {
    let bytes = key.as_bytes();
    if bytes.len() == 1 && (bytes[0].is_ascii_uppercase() || bytes[0].is_ascii_digit()) {
        return i32::from(bytes[0]);
    }
    match key {
        "SPACE" => 0x20,
        "TAB" => 0x09,
        "F1" => 0x70,
        "F2" => 0x71,
        "F3" => 0x72,
        "F4" => 0x73,
        "F5" => 0x74,
        "F6" => 0x75,
        "F7" => 0x76,
        "F8" => 0x77,
        "F9" => 0x78,
        "F10" => 0x79,
        "F11" => 0x7A,
        "F12" => 0x7B,
        _ => i32::from(b'D'),
    }
}
