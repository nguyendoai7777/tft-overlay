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

## Lệnh

- Chạy dev: `bash tft-overlay/start.sh` (hoặc `bash start.sh tft-overlay` / `pwsh start.ps1 tft-overlay` ở gốc)
- Build phát hành: `bash tft-overlay/build.sh` / `pwsh tft-overlay/build.ps1` (hoặc `build.* --project tft-overlay` ở gốc)
- Kiểm xanh (trong worktree `.claude/worktrees/tft-overlay-w<N>`, `CARGO_TARGET_DIR=tft-overlay/target/w<N>`):
  - `cargo build`
  - `cargo clippy --all-targets -- -D warnings`
  - `cargo test`
  - `cargo deny check licenses`
  - `node ../tools/check-size.mjs`
