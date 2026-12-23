# M0–M5 Windows .NET 10 build evidence — v3.0

Status: **NOT EXECUTED on Windows in this session. NO M5 file mutation authorized.**

## Problem corrected

The previous `verify-current-windows.ps1` ran `dotnet test SmartRenameStudio.slnx` and considered process exit status `0` enough. This could mislead the project if test discovery yielded zero tests or if only one test assembly produced results. It also mislabeled a v2.9 source tree as v2.8 in its JSON evidence.

## New fail-closed gate

After static policy checks and .NET restore/build, the PowerShell verifier now:

1. Runs `SmartRename.UnitTests.csproj` and `SmartRename.ContractTests.csproj` **independently**.
2. Removes stale TRX files first, generating `test-results/unit/unit.trx` and `test-results/contract/contract.trx` in separate directories.
3. Parses both TRX files using a stdlib Python verifier; fails on absent/unparseable TRX, zero tests, skipped/unexecuted tests, failing tests, missing results, counter mismatch, or duplicate paths.
4. Writes `trx-evidence-summary.json` and `verification-summary.json` under `build/verification/M0-M5/`.
5. Marks `.NET build/tests PASS` **only after** the strict TRX gate passes. Manual WPF smoke, media fixture testing, File ID API smoke and interruption tests remain **NOT RUN** even on automatic success.

The integration/Windows workflow includes an independent Linux parser self-test job; that job **does not** count as .NET Windows acceptance.

## Execute on Windows 10/11

Prerequisites: PowerShell 7 (`pwsh`), Python 3, .NET 10 SDK, NuGet network access (or a complete offline package cache).

From the extracted project root:

```powershell
pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1
```

Artifacts to retain for review:

- `build/verification/M0-M5/verification-summary.json`
- `build/verification/M0-M5/trx-evidence-summary.json`
- `build/verification/M0-M5/test-results/unit/unit.trx`
- `build/verification/M0-M5/test-results/contract/contract.trx`
- `build/verification/M0-M5/dotnet-build.log` and the other step logs

If a step fails, the command exits nonzero and summary marks `FAILED_OR_INCOMPLETE`; **do not** proceed to batch execution or declare M0–M5 accepted. Windows **manual** WPF and filesystem tests are still mandatory after build/test PASS.

## Independent checks (no SDK needed)

```bash
python -m unittest discover -s build/scripts -p test_verify_trx_results.py -v
python build/scripts/verify_v30_build_evidence.py
```

These only establish the integrity of the test-evidence machinery. They never execute the C# product or prove its rename API safe.
