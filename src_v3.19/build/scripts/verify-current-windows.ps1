<#
.SYNOPSIS
  Full Windows build gate for the CURRENT M0-M5 source candidate.
.DESCRIPTION
  Executes static checks, .NET restore/build/xUnit, and writes an evidence report.
  A PASS is not WPF/manual acceptance, ExifTool runtime validation, or M5 write authorization readiness.
.EXAMPLE
  pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1
#>
[CmdletBinding()]
param([string]$LogDirectory = 'build/verification/M0-M5')
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
Set-Location $root
$logs = if ([IO.Path]::IsPathRooted($LogDirectory)) { $LogDirectory } else { Join-Path $root $LogDirectory }
New-Item -ItemType Directory -Path $logs -Force | Out-Null

$report = [ordered]@{
    sourceCandidate = 'v3.19-readonly-staging-candidate-disk-reconciliation'
    startedUtc = [DateTimeOffset]::UtcNow.ToString('o')
    finishedUtc = $null
    os = [Environment]::OSVersion.VersionString
    dotnetBuildAndTests = 'NOT_RUN'
    trxEvidence = 'NOT_RUN'
    sourceFingerprintSha256 = $null
    interactiveWpf = 'NOT_RUN_MANUAL_REQUIRED'
    metadataToolIntegration = 'NOT_RUN_MANUAL_REQUIRED'
    sourceFileMutationEnabled = $false
    steps = @()
    failure = $null
}

function Run-Step {
    param([string]$Name, [string]$Program, [string[]]$Argv)
    $safeName = $Name.ToLowerInvariant() -replace '[^a-z0-9]+','-'
    $logFile = "$safeName.log"
    $log = Join-Path $logs $logFile
    Write-Host "[RUN] $Name" -ForegroundColor Cyan
    $code = -1
    try {
        $oldPreference = $ErrorActionPreference
        try {
            $ErrorActionPreference = 'Continue'
            & $Program @Argv 2>&1 | Tee-Object -FilePath $log
            $code = $LASTEXITCODE
        } finally { $ErrorActionPreference = $oldPreference }
    } catch {
        $report.steps += @{ name=$Name; status='FAILED'; exitCode=$code; logfile=$logFile }
        throw
    }
    $outcome = if ($code -eq 0) { 'PASS' } else { 'FAILED' }
    $report.steps += @{ name=$Name; status=$outcome; exitCode=$code; logfile=$logFile }
    if ($code -ne 0) { throw "$Name failed (exit code $code); see $log" }
}

try {
    if (-not $IsWindows) { throw 'This build/interactive-WPF gate must run on Windows.' }
    foreach ($command in @('python','dotnet')) {
        if (-not (Get-Command $command -ErrorAction SilentlyContinue)) {
            throw "Missing prerequisite: $command (Python 3 and .NET 10 SDK required)."
        }
    }
    # Require the SDK, not merely an older .NET runtime present on PATH.
    $installedSdks = @(& dotnet --list-sdks)
    if ($LASTEXITCODE -ne 0 -or -not ($installedSdks | Where-Object { $_ -match '^10\.\d+\.\d+\s' })) {
        throw 'A .NET 10 SDK is required. `dotnet --list-sdks` does not report one.'
    }
    # Bind the eventual test result to the source actually submitted to restore/build.
    $fingerprintPath = Join-Path $logs 'source-fingerprint.json'
    Remove-Item $fingerprintPath -Force -ErrorAction SilentlyContinue
    Run-Step 'Source fingerprint before build' 'python' @('build/scripts/source_fingerprint.py',
        '--root', $root, '--write', $fingerprintPath)
    $captured = Get-Content $fingerprintPath -Raw | ConvertFrom-Json
    $report.sourceFingerprintSha256 = $captured.sourceFingerprintSha256
    $checks = @(
        'verify_dependencies.py', 'test_verify_dependencies.py',
        'verify_m1_sql_schema.py', 'verify_m1_ui.py',
        'verify_m2_structure.py', 'verify_m2_advanced_ui.py',
        'verify_m3_structure.py', 'verify_m3_builder.py', 'verify_m3_raw_resolver.py',
        'verify_m4_structure.py', 'verify_m4_extended.py', 'verify_m4_v14_safety.py', 'verify_m4_formula_safety.py',
        'verify_m5_preflight.py', 'verify_m5_journal.py', 'verify_m5_review.py',
        'verify_m5_review_ui.py', 'verify_m5_readonly_schedule.py',
        'verify_m5_file_identity.py', 'verify_m5_scan_identity.py',
        'verify_m5_handle_primitive.py', 'verify_m5_durable_replay.py',
        'verify_m5_disk_reconciliation.py', 'verify_m5_physical_staging_candidates.py',
        'verify_m5_durable_staging_intent.py', 'verify_m5_execution_readiness.py',
        'verify_v30_build_evidence.py', 'verify_v31_native_boundary.py',
        'verify_v32_filename_parity.py', 'verify_v33_identity_path_boundary.py',
        'verify_v37_snapshot_binding.py', 'verify_v38_deterministic_index.py',
        'verify_v39_atomic_snapshot.py', 'verify_v310_workspace_root_guard.py',
        'verify_v311_index_cas.py', 'verify_v312_mapping_target_collision.py',
        'verify_v313_preview_unicode_collision.py', 'verify_v314_unicode_source_alias.py',
        'verify_v315_rehearsal.py', 'verify_v316_undo_rehearsal.py',
        'verify_v317_interrupted_undo.py', 'verify_v318_prefix_disk_checkpoint.py',
        'verify_v319_staging_disk_reconciliation.py'
    )
    foreach ($check in $checks) { Run-Step "Static $check" 'python' @("build/scripts/$check") }
    Run-Step 'TRX parser self-tests' 'python' @('-m', 'unittest', 'discover', '-s', 'build/scripts',
        '-p', 'test_verify_trx_results.py', '-v')
    Run-Step 'Native rename boundary self-tests' 'python' @('-m', 'unittest', 'discover', '-s', 'build/scripts', '-p', 'test_verify_v31_native_boundary.py', '-v')
    Run-Step 'Filename policy parity self-tests' 'python' @('-m', 'unittest', 'discover', '-s', 'build/scripts', '-p', 'test_verify_v32_filename_parity.py', '-v')
    Run-Step 'Identity path boundary mutation self-tests' 'python' @('-m', 'unittest', 'discover', '-s', 'build/scripts', '-p', 'test_verify_v33_identity_path_boundary.py', '-v')
    Run-Step 'Source fingerprint self-tests' 'python' @('-m', 'unittest', 'discover', '-s', 'build/scripts', '-p', 'test_source_fingerprint.py', '-v')
    Run-Step 'Snapshot binding guard self-tests' 'python' @('-m', 'unittest', 'discover', '-s', 'build/scripts', '-p', 'test_verify_v37_snapshot_binding.py', '-v')
    Run-Step 'Deterministic index guard self-tests' 'python' @('-m', 'unittest', 'discover', '-s', 'build/scripts', '-p', 'test_verify_v38_deterministic_index.py', '-v')
    Run-Step 'Atomic snapshot guard self-tests' 'python' @('-m', 'unittest', 'discover', '-s', 'build/scripts', '-p', 'test_verify_v39_atomic_snapshot.py', '-v')
    Run-Step 'Dotnet SDK version' 'dotnet' @('--info')
    Run-Step 'Dotnet restore' 'dotnet' @('restore', 'SmartRenameStudio.slnx')
    Run-Step 'Dotnet build' 'dotnet' @('build', 'SmartRenameStudio.slnx', '-c', 'Release', '--no-restore')
    Run-Step 'M5 reference schedule permutations' 'python' @('build/scripts/check_schedule_model.py')
    Run-Step 'M5 rehearsal reference tests' 'python' @('-m', 'unittest', 'discover', '-s', 'build/scripts',
        '-p', 'test_m5_readonly_rehearsal_model.py', '-v')
    Run-Step 'M5 undo inverse reference tests' 'python' @('-m', 'unittest', 'discover', '-s', 'build/scripts',
        '-p', 'test_m5_readonly_undo_model.py', '-v')
    Run-Step 'M5 interrupted inverse prefix reference tests' 'python' @('-m', 'unittest', 'discover', '-s', 'build/scripts',
        '-p', 'test_m5_interrupted_undo_model.py', '-v')
    Run-Step 'M5 interrupted inverse source guard mutation tests' 'python' @('-m', 'unittest', 'discover', '-s', 'build/scripts',
        '-p', 'test_verify_v317_interrupted_undo.py', '-v')
    Run-Step 'M5 disk checkpoint reference tests' 'python' @('-m', 'unittest', 'discover', '-s', 'build/scripts',
        '-p', 'test_m5_prefix_disk_checkpoint_model.py', '-v')
    Run-Step 'M5 disk checkpoint source guard mutation tests' 'python' @('-m', 'unittest', 'discover', '-s', 'build/scripts',
        '-p', 'test_verify_v318_prefix_disk_checkpoint.py', '-v')
    Run-Step 'M5 candidate staging source guard self-tests' 'python' @('-m', 'unittest', 'discover', '-s', 'build/scripts',
        '-p', 'test_verify_v319_staging_disk_reconciliation.py', '-v')
    Run-Step 'M5 sandbox staging filesystem reference' 'python' @('-m', 'unittest', 'discover', '-s', 'build/scripts',
        '-p', 'test_m5_staging_disk_sandbox.py', '-v')
    $testResults = Join-Path $logs 'test-results'
    New-Item -ItemType Directory -Path $testResults -Force | Out-Null
    # Run each test assembly explicitly: a green `dotnet test` process without
    # discovered tests MUST NOT pass this build gate.
    $unitResults = Join-Path $testResults 'unit'
    $contractResults = Join-Path $testResults 'contract'
    New-Item -ItemType Directory -Path $unitResults, $contractResults -Force | Out-Null
    $unitTrx = Join-Path $unitResults 'unit.trx'
    $contractTrx = Join-Path $contractResults 'contract.trx'
    Remove-Item $unitTrx, $contractTrx -Force -ErrorAction SilentlyContinue
    Run-Step 'Dotnet UnitTests' 'dotnet' @('test', 'tests/SmartRename.UnitTests/SmartRename.UnitTests.csproj',
        '-c', 'Release', '--no-build', '--no-restore',
        '--logger', 'trx;LogFileName=unit.trx', '--results-directory', $unitResults)
    Run-Step 'Dotnet ContractTests' 'dotnet' @('test', 'tests/SmartRename.ContractTests/SmartRename.ContractTests.csproj',
        '-c', 'Release', '--no-build', '--no-restore',
        '--logger', 'trx;LogFileName=contract.trx', '--results-directory', $contractResults)
    Run-Step 'TRX evidence gate' 'python' @('build/scripts/verify_trx_results.py',
        '--unit', $unitTrx, '--contract', $contractTrx,
        '--summary', (Join-Path $logs 'trx-evidence-summary.json'))
    Run-Step 'Source fingerprint after tests' 'python' @('build/scripts/source_fingerprint.py',
        '--root', $root, '--verify', $fingerprintPath)
    $report.trxEvidence = 'PASS'
    $report.dotnetBuildAndTests = 'PASS'
    Write-Host 'Build and TWO automated test suites passed with verified TRX evidence. Manual Windows gates remain OPEN.' -ForegroundColor Green
} catch {
    $report.dotnetBuildAndTests = 'FAILED_OR_INCOMPLETE'
    $report.failure = $_.Exception.Message
    Write-Host "Verification incomplete: $($report.failure)" -ForegroundColor Red
} finally {
    $report.finishedUtc = [DateTimeOffset]::UtcNow.ToString('o')
    $report | ConvertTo-Json -Depth 8 | Set-Content (Join-Path $logs 'verification-summary.json') -Encoding utf8
    Write-Host "Summary: $(Join-Path $logs 'verification-summary.json')"
}
if ($report.dotnetBuildAndTests -ne 'PASS') { exit 1 }
exit 0
