# M5 v2.5 — Read-only disk reconciliation SOURCE CANDIDATE

Date: 2026-10-31. **No milestone accepted; no Windows/.NET build or xUnit results.**

## Code written

- `Domain/DiskReconciliationModels.cs`: advisory step statuses, current source/target evidence and explicit non-authorization flags.
- `Application/Contracts.cs`: `IReadOnlyDiskReconciliationService`.
- `Filesystem/ReadOnlyDiskReconciliationService.cs`: verifies journal and schedule bindings, compares scanned File IDs to current disk observations, detects reparse/changed targets, and reports indeterminate stage/case-alias situations. **No writes**.
- `UnitTests/M5DiskReconciliationTests.cs`: 13 xUnit tests for source/target identity, blocked/occupied paths, race and junction, swapped filenames, stale schedule and invalid journal, cancellation, and missing scan ID. Written only, not run.
- `build/scripts/verify_m5_disk_reconciliation.py`: static guard included in the Windows verification pipeline.
- ADR-031 / smoke testing notes.

## Outstanding

- Windows .NET 10 restore/build/test and manual WPF testing are still pending for all M0-M5 source.
- No physical staging identity/path protocol, no safe batch execution, no Undo/Recovery; nothing is authorized to write user files.
- Reconciliation results can be stale immediately; their findings are **diagnostics** and always require manual review.

Next: verify all compiled code and tests on Windows, run fixture-based crash-window integration tests, then define journal-bound staging and controlled batch execution before enabling any file mutations.
