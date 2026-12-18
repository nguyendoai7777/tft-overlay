# tft-overlay-gd1_04 — Tự reset theo trận (LCU) & bảng Cài đặt / Lịch sử

| Thuộc tính | Giá trị |
|---|---|
| Trạng thái | 🔄 (đã xong LCU WinHttp polling + UI cài đặt/lịch sử + cross-clippy Windows xanh, chờ kiểm tay trên Windows với game TFT) |
| Repo | `tft-overlay` |
| Cỡ | M (~450 dòng) |
| Phụ thuộc | `tft-overlay-gd1_03` |
| Quyết định áp dụng | D-2, D-10, D-31, D-34, T-1 |
| Phụ thuộc mới | — (hoặc HTTP client nhẹ MIT/Apache-2.0 nếu đọc LCU local HTTPS) |
| File đụng tới | `crates/vision/src/lcu.rs`, `crates/core/src/history.rs`, `crates/app/src/settings/*` |

## 1. Làm gì

- Tự phát hiện bắt đầu / kết thúc trận TFT qua LCU API local (đọc tệp `lockfile` của League Client, chỉ gọi endpoint trạng thái gameflow `InProgress` ↔ `EndOfGame`, chỉ đọc):
  - Vào trận mới ⇒ tự reset bộ đếm.
  - Kết thúc trận ⇒ tự lưu bản ghi `MatchRecord { timestamp, total_rolls, paid_rolls, free_rolls, gold_spent }` vào lịch sử JSON (chỉ lưu nếu `total_rolls > 0`).
  - Nếu không tìm thấy LCU (hoặc người chơi tắt tự reset) ⇒ vẫn dùng nút Reset tay trên overlay bình thường.
- Dựng cửa sổ **Cài đặt & Lịch sử** (mở từ nút bánh răng trên overlay hoặc khay hệ thống):
  - Đổi phím tắt Roll (`D`), phím ẩn/hiện overlay, phím khoá/mở khoá kéo thả.
  - Bật/tắt nền trong suốt, tự reset theo trận.
  - Chỉnh nhanh độ lệch / tỉ lệ vùng ROI (cho màn ultrawide hoặc HUD scale khác 100%).
  - Danh sách lịch sử các trận gần đây + tổng trung bình vàng roll mỗi trận.

## 2. Không làm trong task này

- Chưa đóng gói bộ cài NSIS / `.deb` / `.dmg` (để sau khi nghiệm thu GĐ1).

## 3. Nghiệm thu

- Unit test cho parser `lockfile`, máy trạng thái chuyển đổi `GameflowPhase`, đọc/ghi `history.json`.
- Kiểm tay trên Windows: vào trận mới tự reset, hết trận tự ghi lịch sử, đổi phím tắt Roll có tác dụng ngay.
