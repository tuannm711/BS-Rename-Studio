# ADR-028 — Capture Windows file identity during Workspace scanning (v2.2)

Status: **SOURCE CANDIDATE, NOT BUILT / NOT ACCEPTED** (2026-10-31).

## Context

The v2.1 Windows identity audit could compare a known `FileDescriptor.FileSystemIdentity`, but
M1's `SafeFileScanner` populated it with `null` on every scan. The scan-to-review chain therefore
had no trustworthy baseline to detect replacement of a file by another file with the same
name, size and modification time. Windows API interop was also using the 4-byte `BOOL` layout
for two 1-byte `BOOLEAN` members of `FILE_STANDARD_INFO`.

## Decision

- Keep `SafeFileScanner` operating-system agnostic and read-only. Wrap it at Windows composition
  with `WindowsIdentityCapturingScanner` and `WindowsHandleIdentityReader`.
- On scan, retain an OS-derived `VolumeSerialNumber:FileId128Hex` **only if** two transient
  handle observations agree with each other and with the scanned file type, size and mtime.
  Never trust a FileSystemIdentity supplied by the inner scanner. Symlink/junction leaves
  are not promoted. Missing/unsupported/racy identities remain `null`: the file stays
  visible for read-only browsing, but cannot advance toward execution approval.
- `FileEntry` already serializes the identity into the existing SQLite `EntryJson` column.
  **No schema migration is needed.** Prior Workspace indices with null baseline require
  rescan; do not silently upgrade them during an audit.
- Fail closed in `ReadOnlyFileIdentityAuditService` with
  `M5_IDENTITY_SCAN_BASELINE_MISSING` if the baseline is absent, and
  `M5_IDENTITY_SCAN_ID_CHANGED` if it differs. This affects the read-only audit only.
- Correct `FILE_STANDARD_INFO.DeletePending`/`Directory` P/Invoke layout to **byte** (Win32
  `BOOLEAN`), not 4-byte `BOOL`. Reject an all-zero 128-bit file ID as unsupported.

## Security and compatibility

- **NO execution authorization** is created or implied; neither scan nor audit holds a source
  handle until execution. Other processes can still replace file objects after scanning.
- Volume and File ID are file-system-specific observations, not permanent unique IDs or
  cryptographic integrity proofs; SMB, virtual filesystems, zero IDs, and file ID reuse
  require platform testing. File hard links share one ID; a planned executor must handle this.
- If Windows does not support identity reads, file indexing continues without the ID.
  The audit requires rescan/compatible drive, rather than guessing.
- Real execution requires an independent handle-held, race-safe plan, destination reservation,
  durable journal step semantics, Undo/recovery and complete Windows acceptance first.

## Verification

1. `python build/scripts/verify_m5_scan_identity.py` plus all previous M0–M5 static checks.
2. On Windows: `pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1`,
   which runs restore, build, xUnit and publishes evidence.
3. Manually scan/rescan a new Workspace, reopen persisted entries, and compare captured IDs
   against fresh Windows handle observations. Try NTFS, case-sensitive folder, SMB and
   reparse points; check that missing/unsupported baseline blocks the audit.
4. **Not run here:** Windows build/xUnit/WPF/SMB manual tests, real rename, Undo or recovery.

Windows sources:
- https://learn.microsoft.com/windows/win32/api/winbase/ns-winbase-file_id_info
- https://learn.microsoft.com/windows/win32/api/winbase/ns-winbase-file_standard_info
