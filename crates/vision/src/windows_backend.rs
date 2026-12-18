//! Backend Windows (`#[cfg(target_os = "windows")]`): phát hiện cửa sổ TFT foreground, chụp vùng ROI
//! bằng GDI `BitBlt`, lắng nghe cạnh nhấn phím chỉ đọc qua `GetAsyncKeyState`, và poll LCU API local.

use std::mem::size_of;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use tft_overlay_core::config::Config;
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, ClientToScreen, CreateCompatibleBitmap,
    CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC,
    SRCCOPY, SelectObject,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetCursorPos, GetForegroundWindow, GetWindowTextW,
};

use crate::detector::{RollDetector, RollSample};
use crate::lcu::MatchLifecycleTracker;
use crate::roi::compute_rois;
use crate::windows_lcu;
use crate::{Rect, RgbaImage, TrackerEvent};

const POLL_INTERVAL: Duration = Duration::from_millis(25);
const AFTER_ROLL_DELAY: Duration = Duration::from_millis(160);
const LCU_POLL_INTERVAL: Duration = Duration::from_secs(2);
const GAME_TITLE_PREFIX: &str = "League of Legends";

pub fn spawn(config: Arc<RwLock<Config>>, tx: mpsc::Sender<TrackerEvent>) -> Arc<AtomicBool> {
    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::clone(&stop);

    thread::Builder::new()
        .name("tft-vision".into())
        .spawn(move || run_loop(config, tx, stop_flag))
        .ok();

    stop
}

fn run_loop(config: Arc<RwLock<Config>>, tx: mpsc::Sender<TrackerEvent>, stop: Arc<AtomicBool>) {
    let mut detector = RollDetector::default();
    let mut lifecycle = MatchLifecycleTracker::default();
    let mut last_lcu_poll = Instant::now() - LCU_POLL_INTERVAL;
    let mut was_active = false;
    let mut prev_roll = false;
    let mut prev_lmb = false;
    let mut prev_lock = false;
    let mut prev_toggle = false;

    while !stop.load(Ordering::Relaxed) {
        let cfg = config.read().map(|g| g.clone()).unwrap_or_default();
        let roll_vk = key_name_to_vk(&cfg.normalized_roll_key());
        let lock_vk = key_name_to_vk(&cfg.lock_key.trim().to_ascii_uppercase());
        let toggle_vk = key_name_to_vk(&cfg.toggle_overlay_key.trim().to_ascii_uppercase());

        // Phím tắt toàn cục cho overlay (kể cả khi đang click-through).
        let lock_down = is_vk_down(lock_vk);
        if lock_down && !prev_lock {
            let _ = tx.send(TrackerEvent::ToggleClickThrough);
        }
        prev_lock = lock_down;

        let toggle_down = is_vk_down(toggle_vk);
        if toggle_down && !prev_toggle {
            let _ = tx.send(TrackerEvent::ToggleVisibility);
        }
        prev_toggle = toggle_down;

        // Poll LCU mỗi 2 giây để tự phát hiện vào/thoát trận.
        if last_lcu_poll.elapsed() >= LCU_POLL_INTERVAL {
            last_lcu_poll = Instant::now();
            if let Some(phase) = windows_lcu::poll_phase()
                && let Some(ev) = lifecycle.on_phase(phase)
            {
                let _ = tx.send(ev);
            }
        }

        let active_rect = foreground_tft_rect();
        let is_active = active_rect.is_some();
        if is_active != was_active {
            was_active = is_active;
            let _ = tx.send(TrackerEvent::GameActive(is_active));
        }

        if let Some(win_rect) = active_rect {
            let rois = compute_rois(win_rect, cfg.roi_offset);
            let roll_down = is_vk_down(roll_vk);
            let lmb_down = is_vk_down(VK_LBUTTON as i32);

            let key_edge = roll_down && !prev_roll;
            let click_edge = lmb_down
                && !prev_lmb
                && cursor_pos().is_some_and(|(cx, cy)| rois.refresh_button.contains(cx, cy));

            prev_roll = roll_down;
            prev_lmb = lmb_down;

            if (key_edge || click_edge)
                && let (Some(refresh_before), Some(shop_before)) = (
                    capture_screen_rect(rois.refresh_button),
                    capture_screen_rect(rois.shop_strip),
                )
            {
                thread::sleep(AFTER_ROLL_DELAY);
                if let Some(shop_after) = capture_screen_rect(rois.shop_strip) {
                    let sample = RollSample {
                        refresh_before,
                        shop_before,
                        shop_after,
                    };
                    if let Some(kind) = detector.evaluate(&sample, Instant::now()) {
                        let _ = tx.send(TrackerEvent::RollDetected(kind));
                    }
                }
            }
        } else {
            prev_roll = false;
            prev_lmb = false;
        }

        thread::sleep(POLL_INTERVAL);
    }
}

fn is_vk_down(vk: i32) -> bool {
    if vk <= 0 {
        return false;
    }
    // SAFETY: GetAsyncKeyState chỉ đọc trạng thái phím của Win32.
    unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
}

fn cursor_pos() -> Option<(i32, i32)> {
    let mut pt = POINT { x: 0, y: 0 };
    // SAFETY: `pt` là con trỏ hợp lệ trên stack.
    let ok = unsafe { GetCursorPos(&mut pt) };
    if ok != 0 { Some((pt.x, pt.y)) } else { None }
}

fn foreground_tft_rect() -> Option<Rect> {
    // SAFETY: truy vấn tiêu đề, kích thước client và quy đổi sang toạ độ màn hình toàn cục.
    unsafe {
        let hwnd: HWND = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        let mut buf = [0u16; 256];
        let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if len <= 0 {
            return None;
        }
        let title = String::from_utf16_lossy(&buf[..len as usize]);
        if !title.starts_with(GAME_TITLE_PREFIX) {
            return None;
        }
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetClientRect(hwnd, &mut rc) == 0 {
            return None;
        }
        let mut origin = POINT { x: rc.left, y: rc.top };
        if ClientToScreen(hwnd, &mut origin) == 0 {
            return None;
        }
        let w = (rc.right - rc.left).max(0) as u32;
        let h = (rc.bottom - rc.top).max(0) as u32;
        if w < 640 || h < 360 {
            return None;
        }
        Some(Rect {
            x: origin.x,
            y: origin.y,
            width: w,
            height: h,
        })
    }
}

fn capture_screen_rect(rect: Rect) -> Option<RgbaImage> {
    if rect.width == 0 || rect.height == 0 {
        return None;
    }
    // SAFETY: thao tác GDI chuẩn, mọi handle tạo ra đều được giải phóng trước khi trả về.
    unsafe {
        let screen_dc = GetDC(null_mut());
        if screen_dc.is_null() {
            return None;
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.is_null() {
            ReleaseDC(null_mut(), screen_dc);
            return None;
        }
        let bitmap = CreateCompatibleBitmap(screen_dc, rect.width as i32, rect.height as i32);
        if bitmap.is_null() {
            DeleteDC(mem_dc);
            ReleaseDC(null_mut(), screen_dc);
            return None;
        }
        let old = SelectObject(mem_dc, bitmap);
        let blt_ok = BitBlt(
            mem_dc,
            0,
            0,
            rect.width as i32,
            rect.height as i32,
            screen_dc,
            rect.x,
            rect.y,
            SRCCOPY,
        );

        let mut pixels = vec![0u8; (rect.width as usize) * (rect.height as usize) * 4];
        let mut ok = false;
        if blt_ok != 0 {
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: rect.width as i32,
                    biHeight: -(rect.height as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                bmiColors: [std::mem::zeroed()],
            };
            let lines = GetDIBits(
                mem_dc,
                bitmap,
                0,
                rect.height,
                pixels.as_mut_ptr().cast(),
                &mut info,
                DIB_RGB_COLORS,
            );
            ok = lines > 0;
        }

        SelectObject(mem_dc, old);
        DeleteObject(bitmap);
        DeleteDC(mem_dc);
        ReleaseDC(null_mut(), screen_dc);

        if !ok {
            return None;
        }
        for px in pixels.as_chunks_mut::<4>().0 {
            px.swap(0, 2);
            px[3] = 255;
        }
        Some(RgbaImage {
            width: rect.width,
            height: rect.height,
            pixels,
        })
    }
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
