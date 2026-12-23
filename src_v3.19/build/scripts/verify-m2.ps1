# M2 candidate verification: no acceptance until actual Windows build and manual UI smoke.
[CmdletBinding()]
param()
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
Set-Location $root
python build/scripts/verify_m2_structure.py
if ($LASTEXITCODE -ne 0) { throw 'M2 source structure check failed' }
python build/scripts/verify_m2_advanced_ui.py
if ($LASTEXITCODE -ne 0) { throw 'M2 Advanced UI source gate failed' }
pwsh -NoProfile -File ./build/scripts/verify-m1.ps1
if ($LASTEXITCODE -ne 0) { throw 'M0/M1 .NET test gates failed' }
Write-Host 'M2 source gates and .NET test suite passed. Manual WPF smoke and milestones remain separate.'
