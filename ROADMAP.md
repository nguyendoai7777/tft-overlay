# Lộ trình tft-overlay

Quy ước task: `../.agents/rules/tasking-convention.md`. Việc treo: `plan/_backlog.md`. Quyết định riêng: `../.agents/rules/decisions-tft-overlay.md` (T-*).

## GĐ1 — Thống kê reroll (tổng / mất tiền 2g / miễn phí) (T-1)

Mục tiêu: overlay nhỏ gọn, an toàn với Vanguard (chỉ chụp ROI + lắng nghe input read-only), đếm chính xác tổng lượt roll, số lượt mất tiền (`2` vàng) và số lượt miễn phí (`0` vàng).

| Task | Mô tả | Phụ thuộc |
| --- | --- | --- |
| `plan/tft-overlay-gd1_01_workspace-and-overlay-shell.md` | Khung Cargo workspace (`core`, `vision`, `app`), `deny.toml`, i18n, cửa sổ overlay GPUI + `materiant` hiển thị bộ đếm reroll | — |
| `plan/tft-overlay-gd1_02_roi-detector-and-roll-classifier.md` | Bộ chuẩn hoá ROI + phát hiện `shop_changed` + phân loại nút Refresh `Paid(2)` / `Free(0)` (thuần Rust, test bằng fixture ảnh trên mọi OS) | `tft-overlay-gd1_01` |
| `plan/tft-overlay-gd1_03_windows-capture-and-input-hook.md` | Backend Windows: tìm cửa sổ TFT, lắng nghe phím Roll / click nút Refresh (read-only), chụp ROI, chế độ click-through | `tft-overlay-gd1_02` |
| `plan/tft-overlay-gd1_04_match-lifecycle-and-settings.md` | Tự phát hiện đầu/cuối trận (LCU API read-only), lưu lịch sử trận + bảng Cài đặt (phím tắt, chỉnh ROI, lịch sử) | `tft-overlay-gd1_03` |
