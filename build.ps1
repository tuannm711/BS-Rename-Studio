# Build Smart Rename Studio (release) and run all checks.
#   .\build.ps1            test + clippy + release build
#   .\build.ps1 -Fast      release build only
param([switch]$Fast)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

# Rust (rustup, toolchain stable-x86_64-pc-windows-gnu) and the GNU dlltool/as
# that the windows-gnu target needs.
$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
$binutils = if ($env:SRS_BINUTILS) { $env:SRS_BINUTILS } else { 'D:\DevTools\binutils' }
# rustc would pick a MinGW gcc found on PATH as its linker, and that one breaks on
# user names with a space (L-02). Hide such folders from this process only.
$others = ($env:PATH -split ';') | Where-Object { $_ -and -not (Test-Path (Join-Path $_ 'x86_64-w64-mingw32-gcc.exe')) }
$env:PATH = (@($cargoBin, $binutils) + $others) -join ';'

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw 'cargo not found. Install Rust from https://rustup.rs (see docs/05-xay-dung-va-kiem-thu.md).'
}

if (-not $Fast) {
    cargo test --workspace --locked
    if ($LASTEXITCODE -ne 0) { throw 'Tests failed' }
    cargo clippy --workspace --all-targets --locked -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw 'Clippy found problems' }
}
cargo build --release -p srs-app -p srs-cli --locked
if ($LASTEXITCODE -ne 0) { throw 'Build failed' }

foreach ($name in 'SmartRenameStudio.exe', 'srs.exe') {
    $exe = Join-Path $PSScriptRoot "target\release\$name"
    Write-Host "OK: $exe ($([math]::Round((Get-Item $exe).Length / 1MB, 1)) MB)"
}
