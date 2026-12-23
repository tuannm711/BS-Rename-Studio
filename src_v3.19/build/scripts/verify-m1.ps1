<# Candidate M1 validation on Windows. DOES NOT automatically accept M0 or M1. #>
[CmdletBinding()]
param()
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
Set-Location $repoRoot
python build/scripts/verify_m1_sql_schema.py
if ($LASTEXITCODE -ne 0) { throw 'SQLite schema gate failed' }
python build/scripts/verify_m1_ui.py
if ($LASTEXITCODE -ne 0) { throw 'M1 UI structural gate failed' }
pwsh -NoProfile -File ./build/scripts/verify-m0.ps1
if ($LASTEXITCODE -ne 0) { throw 'M0 build/test gate not passed' }
Write-Host 'Static SQL and Windows .NET tests passed; M0 manual WPF smoke and M1 acceptance are still separate.'
