# tft-overlay

App desktop overlay hỗ trợ TFT (Rust + GPUI + `materiant`, D-6). Luật chung workspace ở `../GEMINI.md` / `../CLAUDE.md`;
quyết định riêng ở `../.agents/rules/decisions-tft-overlay.md` (T-*).

## Bố cục

- `crates/` — workspace Rust (cập nhật khi khởi tạo crate: `core`, `app`…)
- `i18n/{vi,en}.toml` — chuỗi giao diện (không hardcode chữ tiếng Việt trong mã UI)
- `plan/` — lộ trình `ROADMAP.md`, task `tft-overlay-gd<N>_<NN>_<slug>.md`, việc treo `_backlog.md`
- `packaging/`, `start.sh`, `build.sh`, `build.ps1` — chạy dev và đóng gói theo OS

## Luật riêng

- Mọi định danh tiếng Anh; chữ giao diện qua catalog i18n (`vi`, `en`), không thêm dấu ba chấm (`...` / `…`) vào sau chữ (D-34).
- Dùng `materiant` qua `../materiant`, gọi `devtool::init(cx)` sau `materiant::init(cx)` (D-25).
- Mã chỉ một OS gọi ⇒ gắn cùng `#[cfg(target_os = …)]` như chỗ gọi.
- Trần cỡ tệp (D-31): `.rs` ≤ 500 dòng (không tính `#[cfg(test)]`), test ≤ 800, hàm mới ≤ 80.

## Bẫy

- **Exe chạy ở mức toàn vẹn Low thì không đếm được phím / click** (23/12/2026): thư mục mang nhãn `Low Mandatory Level` (soát:
  `icacls <thư mục>`) truyền nhãn cho exe build ra trong đó; hook, Raw Input, `GetAsyncKeyState` đều im lặng dù cài hook báo
  thành công. App tự sửa (`crates/app/src/rights.rs`): lúc mở thấy exe mang nhãn Low thì xin UAC một lần, gỡ nhãn
  khỏi đúng tệp exe rồi nhờ Explorer mở lại (tiến trình Low tự mở con thì con vẫn Low); từ chối ⇒ nút "Cấp quyền" trên overlay.
- Bản phát hành Windows là **một tệp exe** (`tft-overlay_<version>_win_x64.exe`), C runtime gộp sẵn (`.cargo/config.toml`,
  `crt-static`); đừng thêm thứ gì phải nằm cạnh exe.
- Shop đổi sau khi server trả lời ⇒ không so ảnh ở mốc cố định sau cú bấm; `RollTracker` (`crates/vision/src/detector.rs`) xếp
  cú bấm vào hàng đợi, mỗi lần shop đổi lấy ra một cú.
- Mất tiền hay miễn phí đọc ở **dòng giá** của nút (mẫu "đồng xu 2" trong `crates/vision/assets/`): nút miễn phí ghi giá 0, có số
  lượt còn lại cạnh mũi tên. Không đoán theo màu vàng (mũi tên, viền luôn có vàng).
- Không có cú bấm thì không đếm; đếm theo hình chỉ bật khi Windows ghi nhận input mà hook im lặng (`InputProbe`).
- Đếm sai: bản debug ghi mốc thời gian + ảnh HUD mỗi lần shop đổi vào `.ignores/rolls/<phiên>/` (gitignore) để đối chiếu.
- Xem giao diện: `pwsh tft-overlay/tools/ui-check/check.ps1` chụp overlay / thu gọn / cài đặt trên desktop ẩn (chủ dự án đang chơi
  vẫn chạy được). Không mở exe thử từ `.ignores/` (nhãn Low ⇒ bật UAC), không đặt cửa sổ ở toạ độ màn phụ (GPUI mở to cả màn chính).
- Cửa sổ `PopUp` của GPUI là cửa sổ công cụ, không vào thanh tác vụ / nhóm Apps của Task Manager ⇒ `platform::show_as_app` đổi kiểu.
  Icon: sửa `packaging/icons/gen-icons.mjs` rồi chạy lại; tên + icon exe nhúng ở `crates/app/build.rs`.
- Thử hook / tốc độ chụp trên máy thật: `cargo test -p tft-overlay-vision windows_backend -- --ignored --nocapture`.

## Lệnh

- Chạy dev: `bash tft-overlay/start.sh` (hoặc `bash start.sh tft-overlay` / `pwsh start.ps1 tft-overlay` ở gốc)
- Build phát hành: `bash tft-overlay/build.sh` / `pwsh tft-overlay/build.ps1` (hoặc `build.* --project tft-overlay` ở gốc)
- Kiểm xanh (trong worktree `.claude/worktrees/tft-overlay-w<N>`, `CARGO_TARGET_DIR=tft-overlay/target/w<N>`):
  - `cargo build`
  - `cargo clippy --all-targets -- -D warnings`
  - `cargo test`
  - `cargo deny check licenses`
  - `node ../tools/check-size.mjs`
