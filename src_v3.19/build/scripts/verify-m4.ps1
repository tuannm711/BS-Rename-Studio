# Requires Windows, .NET 10 SDK, PowerShell 7 and Python 3.
[CmdletBinding()]
param()
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
Set-Location $root
python build/scripts/verify_m4_structure.py
if ($LASTEXITCODE -ne 0) { throw 'M4 static check failed' }
python build/scripts/verify_m4_extended.py
if ($LASTEXITCODE -ne 0) { throw 'M4 v1.3 extended static check failed' }
pwsh -NoProfile -File ./build/scripts/verify-m3.ps1
if ($LASTEXITCODE -ne 0) { throw 'M0-M3 validation failed' }
# verify-m3 already runs complete restore/build/test; run explicit M4-filtered tests once more.
dotnet test SmartRenameStudio.slnx -c Release --no-restore --filter 'FullyQualifiedName~M4TableMappingTests|FullyQualifiedName~M4ExtendedMappingTests' 
if ($LASTEXITCODE -ne 0) { throw 'M4 xUnit test failed' }
Write-Host 'M4 candidate automated checks passed. Manual Windows UI, real XLSX corpus, .xls and full integration gates remain open.'
