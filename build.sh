#!/usr/bin/env bash
# Build bản cài TFT Overlay cho máy đang chạy, ra <gốc>/release/tft-overlay/. Gốc workspace gọi sang đây
# (`bash build.sh --project tft-overlay`); chạy thẳng cũng được, kể cả từ worktree (build ở tft-overlay/target/w<N>):
#   bash tft-overlay/build.sh [-f | --force]    # --force: biên dịch lại mã của ta, giữ thư viện đã build
#   bash tft-overlay/build.sh --draft           # thiếu trang giấy phép (cargo-about) thì vẫn ra bản thử, tên có `_draft`
#   bash tft-overlay/build.sh --package setup,portable   # chỉ Windows
#   bash tft-overlay/build.sh --arch arm64|x64  # chỉ macOS (= --chip apple|intel); không cờ ⇒ hỏi, Enter = máy đang chạy
#   bash tft-overlay/build.sh --plans           # chưa có plan ⇒ in rỗng
# Windows (Git Bash) ⇒ build.ps1. macOS ⇒ packaging/macos/build-macos.sh. Linux ⇒ packaging/linux/build-deb.sh.
# Mỗi tệp kèm `.sha256`.
set -euo pipefail
repo="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$repo"
until [ -f "$root/tools/script-lib.sh" ]; do
  [ "$root" != / ] || { echo "Không thấy gốc workspace xdesktop (tools/script-lib.sh) phía trên $repo" >&2; exit 1; }
  root="$(dirname "$root")"
done
. "$root/tools/script-lib.sh"
repo="$(xd_path "$repo")"

force="" draft="" package="" arch=""
while [ $# -gt 0 ]; do
  case "$1" in
    --plans) exit 0 ;;
    -f|--force) force=1; shift ;;
    --draft) draft=1; shift ;;
    --package) package="${2:-}"; shift 2 || { echo "--package cần giá trị: setup,portable" >&2; exit 1; } ;;
    --package=*) package="${1#--package=}"; shift ;;
    --arch) arch="${2:-}"; shift 2 || { echo "--arch cần giá trị: arm64, x64" >&2; exit 1; } ;;
    --arch=*) arch="${1#--arch=}"; shift ;;
    --chip) case "${2:-}" in apple) arch=arm64 ;; intel) arch=x64 ;; *) echo "--chip: apple hoặc intel (chỉ macOS)" >&2; exit 1 ;; esac; shift 2 ;;
    --chip=*) case "${1#--chip=}" in apple) arch=arm64 ;; intel) arch=x64 ;; *) echo "--chip: apple hoặc intel (chỉ macOS)" >&2; exit 1 ;; esac; shift ;;
    --os) echo "tft-overlay chỉ build cho OS đang chạy, không nhận --os." >&2; exit 1 ;;
    *) echo "Không hiểu tham số: $1" >&2; exit 1 ;;
  esac
done

case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*)
    exec pwsh -NoProfile -File "$(cygpath -w "$repo/build.ps1")" ${force:+-Force} ${draft:+-Draft} ${package:+-Package "$package"} ;;
  Darwin) ;;
  Linux) ;;
  *) echo "tft-overlay chưa có bản cài cho $(uname -s)." >&2; exit 1 ;;
esac
[ -z "$package" ] || { echo "--package chỉ có trên Windows." >&2; exit 1; }
[ -f "$repo/Cargo.toml" ] || { echo "Chưa khởi tạo Cargo.toml trong $repo." >&2; exit 1; }

# Master build ở tft-overlay/target; worktree tft-overlay-w<N> ở tft-overlay/target/w<N> (D-18), như build.ps1.
if [ -z "${CARGO_TARGET_DIR:-}" ]; then
  name="$(xd_target_name "$repo" tft-overlay)"
  if [ "$name" = start ]; then export CARGO_TARGET_DIR="$root/tft-overlay/target"; else export CARGO_TARGET_DIR="$root/tft-overlay/target/$name"; fi
fi
out="$root/release/tft-overlay"

pack_portable() {
  local host_os="$1" host_arch="$2"
  local manifest="$repo/Cargo.toml"
  local version suffix file stage
  version="$(tr -d '\r' < "$manifest" | sed -n 's/^version = "\(.*\)"$/\1/p' | head -1)"
  [ -n "$version" ] || { echo "Không đọc được version trong $manifest" >&2; exit 1; }
  [ -z "$force" ] || cargo clean --release --manifest-path "$manifest" -p tft-overlay -p tft-overlay-core -p tft-overlay-vision -p materiant -p devtool
  node "$prune" build --release --locked --manifest-path "$manifest" -p tft-overlay
  local bin="$CARGO_TARGET_DIR/release/tft-overlay"
  [ -f "$bin" ] || { echo "Thiếu $bin sau khi build." >&2; exit 1; }
  suffix=""
  [ -z "$draft" ] || suffix="_draft"
  file="tft-overlay_${version}_${host_os}_${host_arch}${suffix}.tar.gz"
  stage="$CARGO_TARGET_DIR/portable-stage"
  rm -rf "$stage"
  mkdir -p "$stage/tft-overlay" "$out"
  cp "$bin" "$stage/tft-overlay/tft-overlay"
  tar -czf "$out/$file" -C "$stage" tft-overlay
  rm -rf "$stage"
  if command -v sha256sum >/dev/null 2>&1; then
    (cd "$out" && sha256sum "$file" > "$file.sha256")
  else
    (cd "$out" && shasum -a 256 "$file" > "$file.sha256")
  fi
  cat "$out/$file.sha256"
  printf '\nXong: %s\n' "$out/$file"
}

if [ "$(uname -s)" = Linux ]; then
  case "${arch:-x64}" in x64|x86_64|amd64) ;; *) echo "Linux chỉ build x64; --arch / --chip chỉ dùng trên macOS." >&2; exit 1 ;; esac
  pkg_script="$repo/packaging/linux/build-deb.sh"
  if [ -f "$pkg_script" ]; then
    mkdir -p "$out"
    [ -z "$force" ] || cargo clean --release --manifest-path "$repo/Cargo.toml" -p tft-overlay -p tft-overlay-core -p tft-overlay-vision -p materiant -p devtool
    exec bash "$pkg_script" --out "$out" ${draft:+--draft}
  fi
  pack_portable linux amd64
  exit 0
fi

# macOS: không cờ mà có tty ⇒ hỏi kiến trúc (Enter = máy đang chạy).
host_arch="$(uname -m)"
[ "$host_arch" != x86_64 ] || host_arch=x64
if [ -z "$arch" ] && [ -t 0 ] && [ -t 1 ]; then
  printf 'Kiến trúc [arm64 = Apple silicon, x64 = Intel] (Enter = %s): ' "$host_arch"
  read -r arch
fi
case "${arch:-$host_arch}" in
  arm64|aarch64|apple) mac_arch=arm64; triple=aarch64-apple-darwin ;;
  x64|x86_64|intel) mac_arch=x86_64; triple=x86_64-apple-darwin ;;
  *) echo "--arch: arm64 hoặc x64" >&2; exit 1 ;;
esac

pkg_script="$repo/packaging/macos/build-macos.sh"
if [ -f "$pkg_script" ]; then
  mkdir -p "$out"
  if [ -n "$force" ]; then
    cargo clean --release --manifest-path "$repo/Cargo.toml" --target "$triple" -p tft-overlay -p tft-overlay-core -p tft-overlay-vision -p materiant -p devtool
  fi
  exec bash "$pkg_script" --arch "$mac_arch" --out "$out" ${draft:+--draft}
fi
pack_portable macos "$mac_arch"
