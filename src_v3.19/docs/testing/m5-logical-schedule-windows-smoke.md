# M5 v2.0 — Windows verification checklist (candidate only)

Run on Windows 11 with .NET 10 SDK, Python 3 and PowerShell 7 from the repository root:

```powershell
pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1
```

1. Verify restore/build/xUnit outputs and retain TRX plus `build/verification/M0-M5/verification-summary.json`. Run specifically `dotnet test tests/SmartRename.UnitTests/SmartRename.UnitTests.csproj --filter FullyQualifiedName~M5ReadOnlyRenameScheduleTests`.
2. Confirm that the read-only schedule tests for swaps, case-only rename, chains and duplicate target pass. Inspect `LogicalRenameStep` results and ensure stage/finalize contain only symbolic GUID slots, no physical temp filenames.
3. Test the existing WPF review UI: unchanged review, blocked/stale preflight, explicit staging consent, dismiss, expiry and re-edit invalidation.
4. Test path validation on NTFS and a directory with per-directory case sensitivity enabled, and document policy differences before permitting real filesystem execution.
5. Verify no `File.Move`, `File.Copy`, `File.Delete`, `Directory.Move` or executor registration was added as part of v2.0.
6. Do not mark M5 approved or enable write actions. OS handle-based file identity, no-overwrite temp slot reservation, crash-safe journaling, Undo and recovery remain missing.
