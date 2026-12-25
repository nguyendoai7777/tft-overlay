//! Nền tảng cửa sổ cho `tft-overlay`: bật/tắt xuyên chuột (click-through) và luôn nổi trên Windows.

use materiant::gpui_kit::Window;

/// Lấy `HWND` từ cửa sổ GPUI trên Windows.
#[cfg(target_os = "windows")]
fn hwnd(window: &Window) -> Option<windows_sys::Win32::Foundation::HWND> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Foundation::HWND;

    // `Window::window_handle` (hàm riêng) trả `AnyWindowHandle` của GPUI ⇒ gọi qua trait cho rõ.
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(win32) => Some(win32.hwnd.get() as HWND),
        _ => None,
    }
}

/// Áp trạng thái click-through + always-on-top cho cửa sổ overlay (Windows).
#[cfg(target_os = "windows")]
pub fn set_click_through(window: &Window, enabled: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongPtrW, HWND_TOPMOST, SWP_ASYNCWINDOWPOS, SWP_FRAMECHANGED,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos, WS_EX_LAYERED,
        WS_EX_TRANSPARENT,
    };

    let Some(hwnd) = hwnd(window) else {
        return;
    };
    // SAFETY: `hwnd` hợp lệ từ cửa sổ GPUI đang sống.
    unsafe {
        let mut ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if enabled {
            ex |= (WS_EX_LAYERED | WS_EX_TRANSPARENT) as isize;
        } else {
            ex &= !((WS_EX_LAYERED | WS_EX_TRANSPARENT) as isize);
        }
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex);
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_ASYNCWINDOWPOS,
        );
    }
}

/// Ẩn hoặc hiện cửa sổ overlay (Windows).
#[cfg(target_os = "windows")]
pub fn set_window_visible(window: &Window, visible: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNOACTIVATE, ShowWindowAsync};

    let Some(hwnd) = hwnd(window) else {
        return;
    };
    // SAFETY: `hwnd` hợp lệ từ cửa sổ GPUI đang sống; dùng bản Async tránh gọi đồng bộ vào wndproc lúc đang render.
    unsafe {
        ShowWindowAsync(hwnd, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
    }
}

/// Cho cửa sổ vào thanh tác vụ và nhóm Apps của Task Manager: cửa sổ `PopUp` của GPUI là cửa sổ công cụ nên bị cả hai bỏ qua.
#[cfg(target_os = "windows")]
pub fn show_as_app(window: &Window) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongPtrW, SW_HIDE, SW_SHOWNOACTIVATE, SetWindowLongPtrW, ShowWindowAsync,
        WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    };

    let Some(hwnd) = hwnd(window) else {
        return;
    };
    // SAFETY: `hwnd` hợp lệ từ cửa sổ GPUI đang sống. Windows chỉ đọc lại kiểu cửa sổ lúc nó hiện ra ⇒ ẩn rồi hiện.
    unsafe {
        ShowWindowAsync(hwnd, SW_HIDE);
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & !(WS_EX_TOOLWINDOW as isize);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_APPWINDOW as isize);
        ShowWindowAsync(hwnd, SW_SHOWNOACTIVATE);
    }
}

/// Tắt khung hệ thống DWM (non-client rendering) để cửa sổ trong suốt bo góc không bị lộ 4 góc vuông.
#[cfg(target_os = "windows")]
pub fn remove_system_frame(window: &Window) {
    use windows_sys::Win32::Graphics::Dwm::{
        DWMNCRP_DISABLED, DWMWA_NCRENDERING_POLICY, DwmSetWindowAttribute,
    };

    if let Some(hwnd) = hwnd(window) {
        let policy = DWMNCRP_DISABLED;
        // SAFETY: `hwnd` hợp lệ từ cửa sổ GPUI đang sống; `policy` là biến cục bộ đúng cỡ.
        unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_NCRENDERING_POLICY as u32,
                (&raw const policy).cast(),
                size_of_val(&policy) as u32,
            );
        }
    }
}

/// Trên Linux / macOS chưa cần thao tác Win32; giữ hàm trống để gọi thống nhất.
#[cfg(not(target_os = "windows"))]
pub fn set_click_through(_window: &Window, _enabled: bool) {}

#[cfg(not(target_os = "windows"))]
pub fn set_window_visible(_window: &Window, _visible: bool) {}

#[cfg(not(target_os = "windows"))]
pub fn show_as_app(_window: &Window) {}

#[cfg(not(target_os = "windows"))]
pub fn remove_system_frame(_window: &Window) {}
