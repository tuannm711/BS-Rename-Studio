# M5 v3.5 — Windows build-evidence integrity

**Status:** source-only candidate, not compiled with .NET and not accepted on Windows.

## Problem corrected

Earlier `package_windows_evidence.py` copied `dotnetBuildAndTests=PASS` from `verification-summary.json` into the evidence archive even when the individual `UnitTests`/`ContractTests` TRX files were missing or invalid. This could create misleading offline build evidence. The previous source fingerprint also omitted the `global.json` SDK pin and traversed generated directories unnecessarily.

## New behavior

- A ZIP can report `dotnetBuildAndTests=PASS` **only** if the verifier summary reports `PASS`, `trxEvidence=PASS`, a completed run, and successful unique `Dotnet restore`, `Dotnet build`, `Dotnet UnitTests`, `Dotnet ContractTests` and `TRX evidence gate` steps.
- The archive packager independently parses **both** `test-results/unit/unit.trx` and `test-results/contract/contract.trx` using the existing strict TRX validator. Zero tests, failed tests, missing result files and inconsistent counters fail closed.
- If the summary claims PASS but any evidence is absent or contradictory, packaging still preserves diagnostics but the manifest says `FAILED_OR_INCOMPLETE`, with a reason, original reported status and zero independently validated test passes.
- Source fingerprint now includes `global.json`, the solution, central props and configuration inputs. Generated `bin`, `obj`, `build/verification` and Python caches do not influence it.
- Schema of `evidence-manifest.json` is 2 with `reportedGateStatus`, `evidenceConsistency` and `independentlyValidatedTestsPassed` fields.

## What this does *not* prove

This mechanism catches accidental false-positive test reports but is not tamper-resistant or signed evidence: a malicious actor with write access could forge every input. The Windows verifier removes old TRX files before testing; the offline packager alone cannot prove freshness of externally supplied evidence. The original Windows xUnit run, WPF smoke, native API fixtures, metadata fixtures, and fault-injection of the actual C# executor are still mandatory. The executor remains **unwired**; no user file writes are enabled.

## Test commands

```bash
python -m unittest discover -s build/scripts -p test_package_windows_evidence.py -v
python -m unittest discover -s build/scripts -p test_verify_trx_results.py -v
```

On Windows with .NET 10 SDK, Python 3 and PowerShell 7, use `Verify-on-Windows.cmd` to generate real build evidence. Do not interpret Python self-tests as a successful .NET build.
