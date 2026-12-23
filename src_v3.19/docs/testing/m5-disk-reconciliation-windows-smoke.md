# M5 v2.5 Windows verification — NOT PERFORMED

Use **disposable** NTFS test files only; never personal data or a production folder.

1. Run `pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1` on a Windows 11 x64 machine with .NET 10 SDK and Python 3; preserve TRX and logs.
2. Run `dotnet test tests/SmartRename.UnitTests/SmartRename.UnitTests.csproj -c Release --filter FullyQualifiedName~M5DiskReconciliationTests`.
3. Verify a journal with `StepStarted` and file still at source is classified `ExpectedIdentityAtOriginal`, without auto-retry.
4. Move the file in a controlled test fixture, then verify the scanned file ID is at target, while no automatic success/rollback is inferred.
5. Substitute a different file at source or target; verify the report marks the mismatch and performs no mutation.
6. Exercise a directory junction/symlink, a hardlink, a case-only rename and swap A ↔ B. Symbolic staging must remain unresolved.
7. Modify the disk between the two observations; verify `ObservationUnstable` or an indeterminate result. Repeat with an invalid journal and ensure zero disk reads.
8. Confirm that the WPF rename command and CLI real-file mutations are **not enabled**, and that no executor/Undo service was registered from the reconciliation module.

Passing these tests is **not** enough to enable batch execution: a journal-linked physical staging protocol, post-write verification, safety/rollback tests and manual acceptance are still required.
