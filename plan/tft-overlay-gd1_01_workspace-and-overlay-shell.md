# tft-overlay-gd1_01 — Khung Cargo workspace & cửa sổ overlay bộ đếm reroll

| Thuộc tính | Giá trị |
|---|---|
| Trạng thái | ✅ (18/12/2026) |
| Repo | `tft-overlay` |
| Cỡ | M (~450 dòng) |
| Phụ thuộc | — |
| Quyết định áp dụng | D-2, D-6, D-10, D-13, D-20, D-25, D-31, D-34, T-1 |
| Phụ thuộc mới | `materiant`, `devtool`, `serde`, `serde_json`, `log`, `toml` (đều MIT/Apache-2.0) |
| File đụng tới | `Cargo.toml`, `deny.toml`, `i18n/{vi,en}.toml`, `crates/core/*`, `crates/vision/*`, `crates/app/*` (MỚI) |

## 1. Làm gì

- Dựng Cargo workspace gồm 3 crate: `tft-overlay-core`, `tft-overlay-vision` (khung trait + kiểu ảnh ROI), `tft-overlay` (app GPUI + `materiant` + `devtool`).
- Thêm `deny.toml` theo chuẩn D-2 (cấm GPL/AGPL) và catalog i18n `i18n/vi.toml`, `i18n/en.toml` (có test kiểm khớp bộ khoá).
- Trong `crates/core`: triển khai `RollKind` (`Paid`, `Free`), `RollStats` (`total_rolls`, `paid_rolls`, `free_rolls`, `gold_spent()`), `MatchSession`, `Config` (vị trí overlay, độ mờ, phím tắt roll mặc định `D`, ngôn ngữ) + đọc/ghi JSON vào thư mục cấu hình (`tft-overlay.dev` ở bản debug).
- Trong `crates/app`: dựng cửa sổ overlay nhỏ gọn (always-on-top, không viền, kéo thả được, nền `cx.floating_surface()` tuỳ chọn theo D-10) hiển thị: Tổng vàng roll, Tổng lượt, Lượt mất tiền (2g), Lượt free, nút Reset. Ở bản debug thêm nút giả lập `+2g` / `+Free` để test UI ngay trên Linux/Windows không cần mở game.
- Kiểm xanh đủ 5 lệnh: `cargo build`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo deny check licenses`, `node ../tools/check-size.mjs`, và chạy thử `bash tft-overlay/start.sh --no-watch` (headless trên Linux).

## 2. Không làm trong task này

- Chưa viết code chụp màn hình thật hay hook phím Windows (để `gd1_02`, `gd1_03`).
- Chưa làm LCU API hay bảng lịch sử trận (để `gd1_04`).

## 3. Kiểu dữ liệu · cấu hình

- `RollKind`: `Paid` (2 vàng) | `Free` (0 vàng).
- `RollStats`: `paid_rolls: u32`, `free_rolls: u32`; hàm `total_rolls()`, `gold_spent() -> u32` (`paid_rolls * 2`), `record(kind)`, `reset()`.
- `Config` (`#[serde(rename_all = "camelCase")]`): `rollKey: String` (mặc định `"D"`), `toggleOverlayKey: String`, `lockKey: String`, `clickThrough: bool`, `translucent: bool`, `windowX: Option<f32>`, `windowY: Option<f32>`, `language: String`.

## 4. Nghiệm thu

- `cargo build`, `clippy --all-targets -- -D warnings`, `cargo test`, `cargo deny check licenses`, `node ../tools/check-size.mjs` đều xanh.
- Unit test phủ `RollStats` (cộng `Paid` tăng `paid_rolls` +1 và `gold_spent` +2; cộng `Free` tăng `free_rolls` +1 và `gold_spent` +0; `reset()` về 0), round-trip `Config` JSON, khớp khoá `vi.toml` / `en.toml`.
- `bash tft-overlay/start.sh` build và mở được cửa sổ overlay.
