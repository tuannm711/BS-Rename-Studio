# Build evidence v3.0 progress — 2026-11-01

**Candidate only, NOT Windows-built and NOT formally accepted.**

## Changed

- Added `build/scripts/verify_trx_results.py` (two explicit test-project evidence gate).
- Added `build/scripts/test_verify_trx_results.py` (12 negative/positive tests runnable without .NET).
- Added `build/scripts/verify_v30_build_evidence.py` to validate CI integration and no write path into UI.
- Updated `build/scripts/verify-current-windows.ps1`: sourceCandidate now v3.0, explicit unit/contract test projects, separate clean results, fail-closed TRX evidence check, summary emitted.
- Updated `.github/workflows/ci-windows.yml` to run evidence-parser selftests separately on Linux.
- Recorded commands and handoff in `docs/testing/m0-m5-windows-build-evidence-v3.0.md`.

## Not completed

- No .NET SDK / PowerShell / Windows available for compilation or C# unit-test execution in the authoring environment.
- No real M5 batch executor or Undo/Recovery implemented or wired to the UI.
- Metadata real fixture validation, Excel complex files, manual WPF smoke, Windows File ID / handle-rename smoke, Windows crash injection, packaging remain blocked.

## Acceptance decision

**No milestone accepted.** v3.0 is a build-evidence infrastructure candidate, not a functional v3.0 product release. Do not count Python static tests as C# tests.
