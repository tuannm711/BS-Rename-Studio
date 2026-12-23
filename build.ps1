# Build Smart Rename Studio (release) and run all checks.
#   .\build.ps1            test + clippy + release build
#   .\build.ps1 -Fast      release build only
param([switch]$Fast)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

# Rust (rustup, toolchain stable-x86_64-pc-windows-gnu) and the GNU dlltool/as
# that the windows-gnu target needs. Do NOT put a full MinGW gcc on PATH.
$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
$binutils = if ($env:SRS_BINUTILS) { $env:SRS_BINUTILS } else { 'D:\DevTools\binutils' }
$env:PATH = "$cargoBin;$binutils;$env:PATH"

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw 'cargo not found. Install Rust from https://rustup.rs (see docs/05-xay-dung-va-kiem-thu.md).'
}

if (-not $Fast) {
    cargo test --workspace
    if ($LASTEXITCODE -ne 0) { throw 'Tests failed' }
    cargo clippy --workspace --all-targets -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw 'Clippy found problems' }
}
cargo build --release -p srs-app
if ($LASTEXITCODE -ne 0) { throw 'Build failed' }

$exe = Join-Path $PSScriptRoot 'target\release\SmartRenameStudio.exe'
Write-Host "OK: $exe ($([math]::Round((Get-Item $exe).Length / 1MB, 1)) MB)"
