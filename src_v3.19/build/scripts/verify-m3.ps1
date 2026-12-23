# Candidate M3: static + .NET Windows tests; manual WPF smoke required for acceptance.
[CmdletBinding()]
param()
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
Set-Location $root
python build/scripts/verify_m3_structure.py
if ($LASTEXITCODE -ne 0) { throw 'M3 static check failed' }
python build/scripts/verify_m3_builder.py
if ($LASTEXITCODE -ne 0) { throw 'M3 builder source/XAML check failed' }
python build/scripts/verify_m3_raw_resolver.py
if ($LASTEXITCODE -ne 0) { throw 'M3 raw metadata source/privacy check failed' }
pwsh -NoProfile -File ./build/scripts/verify-m2.ps1
if ($LASTEXITCODE -ne 0) { throw 'M0-M2 build/test checks failed' }
Write-Host 'M3 v1.1 candidate build/tests passed; external readers and interactive WPF smoke remain separate acceptance gates.'
