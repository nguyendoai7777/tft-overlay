//! Chuẩn hoá toạ độ các vùng HUD cố định của TFT theo tỉ lệ cửa sổ game.

use crate::Rect;

/// Tỉ lệ khung chữ nhật trong hệ toạ độ chuẩn hoá `[0.0 .. 1.0]` so với vùng hiển thị 16:9 của HUD.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalizedRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Bộ vùng ROI cần chụp để phát hiện reroll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HudRois {
    /// Vùng nút Đổi lại / Refresh (góc dưới trái thanh shop).
    pub refresh_button: Rect,
    /// Vùng tổng bao quanh 5 ô thẻ tướng trong shop.
    pub shop_strip: Rect,
}

/// Vị trí chuẩn hoá của nút Refresh trên HUD TFT 16:9 (1920x1080 ≈ x: 300..492, y: 994..1065).
pub const REFRESH_BUTTON_NORM: NormalizedRect = NormalizedRect {
    x: 0.156,
    y: 0.920,
    w: 0.100,
    h: 0.066,
};

/// Vị trí chuẩn hoá của dải 5 ô tướng trong Shop trên HUD TFT 16:9 (1920x1080 ≈ x: 499..1463, y: 919..1065).
pub const SHOP_STRIP_NORM: NormalizedRect = NormalizedRect {
    x: 0.260,
    y: 0.851,
    w: 0.502,
    h: 0.135,
};

/// Tính toạ độ pixel thật của các vùng ROI từ khung cửa sổ game.
///
/// Với màn ultrawide (> 16:9), HUD TFT vẫn căn giữa theo vùng 16:9 cùng chiều cao cửa sổ.
pub fn compute_rois(window: Rect) -> HudRois {
    let (hud_x, hud_w) = centered_16_9_span(window.x, window.width, window.height);
    let hud_y = window.y;
    let hud_h = window.height.max(1);

    HudRois {
        refresh_button: resolve_rect(hud_x, hud_y, hud_w, hud_h, REFRESH_BUTTON_NORM),
        shop_strip: resolve_rect(hud_x, hud_y, hud_w, hud_h, SHOP_STRIP_NORM),
    }
}

impl HudRois {
    /// Khung nhỏ nhất chứa cả nút Đổi lại lẫn dải shop: chụp một lần để hai vùng thuộc cùng một khung hình.
    pub fn bounds(self) -> Rect {
        let (a, b) = (self.refresh_button, self.shop_strip);
        let (x, y) = (a.x.min(b.x), a.y.min(b.y));
        let right = (a.x + a.width as i32).max(b.x + b.width as i32);
        let bottom = (a.y + a.height as i32).max(b.y + b.height as i32);
        Rect { x, y, width: (right - x) as u32, height: (bottom - y) as u32 }
    }
}

fn centered_16_9_span(win_x: i32, win_w: u32, win_h: u32) -> (i32, u32) {
    // Chỉ căn giữa 16:9 trên màn thật sự siêu rộng (tỉ lệ > 2.0:1 như 21:9, 32:9).
    // Cửa sổ 16:9 ở chế độ Windowed có thanh taskbar (vd 1920x1027 ≈ 1.87:1) vẫn giãn HUD theo toàn chiều rộng.
    let expected_w = ((win_h as f64) * 16.0 / 9.0).round() as u32;
    if u64::from(win_w) > u64::from(win_h).saturating_mul(2) && win_w > expected_w {
        let pad = ((win_w - expected_w) / 2) as i32;
        (win_x + pad, expected_w)
    } else {
        (win_x, win_w.max(1))
    }
}

fn resolve_rect(
    hud_x: i32,
    hud_y: i32,
    hud_w: u32,
    hud_h: u32,
    norm: NormalizedRect,
) -> Rect {
    let x = hud_x + ((hud_w as f32) * norm.x).round() as i32;
    let y = hud_y + ((hud_h as f32) * norm.y).round() as i32;
    let width = ((hud_w as f32) * norm.w).round().max(1.0) as u32;
    let height = ((hud_h as f32) * norm.h).round().max(1.0) as u32;
    Rect { x, y, width, height }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rois_1080p_are_within_window_bounds() {
        let win = Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let rois = compute_rois(win);
        assert!(rois.refresh_button.x >= 290 && rois.refresh_button.x <= 315);
        assert!(rois.refresh_button.y >= 985 && rois.refresh_button.y <= 1010);
        assert!(rois.shop_strip.x > rois.refresh_button.x);
        assert!(rois.shop_strip.width > 900);
    }

    #[test]
    fn rois_windowed_with_taskbar_do_not_shift_horizontally() {
        let win = Rect {
            x: 0,
            y: 11,
            width: 1920,
            height: 1027,
        };
        let rois = compute_rois(win);
        // Không bị dịch sang phải như ultrawide: nút Refresh vẫn ở ~300px.
        assert!(rois.refresh_button.x >= 295 && rois.refresh_button.x <= 305);
    }

    #[test]
    fn rois_ultrawide_centers_16_9_hud() {
        let win = Rect {
            x: 0,
            y: 0,
            width: 3440,
            height: 1440,
        };
        let rois = compute_rois(win);
        // 1440 * 16/9 = 2560 => pad trái = (3440 - 2560)/2 = 440.
        assert!(rois.refresh_button.x > 440 + 300);
        assert!(rois.shop_strip.x + rois.shop_strip.width as i32 <= 3440 - 440);
    }
}
