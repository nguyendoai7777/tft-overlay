# tft-overlay-gd1_02 — Bộ chuẩn hoá ROI & phân loại roll Paid(2) / Free(0)

| Thuộc tính | Giá trị |
|---|---|
| Trạng thái | ✅ (18/12/2026) |
| Repo | `tft-overlay` |
| Cỡ | M (~400 dòng) |
| Phụ thuộc | `tft-overlay-gd1_01` |
| Quyết định áp dụng | D-31, T-1 |
| Phụ thuộc mới | — (thuần Rust thao tác buffer BGRA/RGBA) |
| File đụng tới | `crates/vision/src/{lib,roi,diff,refresh,detector}.rs` (MỚI / SỬA) |

## 1. Làm gì

- Chuẩn hoá bảng toạ độ ROI theo tỉ lệ cửa sổ game (chuẩn 16:9, tự co giãn theo `WindowRect { x, y, w, h }`, hỗ trợ offset tuỳ chỉnh từ `Config` cho màn ultrawide / HUD scale):
  - `refresh_button`: vùng nút Đổi lại / Refresh (góc dưới trái thanh shop).
  - `shop_slots`: 5 vùng thẻ tướng trong shop (để kiểm tra ảnh shop có đổi thật hay không).
- Cài đặt `FrameDiff` so sánh ảnh `shop_slots` trước và sau cú trigger (tính MAD / tỉ lệ pixel khác ngưỡng) để trả về `shop_changed: bool` (loại bỏ bấm `D` khi đang gõ chat, hết tiền, hoặc ở Carousel).
- Cài đặt `RefreshClassifier` phân loại nút Refresh trước cú bấm thành `Paid` (hiển thị giá `2` màu vàng/trắng chuẩn) hoặc `Free` (hiển thị chữ/nhãn miễn phí hoặc huy hiệu free roll màu xanh/sáng, không có chữ số `2` chuẩn), có ngưỡng tin cậy + fallback an toàn.
- Cài đặt máy trạng thái `RollDetector` (debounce theo thời gian ~250ms, chống đếm đúp khi giữ phím `D` hoặc double-click): nhận `(before_snapshot, after_snapshot)` ⇒ `Option<RollKind>`.
- Viết bộ unit test đầy đủ với ảnh mẫu tổng hợp (synthetic RGBA buffers) cho mọi ca biên: roll mất tiền, roll free, bấm hụt (shop không đổi), giữ phím (debounce), đổi độ phân giải 1080p / 1440p / 4K.

## 2. Không làm trong task này

- Không gọi Win32 API hay chụp màn hình thật (để `gd1_03`).
- Không đọc Stage, tên tướng hay Augment (ngoài phạm vi T-1).

## 3. Nghiệm thu

- Toàn bộ unit test trong `tft-overlay-vision` chạy xanh trên Linux, macOS, Windows không cần game mở.
- Xác nhận đúng `Paid` vs `Free` và trả `None` khi `shop_changed == false`.
