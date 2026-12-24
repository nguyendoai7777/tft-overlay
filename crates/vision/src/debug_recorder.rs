//! Chỉ bản debug trên Windows: ghi mốc thời gian + ảnh HUD quanh mỗi lần shop đổi vào `.ignores/rolls/<phiên>/` để đối
//! chiếu khi đếm sai. Ảnh chỉ gồm dải shop và nút Đổi lại; tối đa `MAX_IMAGES` ảnh mỗi phiên.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::RgbaImage;
use crate::detector::Observation;
use crate::refresh::paid_price_score;

const MAX_IMAGES: usize = 300;

pub struct Recorder {
    dir: PathBuf,
    start: Instant,
    images: usize,
    last: Option<(RgbaImage, RgbaImage)>,
}

impl Recorder {
    pub fn new() -> Self {
        let id = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.ignores/rolls").join(id.to_string());
        Self { dir, start: Instant::now(), images: 0, last: None }
    }

    pub fn note(&self, text: &str) {
        let _ = fs::create_dir_all(&self.dir);
        if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(self.dir.join("log.txt")) {
            let _ = writeln!(file, "{:>8} {text}", self.start.elapsed().as_millis());
        }
    }

    pub fn frame(&mut self, seen: Observation, price_tag: Option<&RgbaImage>, shop: &RgbaImage, refresh: &RgbaImage) {
        if seen != Observation::Unchanged {
            let score = price_tag.map_or(0.0, paid_price_score);
            self.note(&format!("{seen:?} paid_score={score:.2} image={}", self.images));
            if self.images < MAX_IMAGES {
                if let Some((old_shop, old_refresh)) = &self.last {
                    self.save("before", old_shop, price_tag.unwrap_or(old_refresh));
                }
                self.save("after", shop, refresh);
                self.images += 1;
            }
            self.last = None;
        }
        // Ảnh "before" là khung đầu tiên sau lần đổi trước: chắc chắn thuộc shop cũ.
        if self.last.is_none() {
            self.last = Some((shop.clone(), refresh.clone()));
        }
    }

    fn save(&self, tag: &str, shop: &RgbaImage, refresh: &RgbaImage) {
        for (part, image) in [("shop", shop), ("button", refresh)] {
            let _ = fs::write(self.dir.join(format!("{:03}_{tag}_{part}.bmp", self.images)), bmp(image));
        }
    }
}

/// BMP 32 bit, hàng từ trên xuống.
fn bmp(image: &RgbaImage) -> Vec<u8> {
    let size = image.pixels.len() as u32;
    let mut out = Vec::with_capacity(54 + image.pixels.len());
    out.extend_from_slice(b"BM");
    for v in [54 + size, 0, 54, 40, image.width, (image.height as i32).wrapping_neg() as u32, 1 | (32 << 16), 0, size, 0, 0, 0, 0] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for p in image.pixels.as_chunks::<4>().0 {
        out.extend_from_slice(&[p[2], p[1], p[0], 255]);
    }
    out
}
