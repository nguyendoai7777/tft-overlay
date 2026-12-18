#!/usr/bin/env bash
# Mở tft-overlay bản debug để xem tay: build `tft-overlay` rồi chạy. Gốc workspace gọi sang đây (`bash start.sh tft-overlay`);
# chạy thẳng cũng được, kể cả từ worktree (build ở tft-overlay/target/w<N>):
#   bash tft-overlay/start.sh [--no-watch]
# Bản debug dùng thư mục cấu hình riêng `tft-overlay.dev` nên không đụng bản đã cài; có inspector: Ctrl+Shift+I, Ctrl+Shift+C.
# Mặc định theo dõi mã (tools/watch-run.mjs của gốc): lưu tệp ⇒ build lại, đóng app cũ, mở bản mới (mất trạng thái đang mở).
# --no-watch hoặc XDESKTOP_NO_WATCH=1: build rồi chạy một lần.
#   bash tft-overlay/start.sh --plans   chưa có plan ⇒ in rỗng (start.sh gốc bỏ bước hỏi plan)
set -euo pipefail
repo="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$repo"
until [ -f "$root/tools/script-lib.sh" ]; do
  [ "$root" != / ] || { echo "Không thấy gốc workspace xdesktop (tools/script-lib.sh) phía trên $repo" >&2; exit 1; }
  root="$(dirname "$root")"
done
. "$root/tools/script-lib.sh"
repo="$(xd_path "$repo")"

xd_parse_watch "$@"
app_args=()
for a in "${xd_args[@]+"${xd_args[@]}"}"; do
  case "$a" in
    --plans) exit 0 ;;
    -h|--help|help) sed -n '2,/^set -euo/p' "$0" | grep '^#' | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) app_args+=("$a") ;;
  esac
done

[ -f "$repo/Cargo.toml" ] || { echo "Chưa khởi tạo Cargo.toml trong $repo." >&2; exit 1; }

# Master build ở tft-overlay/target/start; worktree w<N> build ở tft-overlay/target/w<N> (D-18).
export CARGO_TARGET_DIR="$root/tft-overlay/target/$(xd_target_name "$repo" tft-overlay)"
echo "tft-overlay từ $repo"

m="$root/materiant"
xd_run_app --scope tft-overlay.dev "$CARGO_TARGET_DIR/debug/tft-overlay" \
  "$repo/crates|$repo/i18n|$repo/Cargo.toml|$m/src|$m/devtool|$m/assets|$m/vendor|$m/Cargo.toml" \
  ${app_args[@]+"${app_args[@]}"} \
  -- --manifest-path "$repo/Cargo.toml" -p tft-overlay
