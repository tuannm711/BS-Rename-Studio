# M5 v2.0 — Read-only logical rename schedule

**Status: Source candidate. No .NET/Windows compilation, xUnit execution or WPF testing in this environment. No milestone accepted.**

## Added

- `ReadOnlyRenameScheduleModels.cs`: abstract plan step types and symbolic slots, with versioned SHA-256 consistency hash.
- `IReadOnlyRenameScheduleService` in existing Application contracts.
- `ReadOnlyRenameScheduleService.cs` in Filesystem: deterministic sorting of same-directory file rename dependencies, cycle pivot staging and validation of stale/ambiguous inputs. Does not open, modify, move, copy or delete files.
- `M5ReadOnlyRenameScheduleTests.cs`: unit test source for chains, cycles, case-only renames, stationary targets, duplicates, missing staging disclosure, and stale/forged previews.
- `verify_m5_readonly_schedule.py`, Windows gate entry, ADR-026 and this report.

## Security boundaries

`OperationReviewWindow` retains the prior acknowledgement-only behavior (`ExecutionAuthorized=false`). The scheduling service is **not registered with UI as an executor**, creates no disk staging paths, and does not return `ApprovedOperationPlan`.

## Verification evidence

Run the separate static policy checks (see verification log). They do not exercise the C# methods. `dotnet` was unavailable in this authoring environment; Windows build/xUnit/WPF remain unverified. This must remain a candidate until the complete Windows gate passes.

## Next (blockers first)

1. Run Windows .NET 10 restore/build/xUnit and fix defects in M0–M5; run WPF smoke for review dialog.
2. Design and test Windows OS handle-based identity observation and no-overwrite destination reservation, including TOCTOU and case-sensitive-directory behavior.
3. Add crash-safe per-step write-ahead journal and explicit, non-forgeable execution authorization; only then prototype real file rename in an isolated test directory.
4. Implement recovery inspection/Undo and fully test real interruption scenarios before enabling production mutations.
