# ADR-027 — Read-only Windows handle identity audit (v2.1)

Status: **SOURCE CANDIDATE / NOT BUILT OR ACCEPTED** (2026-10-31).

## Problem

The v1.6 preflight uses path / timestamp / size observation; the v2.0 graph scheduler uses path occupancy. A file can be replaced without preserving its attributes, and path names are not OS file identities. No user-file mutation can be enabled based on these snapshots.

## Decision

- A new `IWindowsFileIdentityReader` and `WindowsHandleIdentityReader` read `FILE_ID_INFO` via `GetFileInformationByHandleEx(FileIdInfo)` after `CreateFileW(OPEN_EXISTING, FILE_READ_ATTRIBUTES)` with `FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS`. The latter allows inspection of directories; a reparse point is inspected, not followed at the final path component. The handle is immediately disposed after the observation.
- Identity is the **volume serial number and 128-bit file ID**; never derive it from a file name or a workspace GUID. Read file attributes, byte size and last-write time from the *same handle* when available.
- Return Missing / Present / Unavailable / Unsupported explicitly. Unsupported or inaccessible observations **fail closed**. Linux/non-Windows has no simulated success.
- `ReadOnlyFileIdentityAuditService` binds the report to the existing preview+logical schedule, repeats preflight, checks ancestors for reparse points, compares known baseline identity if the Workspace has one, compares actual target occupants with expected batch member identity and re-reads sources to detect mid-audit changes.
- The older scanner does not yet populate `FileSystemIdentity` (null); this is a documented gap, not silently treated as a verified baseline. Future scanner work must capture this field as part of the Windows snapshot process and use an identity-aware execution handle strategy.
- The audit emits information **only**. It does not hold handles for execution, reserve a destination, create a physical staging path, write a journal event, or authorize execution. No UI Execute command is enabled.

## Limits and explicit threat model

- Observations immediately become stale; holding a handle *during audit only* cannot prevent TOCTOU races between audit and a future rename.
- Symlink/junction parents are inspected but cannot be race-free without an opened-and-held directory-handle chain. SMB / ReFS / FAT and per-directory case-sensitivity need Windows integration tests.
- No directory renaming, cross-folder moving, hardlink rewriting or crash recovery in v2.1. No `File.Move`, `SetFileInformationByHandle`, or recovery write operations.
- File IDs can be reused after deletion and file systems differ in persistence; IDs are not cryptographic security tokens.

## Verification gate

- Run `python build/scripts/verify_m5_file_identity.py` and the complete inherited M0–M5 static suite.
- On Windows run `pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1` to compile and execute xUnit tests, including a real temporary-file native-handle test.
- Manually test native identity on NTFS, ReFS/SMB where available, reparse points, inaccessible paths, case-only paths, and changed files. Record logs. Do not enable writes based on these results alone.

Official Windows API basis: https://learn.microsoft.com/windows/win32/api/winbase/ns-winbase-file_id_info and https://learn.microsoft.com/windows/win32/api/fileapi/nf-fileapi-getfileinformationbyhandleex .
