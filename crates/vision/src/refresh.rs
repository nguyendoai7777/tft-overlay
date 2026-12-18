//! Phân loại nút Refresh trước cú bấm là `Paid` (2 vàng) hay `Free` (0 vàng) theo đặc trưng màu HUD TFT.
//!
//! Trong HUD TFT:
//! - Nút Refresh mất tiền (`2` vàng) có biểu tượng đồng xu vàng/hổ phách nổi bật (`R > 170, G > 130, B < 95`).
//! - Nút Refresh miễn phí (Augment Khu Giao Dịch, Vé Kim Cương, lượt free theo cơ chế mùa…) hiển thị
//!   nhãn chữ/số màu xanh ngọc hoặc trắng sáng và **không** có cụm đồng xu vàng ở góc giá tiền.

use tft_overlay_core::stats::RollKind;

use crate::RgbaImage;

/// Ngưỡng tỉ lệ pixel vàng đồng xu tối thiểu trong nửa phải/dưới của nút Refresh để nhận diện `Paid`.
const GOLD_COIN_RATIO_THRESHOLD: f32 = 0.015;
/// Ngưỡng tỉ lệ pixel xanh ngọc/lục đặc trưng của huy hiệu Free roll.
const FREE_ACCENT_RATIO_THRESHOLD: f32 = 0.035;

/// Kết quả phân tích màu trên ảnh nút Refresh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RefreshColorMetrics {
    pub gold_ratio: f32,
    pub free_accent_ratio: f32,
}

/// Đo tỉ lệ pixel đồng xu vàng và pixel điểm nhấn xanh ngọc trên vùng nút Refresh.
pub fn analyze_refresh_button(image: &RgbaImage) -> RefreshColorMetrics {
    if !image.is_valid() {
        return RefreshColorMetrics {
            gold_ratio: 0.0,
            free_accent_ratio: 0.0,
        };
    }

    let total = (image.width as usize) * (image.height as usize);
    let mut gold_pixels = 0usize;
    let mut free_pixels = 0usize;

    for px in image.pixels.as_chunks::<4>().0 {
        let (r, g, b) = (px[0], px[1], px[2]);
        if is_gold_coin_pixel(r, g, b) {
            gold_pixels += 1;
        } else if is_free_accent_pixel(r, g, b) {
            free_pixels += 1;
        }
    }

    RefreshColorMetrics {
        gold_ratio: gold_pixels as f32 / total as f32,
        free_accent_ratio: free_pixels as f32 / total as f32,
    }
}

/// Phân loại trạng thái nút Refresh ngay trước khi bấm thành `RollKind::Paid` hoặc `RollKind::Free`.
pub fn classify_refresh_button(image: &RgbaImage) -> RollKind {
    let m = analyze_refresh_button(image);
    // Nếu có điểm nhấn xanh ngọc rõ và không có đồng xu vàng ⇒ chắc chắn Free.
    if m.free_accent_ratio >= FREE_ACCENT_RATIO_THRESHOLD && m.gold_ratio < GOLD_COIN_RATIO_THRESHOLD {
        return RollKind::Free;
    }
    // Nếu hoàn toàn vắng đồng xu vàng (vd: chữ "Miễn phí" / "Free" trắng trên nền tối) ⇒ Free.
    if m.gold_ratio < GOLD_COIN_RATIO_THRESHOLD {
        return RollKind::Free;
    }
    RollKind::Paid
}

const fn is_gold_coin_pixel(r: u8, g: u8, b: u8) -> bool {
    r >= 175 && g >= 130 && b <= 95 && r > g && g > b
}

const fn is_free_accent_pixel(r: u8, g: u8, b: u8) -> bool {
    g >= 160 && b >= 140 && r <= 120 && g > r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_with_gold_coin_is_classified_as_paid() {
        let mut img = RgbaImage::new_solid(100, 40, [22, 34, 48, 255]);
        // Vẽ cụm đồng xu vàng chiếm ~4% diện tích nút.
        for px in img.pixels.as_chunks_mut::<4>().0.iter_mut().take(160) {
            px.copy_from_slice(&[225, 180, 45, 255]);
        }
        assert_eq!(classify_refresh_button(&img), RollKind::Paid);
    }

    #[test]
    fn button_with_teal_free_badge_is_classified_as_free() {
        let mut img = RgbaImage::new_solid(100, 40, [22, 34, 48, 255]);
        // Vẽ huy hiệu free roll màu xanh ngọc.
        for px in img.pixels.as_chunks_mut::<4>().0.iter_mut().take(240) {
            px.copy_from_slice(&[50, 210, 185, 255]);
        }
        assert_eq!(classify_refresh_button(&img), RollKind::Free);
    }

    #[test]
    fn button_without_gold_coin_is_classified_as_free() {
        let img = RgbaImage::new_solid(100, 40, [24, 38, 52, 255]);
        assert_eq!(classify_refresh_button(&img), RollKind::Free);
    }
}
