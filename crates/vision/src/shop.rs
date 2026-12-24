//! "Vân" của dải 5 ô shop: đọc thanh tên ở đáy mỗi ô để biết ô nào đã đổi sang tướng khác.
//!
//! Chỉ nhìn thanh tên (không nhìn tranh tướng) nên hiệu ứng lấp lánh, nâng sao trên tranh không gây nhiễu; so bằng hệ số
//! tương quan nên ô tối đi / mất màu vì hết tiền vẫn là cùng một tướng.

use crate::RgbaImage;

pub const SLOT_COUNT: usize = 5;
const GRID_W: usize = 32;
const GRID_H: usize = 8;
const CELLS: usize = GRID_W * GRID_H;
/// Thanh tên nằm ở 25% đáy ô.
const FOOTER_TOP: f32 = 0.75;
/// Bỏ viền trái / phải của ô (khe giữa hai ô).
const SIDE_MARGIN: f32 = 0.05;
/// Tương quan dưới mức này ⇒ chữ trên thanh tên đã khác (đo ở game thật: cùng shop ≥ 0,98, khác tướng ≤ 0,66).
const SAME_CORRELATION: f32 = 0.85;
/// Trừ độ sáng trung bình của chừng này ô lưới mỗi bên: bỏ vệt sáng lướt qua thẻ bạc, chỉ giữ nét chữ.
const GLOW_RADIUS: usize = 3;
/// Độ lệch chuẩn độ sáng dưới mức này ⇒ ô trơn, không có chữ (đã mua).
const EMPTY_STD_DEV: f32 = 4.0;

#[derive(Debug, Clone, PartialEq)]
struct SlotPrint {
    /// Nét chữ trên từng ô lưới (đã bỏ vệt sáng), chuẩn hoá để so tương quan.
    cells: [f32; CELLS],
    empty: bool,
}

impl SlotPrint {
    fn same_as(&self, other: &Self) -> bool {
        if self.empty || other.empty {
            return self.empty == other.empty;
        }
        let dot: f32 = self.cells.iter().zip(&other.cells).map(|(a, b)| a * b).sum();
        dot / CELLS as f32 >= SAME_CORRELATION
    }
}

/// Số ô khác nhau giữa hai lần nhìn shop.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SlotChanges {
    /// Ô nay hiện tướng khác (roll, hoặc shop tự làm mới).
    pub refilled: usize,
    /// Ô nay trống (mua tướng).
    pub emptied: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShopPrint {
    slots: [SlotPrint; SLOT_COUNT],
}

impl ShopPrint {
    pub fn read(shop: &RgbaImage) -> Option<Self> {
        if !shop.is_valid() || (shop.width as usize) < SLOT_COUNT * GRID_W || (shop.height as usize) < GRID_H * 4 {
            return None;
        }
        Some(Self { slots: std::array::from_fn(|slot| read_slot(shop, slot)) })
    }

    /// So với `base`, chỉ tính ô đã đứng yên (giống `previous`, khung ngay trước) để không đọc giữa hoạt ảnh lật thẻ.
    pub fn settled_changes(&self, previous: &Self, base: &Self) -> SlotChanges {
        let mut changes = SlotChanges::default();
        for ((now, prev), base) in self.slots.iter().zip(&previous.slots).zip(&base.slots) {
            if !now.same_as(prev) || now.same_as(base) {
                continue;
            }
            if now.empty {
                changes.emptied += 1;
            } else {
                changes.refilled += 1;
            }
        }
        changes
    }
}

fn read_slot(shop: &RgbaImage, slot: usize) -> SlotPrint {
    let (w, h) = (shop.width as usize, shop.height as usize);
    let slot_w = w as f32 / SLOT_COUNT as f32;
    let x0 = slot_w * (slot as f32 + SIDE_MARGIN);
    let cell_w = slot_w * (1.0 - 2.0 * SIDE_MARGIN) / GRID_W as f32;
    let y0 = h as f32 * FOOTER_TOP;
    let cell_h = (h as f32 - y0) / GRID_H as f32;

    let mut cells = [0f32; CELLS];
    for (i, cell) in cells.iter_mut().enumerate() {
        let (col, row) = ((i % GRID_W) as f32, (i / GRID_W) as f32);
        let left = (x0 + col * cell_w) as usize;
        let right = ((x0 + (col + 1.0) * cell_w) as usize).clamp(left + 1, w);
        let top = (y0 + row * cell_h) as usize;
        let bottom = ((y0 + (row + 1.0) * cell_h) as usize).clamp(top + 1, h);
        let mut sum = 0u32;
        for y in top..bottom {
            let line = &shop.pixels[(y * w + left) * 4..(y * w + right) * 4];
            sum += line.as_chunks::<4>().0.iter().map(|p| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])).sum::<u32>();
        }
        *cell = sum as f32 / (3 * (right - left) * (bottom - top)) as f32;
    }

    let mean = cells.iter().sum::<f32>() / CELLS as f32;
    let std_dev = (cells.iter().map(|c| (c - mean).powi(2)).sum::<f32>() / CELLS as f32).sqrt();
    let empty = std_dev < EMPTY_STD_DEV;
    if !empty {
        cells = without_glow(&cells);
        let rms = (cells.iter().map(|c| c * c).sum::<f32>() / CELLS as f32).sqrt().max(f32::EPSILON);
        for cell in &mut cells {
            *cell /= rms;
        }
    }
    SlotPrint { cells, empty }
}

/// Độ chênh của từng ô lưới so với các ô lân cận cùng hàng.
fn without_glow(cells: &[f32; CELLS]) -> [f32; CELLS] {
    std::array::from_fn(|i| {
        let (row, col) = (i / GRID_W * GRID_W, i % GRID_W);
        let near = &cells[row + col.saturating_sub(GLOW_RADIUS)..=row + (col + GLOW_RADIUS).min(GRID_W - 1)];
        cells[i] - near.iter().sum::<f32>() / near.len() as f32
    })
}

/// Dựng ảnh shop giả cho test: mỗi số là một "tướng" (0 = ô trống).
#[cfg(test)]
pub(crate) fn fake_shop(champions: [u32; SLOT_COUNT], brightness: f32) -> RgbaImage {
    let (w, h) = (960usize, 140usize);
    let mut img = RgbaImage::new_solid(w as u32, h as u32, [18, 20, 24, 255]);
    for y in 105..h {
        for x in 0..w {
            let champion = champions[x / 192];
            if champion == 0 {
                continue;
            }
            // Khối 6×5 px bật / tắt theo hàm băm của (tướng, cột, hàng) thay cho nét chữ.
            let (cx, cy) = ((x % 192 / 6) as u32, ((y - 105) / 5) as u32);
            let mut hash = champion.wrapping_mul(0x9E37_79B1) ^ cx.wrapping_mul(0x85EB_CA77) ^ cy.wrapping_mul(0xC2B2_AE3D);
            hash = (hash ^ (hash >> 15)).wrapping_mul(0x2C1B_3C6D);
            let luma = if (hash ^ (hash >> 13)) & 3 == 0 { 210.0 } else { 45.0 };
            let v = (luma * brightness) as u8;
            let at = (y * w + x) * 4;
            img.pixels[at..at + 3].copy_from_slice(&[v, v, v]);
        }
    }
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changes(before: [u32; 5], after: [u32; 5], brightness: f32) -> SlotChanges {
        let base = ShopPrint::read(&fake_shop(before, 1.0)).unwrap();
        let now = ShopPrint::read(&fake_shop(after, brightness)).unwrap();
        now.settled_changes(&now, &base)
    }

    #[test]
    fn different_champions_are_refilled_slots() {
        let c = changes([1, 2, 3, 4, 5], [6, 7, 3, 8, 9], 1.0);
        assert_eq!(c, SlotChanges { refilled: 4, emptied: 0 });
    }

    #[test]
    fn dimmed_shop_is_the_same_shop() {
        assert_eq!(changes([1, 2, 3, 4, 5], [1, 2, 3, 4, 5], 0.5), SlotChanges::default());
    }

    #[test]
    fn glow_sweeping_over_cards_is_the_same_shop() {
        let base = fake_shop([1, 2, 3, 4, 5], 0.7);
        let mut lit = base.clone();
        for (i, px) in lit.pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let glow = (i % 960 % 192) as f32 / 192.0 * 70.0;
            px[..3].iter_mut().for_each(|v| *v = v.saturating_add(glow as u8));
        }
        let (base, lit) = (ShopPrint::read(&base).unwrap(), ShopPrint::read(&lit).unwrap());
        assert_eq!(lit.settled_changes(&lit, &base), SlotChanges::default());
    }

    #[test]
    fn bought_slots_are_emptied() {
        assert_eq!(changes([1, 2, 3, 4, 5], [0, 0, 0, 4, 5], 1.0), SlotChanges { refilled: 0, emptied: 3 });
    }

    #[test]
    fn slots_still_animating_are_not_counted() {
        let base = ShopPrint::read(&fake_shop([1, 2, 3, 4, 5], 1.0)).unwrap();
        let now = ShopPrint::read(&fake_shop([6, 7, 8, 9, 10], 1.0)).unwrap();
        assert_eq!(now.settled_changes(&base, &base), SlotChanges::default());
    }
}
