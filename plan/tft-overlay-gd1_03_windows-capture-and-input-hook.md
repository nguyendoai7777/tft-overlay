# tft-overlay-gd1_03 — Backend Windows: chụp ROI, lắng nghe phím/click & click-through

| Thuộc tính | Giá trị |
|---|---|
| Trạng thái | 🔄 (đã xong code + cross-clippy `x86_64-pc-windows-msvc` xanh, chờ kiểm tay trên Windows với game TFT) |
| Repo | `tft-overlay` |
| Cỡ | M (~500 dòng) |
| Phụ thuộc | `tft-overlay-gd1_02` |
| Quyết định áp dụng | D-2, D-3, D-31, T-1 |
| Phụ thuộc mới | `windows` (MIT/Apache-2.0, chỉ `#[cfg(target_os = "windows")]`) |
| File đụng tới | `crates/vision/src/windows/*`, `crates/app/src/platform/*`, `crates/app/src/main.rs` |

## 1. Làm gì

- Backend Windows (`#[cfg(target_os = "windows")]`, giữ `stub` sạch cho Linux/macOS để không phát sinh cảnh báo `dead_code`):
  - Phát hiện cửa sổ game `League of Legends` đang foreground + lấy `WindowRect` client area.
  - Chụp siêu nhẹ đúng 2 vùng ROI (`refresh_button` + `shop_slots`) qua GDI `BitBlt` / `PrintWindow` (tốn < 1MB RAM, chỉ chụp khi cần hoặc vòng đệm nhẹ trước trigger).
  - Lắng nghe input toàn cục **chỉ đọc** (read-only `WH_KEYBOARD_LL` / `WH_MOUSE_LL`, không chặn/không sửa sự kiện, luôn `CallNextHookEx`): kích hoạt kiểm tra khi bấm phím `Config.rollKey` (mặc định `D`) hoặc click chuột trái vào vùng `refresh_button` trong khi cửa sổ game đang active.
- Nối luồng nền `RollDetector` ⇒ gửi `RollKind` về UI overlay để cập nhật số liệu tức thời.
- Hỗ trợ chế độ **click-through** (`WS_EX_TRANSPARENT | WS_EX_LAYERED` trên Windows) và phím tắt bật/tắt khoá để kéo di chuyển vị trí overlay, plus phím tắt ẩn/hiện overlay.

## 2. Không làm trong task này

- Tuyệt đối không đọc bộ nhớ process game, không inject DLL, không gửi phím/chuột.
- Chưa làm LCU API hay màn hình lịch sử (để `gd1_04`).

## 3. Nghiệm thu

- Build + clippy xanh trên Linux (nhánh stub không cảnh báo); trên Windows kiểm tay thực tế trong trận TFT (Borderless): bấm `D` khi có tiền tăng `paid_rolls` (+2g), bấm khi có free roll tăng `free_rolls` (+0g), bấm khi gõ chat / hết tiền không đếm nhầm.
