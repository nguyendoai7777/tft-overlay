# Build bản Windows của TFT Overlay, ra <gốc>/release/tft-overlay/. Gốc workspace gọi sang đây
# (`pwsh ./build.ps1 -Project tft-overlay`); chạy thẳng cũng được:
#   pwsh tft-overlay/build.ps1 [-f]                         # -Force: biên dịch lại mã của ta, giữ thư viện đã build
#   pwsh tft-overlay/build.ps1 -Package setup,portable      # không hỏi dạng đóng gói
#   pwsh tft-overlay/build.ps1 -Draft                       # thiếu cargo-about vẫn ra bản thử `_draft`
# Hỏi dạng đóng gói (ô tích): bản cài NSIS `tft-overlay_<version>_win_x64_setup.exe` (tích sẵn)
# và / hoặc bản chạy thẳng `tft-overlay_<version>_win_x64_portable.zip`; mỗi tệp kèm `.sha256`
# (packaging/windows/build-installer.ps1). Chỉ x64. macOS / Linux: chuyển sang build.sh.
param(
    [Alias('f')] [switch] $Force,
    [string[]] $Package,
    [switch] $Draft
)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$repo = $PSScriptRoot
$root = $repo
while (-not (Test-Path (Join-Path $root 'tools/script-lib.ps1'))) {
    $root = Split-Path $root
    if (-not $root) { throw "Không thấy gốc workspace xdesktop (tools/script-lib.ps1) phía trên $repo" }
}
. (Join-Path $root 'tools/script-lib.ps1')

if (-not $IsWindows) {
    if ($Package) { throw '-Package chỉ có trên Windows.' }
    bash (Join-Path $repo 'build.sh') @(if ($Force) { '--force' }) @(if ($Draft) { '--draft' })
    exit $LASTEXITCODE
}
if (-not (Test-Path (Join-Path $repo 'Cargo.toml'))) {
    throw "Chưa khởi tạo Cargo.toml trong $repo."
}
$pkgScript = Join-Path $repo 'packaging/windows/build-installer.ps1'
if (-not (Test-Path $pkgScript)) {
    throw "Chưa có script đóng gói Windows: $pkgScript"
}

# `-Package setup,portable` từ dòng lệnh đến dạng một chuỗi.
$Package = @($Package | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() } | Where-Object { $_ })
if (-not $Package) {
    $Package = Select-Many 'Dạng đóng gói:' @(
        (Option 'setup' 'Bản cài (_setup.exe)'), (Option 'portable' 'Bản chạy thẳng (_portable.zip)')) @('setup')
}
foreach ($p in $Package) { if ($p -notin 'setup', 'portable') { throw "-Package: setup, portable (không phải '$p')" } }

# Master build ở tft-overlay/target; worktree <repo>-w<N> ở tft-overlay/target/w<N> (D-18).
if (-not $env:CARGO_TARGET_DIR) {
    $env:CARGO_TARGET_DIR = Join-Path $root 'tft-overlay/target'
    if ((Resolve-Path $repo).Path -ne (Resolve-Path (Join-Path $root 'tft-overlay')).Path) {
        $env:CARGO_TARGET_DIR = Join-Path $env:CARGO_TARGET_DIR ((Split-Path $repo -Leaf) -replace '^tft-overlay-', '')
    }
}
if ($Force) {
    cargo clean --release --target x86_64-pc-windows-msvc --manifest-path (Join-Path $repo 'Cargo.toml') -p tft-overlay -p materiant -p devtool
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
& $pkgScript -OutDir (Join-Path $root 'release/tft-overlay') -Package $Package -Draft:$Draft
exit $LASTEXITCODE
