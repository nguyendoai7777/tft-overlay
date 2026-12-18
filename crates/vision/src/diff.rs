//! So sánh ảnh dải 5 ô shop trước và sau khi bấm roll để xác nhận shop có đổi thật hay không.

use crate::RgbaImage;

/// Ngưỡng chênh lệch kênh màu tối thiểu (0..255) để coi 1 pixel đã đổi.
const PIXEL_DELTA_THRESHOLD: i32 = 22;
/// Tỉ lệ pixel đổi tối thiểu (0.0..1.0) để xác nhận cả dải shop đã làm mới.
/// Mua 1 tướng chỉ làm tối 1/5 ô (~12–16% dải shop); reroll đổi cả 5 ô (~40–80%).
pub const SHOP_CHANGED_RATIO_THRESHOLD: f32 = 0.24;

/// Tính tỉ lệ pixel thay đổi giữa hai ảnh cùng kích thước (0.0 ..= 1.0).
pub fn changed_pixel_ratio(before: &RgbaImage, after: &RgbaImage) -> f32 {
    if !before.is_valid()
        || !after.is_valid()
        || before.width != after.width
        || before.height != after.height
    {
        return 0.0;
    }

    let total_pixels = (before.width as usize) * (before.height as usize);
    if total_pixels == 0 {
        return 0.0;
    }

    let mut changed = 0usize;
    for (p1, p2) in before.pixels.as_chunks::<4>().0.iter().zip(after.pixels.as_chunks::<4>().0) {
        let dr = (i32::from(p1[0]) - i32::from(p2[0])).abs();
        let dg = (i32::from(p1[1]) - i32::from(p2[1])).abs();
        let db = (i32::from(p1[2]) - i32::from(p2[2])).abs();
        if dr.max(dg).max(db) >= PIXEL_DELTA_THRESHOLD {
            changed += 1;
        }
    }
    changed as f32 / total_pixels as f32
}

/// Trả về `true` khi dải 5 ô shop thay đổi đủ lớn để xác nhận là một cú reroll thành công.
pub fn is_shop_changed(before: &RgbaImage, after: &RgbaImage) -> bool {
    changed_pixel_ratio(before, after) >= SHOP_CHANGED_RATIO_THRESHOLD
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_shop_returns_false() {
        let a = RgbaImage::new_solid(100, 20, [30, 40, 50, 255]);
        let b = a.clone();
        assert!(!is_shop_changed(&a, &b));
    }

    #[test]
    fn small_change_does_not_trigger_reroll() {
        let a = RgbaImage::new_solid(100, 20, [30, 40, 50, 255]);
        let mut b = a.clone();
        // Đổi 10% pixel (vd: chỉ rê chuột / hiệu ứng nhẹ trên 1 ô).
        for px in b.pixels.as_chunks_mut::<4>().0.iter_mut().take(200) {
            px.copy_from_slice(&[200, 200, 200, 255]);
        }
        assert!(!is_shop_changed(&a, &b));
    }

    #[test]
    fn full_shop_refresh_triggers_true() {
        let a = RgbaImage::new_solid(100, 20, [30, 40, 50, 255]);
        let b = RgbaImage::new_solid(100, 20, [140, 90, 40, 255]);
        assert!(is_shop_changed(&a, &b));
    }
}
