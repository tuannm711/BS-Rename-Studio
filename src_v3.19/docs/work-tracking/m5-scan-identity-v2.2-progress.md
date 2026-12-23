# M5 v2.2 source candidate — scan-time Windows file identity (2026-10-31)

**STATUS: SOURCE AUTHORED; NOT BUILT / NOT ACCEPTED.** No file mutation capability.

## Scope

- New read-only `WindowsIdentityCapturingScanner` wraps M1 scanner through Windows composition.
- Double-observation identity fingerprint stored in `FileDescriptor.FileSystemIdentity`; null
  on unsupported/changed/reparse rather than a fabricated ID.
- Existing SQLite `FileItems.EntryJson` retains identity without schema change.
- M5 audit denies missing scan identity, so old workspace records must be rescanned.
- Native `FILE_STANDARD_INFO` BOOLEAN layout corrected; zero 128-bit IDs rejected.
- C# unit tests added (stable, changed, unavailable, metadata mismatch, cancellation, Windows
  temporary-file integration); audit tests updated for mandatory baseline.
- Static gate added; Windows CI script now includes it.

## Verification truth

- Static verification can be run in Linux and is **not** a substitute for .NET tests.
- Windows restore/build/xUnit and live WPF smoke are **not run in this environment**.
- No rename, staging, Copy, Move, Delete, Undo or recovery is enabled.
- Some inherited .NET code may still contain compilation or behavioral defects because
  the entire candidate line M0–M5 has never passed a Windows SDK gate.

## Next acceptance tasks

1. Build/test entire .NET 10 solution on Windows, fix compile and xUnit errors.
2. Run M1 workspace scan and SQLite reopen on NTFS, junctions, SMB if accessible.
3. Verify Win32 native structs (sizeof FILE_STANDARD_INFO = 24) and actual file handles.
4. Keep M5 execution locked until exclusive/held handle strategy, staging, journal commit,
   cancellation and recovery are implemented and verified.
