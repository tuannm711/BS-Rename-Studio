<#
.SYNOPSIS
    Windows M0 exit-gate verifier. Does not mark milestones complete.
.DESCRIPTION
    Run from any folder on Windows with Python 3 and .NET 10 SDK installed.
    Executes static self-tests, architecture policy, dotnet info/restore/build/test.
    Produces individual logs and verification-summary.json. Fails on first error.
    This script does not verify interactive WPF launch; the manual smoke checklist
    remains mandatory before marking M0 complete.
#>
[CmdletBinding()]
param(
    [string] $LogDirectory = "build/verification/M0"
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
$PSNativeCommandUseErrorActionPreference = $false
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "../..")).Path
Set-Location $repoRoot
if ([System.IO.Path]::IsPathRooted($LogDirectory)) {
    $logs = $LogDirectory
} else {
    $logs = Join-Path $repoRoot $LogDirectory
}
New-Item -ItemType Directory -Path $logs -Force | Out-Null

$summary = [ordered]@{
    milestone = "M0"
    windowsBuildGate = "NOT_RUN"
    interactiveWpfLaunch = "MANUAL_CHECK_REQUIRED"
    startedAtUtc = [DateTimeOffset]::UtcNow.ToString('o')
    completedAtUtc = $null
    machineOs = [System.Environment]::OSVersion.VersionString
    dotnet = "NOT_VERIFIED"
    steps = @()
    failure = $null
}

function Invoke-LoggedCommand {
    param([string] $Label, [string] $Executable, [string[]] $CommandArgs)
    $filename = ($Label.ToLowerInvariant() -replace '[^a-z0-9-]', '-') + '.log'
    $logPath = Join-Path $logs $filename
    Write-Host "== $Label ==" -ForegroundColor Cyan
    Write-Host "$Executable $($CommandArgs -join ' ')"
    $exitCode = -1
    $previousErrorActionPreference = $ErrorActionPreference
    try {
        # Native tools may write normal diagnostics to stderr. Capture them as logs
        # and judge success by process exit code, not by stream classification.
        $ErrorActionPreference = 'Continue'
        & $Executable @CommandArgs 2>&1 | Tee-Object -FilePath $logPath
        $exitCode = $LASTEXITCODE
    } catch {
        $summary.steps += @{ name = $Label; status = 'FAIL'; exitCode = $exitCode; log = $filename }
        throw
    } finally {
        $ErrorActionPreference = $previousErrorActionPreference
    }
    $status = if ($exitCode -eq 0) { 'PASS' } else { 'FAIL' }
    $summary.steps += @{ name = $Label; status = $status; exitCode = $exitCode; log = $filename }
    if ($exitCode -ne 0) {
        throw "$Label failed with exit code $exitCode (log: $logPath)"
    }
}

try {
    if (-not [System.Environment]::OSVersion.Platform.ToString().StartsWith('Win')) {
        throw 'Windows is required for the M0 Windows exit gate.'
    }
    Invoke-LoggedCommand 'Static architecture' 'python' @('build/scripts/verify_dependencies.py')
    Invoke-LoggedCommand 'Static verifier self-tests' 'python' @('build/scripts/test_verify_dependencies.py')
    Invoke-LoggedCommand 'SDK info' 'dotnet' @('--info')
    $summary.dotnet = 'SDK_INFO_CAPTURED'
    Invoke-LoggedCommand 'Restore' 'dotnet' @('restore', 'SmartRenameStudio.slnx')
    Invoke-LoggedCommand 'Build' 'dotnet' @('build', 'SmartRenameStudio.slnx', '-c', 'Release', '--no-restore')
    Invoke-LoggedCommand 'Tests' 'dotnet' @('test', 'SmartRenameStudio.slnx', '-c', 'Release', '--no-build', '--no-restore', '--logger', 'trx;LogFilePrefix=M0')
    $summary.windowsBuildGate = 'PASS'
    Write-Host 'Windows build/test gate PASS. Manual WPF smoke test still required.' -ForegroundColor Green
} catch {
    $summary.windowsBuildGate = 'FAIL_OR_INCOMPLETE'
    $summary.failure = $_.Exception.Message
    Write-Host "M0 Windows build gate NOT PASSED: $($summary.failure)" -ForegroundColor Red
    $global:LASTEXITCODE = 1
} finally {
    $summary.completedAtUtc = [DateTimeOffset]::UtcNow.ToString('o')
    $summaryPath = Join-Path $logs 'verification-summary.json'
    $summary | ConvertTo-Json -Depth 8 | Set-Content -Path $summaryPath -Encoding utf8
    Write-Host "Evidence: $summaryPath"
}
if ($summary.windowsBuildGate -ne 'PASS') { exit 1 }
exit 0
