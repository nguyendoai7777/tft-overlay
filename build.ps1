# Build bản Windows của TFT Overlay, ra <gốc>/release/tft-overlay/. Gốc workspace gọi sang đây
# (`pwsh ./build.ps1 -Project tft-overlay`); chạy thẳng cũng được:
#   pwsh tft-overlay/build.ps1 [-f]                         # -Force: biên dịch lại mã của ta, giữ thư viện đã build
#   pwsh tft-overlay/build.ps1 -Package setup,portable      # không hỏi dạng đóng gói
#   pwsh tft-overlay/build.ps1 -Draft                       # thiếu cargo-about vẫn ra bản thử `_draft`
# Hỏi dạng đóng gói (ô tích): bản cài NSIS `tft-overlay_<version>_win_x64_setup.exe` (tích sẵn)
# và / hoặc `_portable.zip` khi có packaging/windows/build-installer.ps1; chưa có thì luôn ra MỘT tệp exe chạy thẳng
# `tft-overlay_<version>_win_x64.exe` (không cần cài gì thêm). Mỗi tệp kèm `.sha256`. Chỉ x64. macOS / Linux: chuyển sang build.sh.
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
$manifest = Join-Path $repo 'Cargo.toml'
if (-not (Test-Path $manifest)) {
    throw "Chưa khởi tạo Cargo.toml trong $repo."
}

# Master build ở tft-overlay/target; worktree <repo>-w<N> ở tft-overlay/target/w<N> (D-18).
if (-not $env:CARGO_TARGET_DIR) {
    $env:CARGO_TARGET_DIR = Join-Path $root 'tft-overlay/target'
    if ((Resolve-Path $repo).Path -ne (Resolve-Path (Join-Path $root 'tft-overlay')).Path) {
        $env:CARGO_TARGET_DIR = Join-Path $env:CARGO_TARGET_DIR ((Split-Path $repo -Leaf) -replace '^tft-overlay-', '')
    }
}

# `-Package setup,portable` từ dòng lệnh đến dạng một chuỗi.
$Package = @($Package | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() } | Where-Object { $_ })
foreach ($p in $Package) { if ($p -notin 'setup', 'portable') { throw "-Package: setup, portable (không phải '$p')" } }

$pkgScript = Join-Path $repo 'packaging/windows/build-installer.ps1'
if (Test-Path $pkgScript) {
    if (-not $Package) {
        $Package = Select-Many 'Dạng đóng gói:' @(
            (Option 'setup' 'Bản cài (_setup.exe)'), (Option 'portable' 'Bản chạy thẳng (_portable.zip)')) @('setup')
    }
    if ($Force) {
        cargo clean --release --target x86_64-pc-windows-msvc --manifest-path $manifest -p tft-overlay -p tft-overlay-core -p tft-overlay-vision -p materiant -p devtool
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
    & $pkgScript -OutDir (Join-Path $root 'release/tft-overlay') -Package $Package -Draft:$Draft
    exit $LASTEXITCODE
}

# Chưa có bộ cài NSIS (packaging/windows/build-installer.ps1) ⇒ ra một tệp exe chạy thẳng + `.sha256`.
if ($Package -contains 'setup') {
    throw "Chưa có script đóng gói bản cài NSIS ($pkgScript); hãy dùng -Package portable hoặc bỏ -Package."
}
if ($env:PROCESSOR_ARCHITECTURE -ne 'AMD64') {
    throw "tft-overlay chỉ build win x64 trên Windows (máy này: $env:PROCESSOR_ARCHITECTURE)."
}
if ($Force) {
    cargo clean --release --manifest-path $manifest -p tft-overlay -p tft-overlay-core -p tft-overlay-vision -p materiant -p devtool
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
node (Join-Path $root 'tools/cargo-prune.mjs') build --release --locked --manifest-path $manifest -p tft-overlay
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$meta = cargo metadata --format-version 1 --no-deps --manifest-path $manifest | ConvertFrom-Json
$pkg = $meta.packages | Where-Object { $_.name -eq 'tft-overlay' } | Select-Object -First 1
if (-not $pkg) { throw "Không đọc được version của tft-overlay từ $manifest." }
$bin = Join-Path $meta.target_directory 'release/tft-overlay.exe'
if (-not (Test-Path -LiteralPath $bin)) { throw "Thiếu $bin sau khi build." }

$suffix = if ($Draft) { '_draft' } else { '' }
$out = Join-Path $root 'release/tft-overlay'
$exeFile = Join-Path $out "tft-overlay_$($pkg.version)_win_x64${suffix}.exe"
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item -Force -LiteralPath $bin -Destination $exeFile

$sha = (Get-FileHash -Algorithm SHA256 -LiteralPath $exeFile).Hash.ToLowerInvariant()
Set-Content -Encoding ascii -LiteralPath "$exeFile.sha256" -Value "$sha  $(Split-Path -Leaf $exeFile)"
Write-Host (Get-Content -LiteralPath "$exeFile.sha256")
Write-Host ("`nXong: {0} ({1:N0} KB)" -f $exeFile, ((Get-Item -LiteralPath $exeFile).Length / 1KB))
exit 0
