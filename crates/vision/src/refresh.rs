//! Đọc nút Đổi lại: nút có đang hiện không, lượt đổi kế tiếp mất 2 vàng (`Paid`) hay miễn phí (`Free`).

use tft_overlay_core::stats::RollKind;

use crate::RgbaImage;

/// Ngưỡng tỉ lệ pixel vàng đồng xu / mũi tên đổi lại tối thiểu trong nút Refresh để nhận diện `Paid`.
/// Đo thực tế trên HUD TFT 16:9 đạt ~1.5% (màn loading nhiễu ~0.4%); đặt ngưỡng 0.7% cho biên an toàn.
const GOLD_COIN_RATIO_THRESHOLD: f32 = 0.007;
/// Ngưỡng tỉ lệ pixel xanh ngọc/lục đặc trưng của huy hiệu Free roll.
const FREE_ACCENT_RATIO_THRESHOLD: f32 = 0.025;
/// Ngưỡng tỉ lệ chữ trắng sáng ("Đổi lại" / "Refresh" / số) tối thiểu để xác nhận nút Refresh đang hiện.
const WHITE_TEXT_RATIO_THRESHOLD: f32 = 0.007;
/// Ngưỡng tỉ lệ chữ trắng tinh (R,G,B >= 215) tối thiểu để phân biệt nút Free đang sáng với nút bị xám disabled do hết tiền.
const CRISP_WHITE_RATIO_THRESHOLD: f32 = 0.005;

/// Ngưỡng tỉ lệ nền tối tối thiểu của hộp nút Refresh.
const DARK_BG_RATIO_THRESHOLD: f32 = 0.45;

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

/// Nút mất tiền chụp từ game thật (1920×1027), chỉ độ sáng.
const PAID_BUTTON: &[u8; PAID_W * PAID_H] = include_bytes!("../assets/refresh_paid_192x68.luma");
const PAID_W: usize = 192;
const PAID_H: usize = 68;
/// Ô đồng xu và ô số "2" trong ảnh mẫu: (x, y, rộng, cao).
const COIN: (usize, usize, usize, usize) = (24, 45, 16, 14);
const DIGIT: (usize, usize, usize, usize) = (41, 45, 13, 17);
/// Cả đồng xu lẫn số "2" phải giống mẫu từ mức này.
const PRICE_MATCH: f32 = 0.75;
/// HUD lệch vài pixel, to nhỏ chút ít theo cỡ cửa sổ ⇒ dò quanh vị trí mẫu.
const PRICE_SHIFT: i32 = 6;
const PRICE_SCALES: [f32; 5] = [0.92, 0.96, 1.0, 1.04, 1.08];

/// Độ giống giữa dòng giá trên nút và "đồng xu 2" (điểm của phần kém giống hơn, tối đa 1).
///
/// Không dựa vào màu vàng: mũi tên trên nút luôn vàng, kể cả khi lượt đổi miễn phí.
pub fn paid_price_score(image: &RgbaImage) -> f32 {
    if !image.is_valid() {
        return 0.0;
    }
    let base = image.width as f32 / PAID_W as f32;
    let mut best = 0.0f32;
    for scale in PRICE_SCALES {
        for dy in -PRICE_SHIFT..=PRICE_SHIFT {
            for dx in -PRICE_SHIFT..=PRICE_SHIFT {
                let at = (scale * base, dx as f32 * base, dy as f32 * base);
                let coin = patch_correlation(image, COIN, at);
                if coin > best {
                    best = best.max(coin.min(patch_correlation(image, DIGIT, at)));
                }
            }
        }
    }
    best
}

fn patch_correlation(
    image: &RgbaImage,
    (px, py, pw, ph): (usize, usize, usize, usize),
    (scale, dx, dy): (f32, f32, f32),
) -> f32 {
    let (mut sa, mut sb, mut saa, mut sbb, mut sab) = (0f32, 0f32, 0f32, 0f32, 0f32);
    for y in py..py + ph {
        for x in px..px + pw {
            let a = f32::from(PAID_BUTTON[y * PAID_W + x]);
            let b = luma_at(image, (x as f32 + 0.5) * scale + dx, (y as f32 + 0.5) * scale + dy);
            sa += a;
            sb += b;
            saa += a * a;
            sbb += b * b;
            sab += a * b;
        }
    }
    let n = (pw * ph) as f32;
    let (va, vb) = (saa - sa * sa / n, sbb - sb * sb / n);
    // Vùng gần như trơn không mang hình gì để so.
    if vb < n * 25.0 {
        return 0.0;
    }
    (sab - sa * sb / n) / (va * vb).sqrt()
}

/// Độ sáng nội suy tại toạ độ thực (tâm pixel ở .5); ngoài ảnh lấy pixel mép.
fn luma_at(image: &RgbaImage, x: f32, y: f32) -> f32 {
    let (x, y) = (x - 0.5, y - 0.5);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let pixel = |cx: f32, cy: f32| {
        let cx = cx.clamp(0.0, image.width as f32 - 1.0) as usize;
        let cy = cy.clamp(0.0, image.height as f32 - 1.0) as usize;
        let i = (cy * image.width as usize + cx) * 4;
        image.pixels[i..i + 3].iter().map(|v| f32::from(*v)).sum::<f32>() / 3.0
    };
    let top = pixel(x0, y0) * (1.0 - fx) + pixel(x0 + 1.0, y0) * fx;
    let bottom = pixel(x0, y0 + 1.0) * (1.0 - fx) + pixel(x0 + 1.0, y0 + 1.0) * fx;
    top * (1.0 - fy) + bottom * fy
}

/// Giá của lượt đổi theo ảnh nút ngay trước khi shop đổi: thấy "đồng xu 2" ⇒ `Paid`, dòng giá khác đi ⇒ `Free`.
pub fn classify_refresh_button(image: &RgbaImage) -> RollKind {
    if paid_price_score(image) >= PRICE_MATCH { RollKind::Paid } else { RollKind::Free }
}

/// Kiểm tra nút Refresh có đang hiện diện thật trên HUD không (cần cả nền nút tối lẫn chữ trắng sáng
/// "Đổi lại" / "Refresh" để loại trừ màn hình loading tối hoặc chuyển cảnh).
pub fn is_refresh_button_visible(image: &RgbaImage) -> bool {
    if !image.is_valid() {
        return false;
    }
    let total = (image.width as usize) * (image.height as usize);
    let mut dark = 0usize;
    let mut white_text = 0usize;
    for px in image.pixels.as_chunks::<4>().0 {
        let (r, g, b) = (px[0], px[1], px[2]);
        if r <= 90 && g <= 90 && b <= 100 {
            dark += 1;
        }
        if r >= 190 && g >= 190 && b >= 190 {
            white_text += 1;
        }
    }
    (dark as f32 / total as f32) >= DARK_BG_RATIO_THRESHOLD
        && (white_text as f32 / total as f32) >= WHITE_TEXT_RATIO_THRESHOLD
}

/// Kiểm tra nút Refresh có đang ở trạng thái **bấm được (enabled)** hay không.
/// Khi người chơi hết tiền (`< 2g`, không có free roll), nút "Đổi lại • 2" bị làm mờ xám:
/// không có vàng đồng, không có xanh ngọc và chữ bị xám tối (`< 215`) ⇒ trả về `false` để không đếm nhầm thành Free.
pub fn is_refresh_button_enabled(image: &RgbaImage) -> bool {
    if !is_refresh_button_visible(image) {
        return false;
    }
    let m = analyze_refresh_button(image);
    if m.gold_ratio >= GOLD_COIN_RATIO_THRESHOLD || m.free_accent_ratio >= FREE_ACCENT_RATIO_THRESHOLD {
        return true;
    }
    let total = (image.width as usize) * (image.height as usize);
    let crisp_white = image
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| px[0] >= 215 && px[1] >= 215 && px[2] >= 215)
        .count();
    (crisp_white as f32 / total as f32) >= CRISP_WHITE_RATIO_THRESHOLD
}

const fn is_gold_coin_pixel(r: u8, g: u8, b: u8) -> bool {
    r >= 150 && g >= 115 && b <= 120 && r > g && g > b && (r - b) >= 45
}

const fn is_free_accent_pixel(r: u8, g: u8, b: u8) -> bool {
    g >= 160 && b >= 140 && r <= 120 && g > r
}

#[cfg(test)]
fn button_from_luma(luma: &[u8]) -> RgbaImage {
    let mut img = RgbaImage::new_solid(PAID_W as u32, PAID_H as u32, [0, 0, 0, 255]);
    for (px, luma) in img.pixels.as_chunks_mut::<4>().0.iter_mut().zip(luma) {
        px[..3].fill(*luma);
    }
    img
}

#[cfg(test)]
pub(crate) fn paid_button() -> RgbaImage {
    button_from_luma(PAID_BUTTON)
}

/// Nút khi còn lượt miễn phí, chụp từ game thật: giá 0, kèm số lượt còn lại cạnh mũi tên.
#[cfg(test)]
pub(crate) fn free_button() -> RgbaImage {
    button_from_luma(include_bytes!("../assets/refresh_free_192x68.luma"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resized(src: &RgbaImage, scale: f32, dx: f32, dy: f32, gain: f32) -> RgbaImage {
        let (w, h) = ((src.width as f32 * scale) as u32, (src.height as f32 * scale) as u32);
        let mut img = RgbaImage::new_solid(w, h, [0, 0, 0, 255]);
        for (i, px) in img.pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = ((i as u32 % w) as f32 + 0.5, (i as u32 / w) as f32 + 0.5);
            px[..3].fill((luma_at(src, x / scale + dx, y / scale + dy) * gain).min(255.0) as u8);
        }
        img
    }

    #[test]
    fn real_paid_button_is_paid_at_other_sizes_and_brightness() {
        for (scale, dx, dy, gain) in
            [(1.0, 0.0, 0.0, 1.0), (1.0, 3.0, -2.0, 1.2), (1.333, 0.0, 1.0, 1.0), (2.0, -2.0, 0.0, 0.6), (0.75, 1.0, 1.0, 1.0)]
        {
            let img = resized(&paid_button(), scale, dx, dy, gain);
            assert_eq!(classify_refresh_button(&img), RollKind::Paid, "scale {scale} score {}", paid_price_score(&img));
        }
    }

    #[test]
    fn real_free_button_is_free_at_other_sizes_and_brightness() {
        for (scale, gain) in [(1.0, 1.0), (1.0, 1.2), (1.333, 1.0), (2.0, 0.6), (0.75, 1.0)] {
            let img = resized(&free_button(), scale, 0.0, 0.0, gain);
            assert_eq!(classify_refresh_button(&img), RollKind::Free, "scale {scale} score {}", paid_price_score(&img));
        }
    }

    /// Chấm điểm mọi ảnh nút bản debug đã ghi: `cargo test -p tft-overlay-vision score_recorded -- --ignored --nocapture`.
    #[test]
    #[ignore = "cần ảnh trong .ignores/rolls"]
    fn score_recorded_buttons() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.ignores/rolls");
        for dir in std::fs::read_dir(root).unwrap().flatten().filter(|d| d.path().is_dir()) {
            for file in std::fs::read_dir(dir.path()).unwrap().flatten() {
                let name = file.path().display().to_string();
                if !name.ends_with("_button.bmp") {
                    continue;
                }
                let bytes = std::fs::read(file.path()).unwrap();
                let size = |at: usize| i32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()).unsigned_abs();
                let img = RgbaImage { width: size(18), height: size(22), pixels: bytes[54..].to_vec() };
                println!("{:.2} {:?} {name}", paid_price_score(&img), classify_refresh_button(&img));
            }
        }
    }

    /// Game có thể ghi số lượt miễn phí cạnh biểu tượng khác, hoặc ghi giá 0: thiếu một trong hai phần đều là miễn phí.
    #[test]
    fn coin_or_digit_alone_is_free() {
        for (px, py, pw, ph) in [COIN, DIGIT] {
            let mut img = paid_button();
            for y in py..py + ph {
                for x in px..px + pw {
                    // Hình vành khuyên, giống số 0.
                    let (u, v) = ((x - px) as f32 / pw as f32 - 0.5, (y - py) as f32 / ph as f32 - 0.5);
                    let ring = (0.28..0.42).contains(&(u * u + v * v).sqrt());
                    img.pixels[(y * PAID_W + x) * 4..][..3].fill(if ring { 220 } else { 40 });
                }
            }
            assert_eq!(classify_refresh_button(&img), RollKind::Free, "score {}", paid_price_score(&img));
        }
    }

    #[test]
    fn plain_dark_area_is_not_a_button() {
        let img = RgbaImage::new_solid(100, 40, [24, 38, 52, 255]);
        // Nền tối trơn như màn loading (không có chữ trắng) không được coi là nút Refresh đang hiện.
        assert!(!is_refresh_button_visible(&img));
    }

    #[test]
    fn disabled_grey_button_when_out_of_gold_is_not_enabled() {
        let mut img = RgbaImage::new_solid(100, 40, [24, 34, 44, 255]);
        // Nút bị làm xám khi < 2g: chữ xám ~195 (qua ngưỡng visible 190 nhưng dưới trắng tinh 215), không có vàng/xanh ngọc.
        for px in img.pixels.as_chunks_mut::<4>().0.iter_mut().take(60) {
            px.copy_from_slice(&[195, 195, 195, 255]);
        }
        assert!(is_refresh_button_visible(&img));
        assert!(!is_refresh_button_enabled(&img));
    }

    #[test]
    fn refresh_button_with_dark_bg_and_white_label_is_visible() {
        let mut img = RgbaImage::new_solid(100, 40, [24, 38, 52, 255]);
        // ~1.5% pixel chữ trắng như "Đổi lại" trên HUD thật.
        for px in img.pixels.as_chunks_mut::<4>().0.iter_mut().take(60) {
            px.copy_from_slice(&[225, 225, 225, 255]);
        }
        assert!(is_refresh_button_visible(&img));
    }
}
