# ADR-029 — Handle-bound, no-overwrite Windows rename primitive (v2.3)

Status: **SOURCE CANDIDATE — NOT COMPILED, NOT EXECUTOR-AUTHORIZED** (2026-10-31).

## Context

M5 v2.2 captures a read-only baseline File ID at Workspace scan and observes again during review, but no code yet performs a rename through a handle it continues holding. Path-only `File.Move` is not an acceptable execution boundary because another process could replace a source between the last observation and mutation, and replacement of the target must be impossible by default.

## Decision

Add `internal WindowsHandleBoundRenamePrimitive` inside `SmartRename.Windows`, deliberately **not** registered or consumed by Application, Desktop or CLI. Its sole responsibility is an isolated, same-directory, single-file rename with a Windows source handle:

1. Require canonical local drive paths, identical canonical parent directory, non-empty 128-bit expected File ID. Reject UNC, reparse parents, directories, reserved Windows names and alternate data streams. Support no-op without a filesystem mutation.
2. Open the actual source with `CreateFileW(DELETE | FILE_READ_ATTRIBUTES, FILE_SHARE_READ | FILE_SHARE_WRITE, OPEN_EXISTING, FILE_FLAG_OPEN_REPARSE_POINT)`; deny FILE_SHARE_DELETE while the handle is held.
3. Read File ID and reparse attributes from **this same handle** using `GetFileInformationByHandleEx`; reject disagreement with the expected volume-scoped ID or a reparse/directory source.
4. Use `SetFileInformationByHandle(FileRenameInfo, FILE_RENAME_INFO)` with `ReplaceIfExists = FALSE`, never replacement flags, no fallback to `File.Move` or `MoveFileEx`. Construct the native buffer with runtime pointer-sized offsets and UTF-16 byte count.
5. Return a constrained success/failure enum; never treat a failed or cancelled call as a successful rename. No direct user-file path logging.

This is a **primitive**, not a batch executor: it does not generate physical temporary paths, reserve destinations, approve plans, bind live journal state, or provide Undo. The existing read-only preflight/review/schedule/identity audit remain unchanged.

## Important limitations

- The source handle protects the opened file object and prevents ordinary conflicting delete/rename sharing while held, **but does not lock the parent directory or prove that the directory name cannot be swapped between parent-attribute checks**. Destination occupancy still depends on the kernel no-replace guarantee. Cross-directory/cross-volume operations, UNC, case-only renames, ADS and filesystem-specific behavior need further acceptance tests.
- The call is synchronous and cancellation is checked **before** invoking the Windows syscall, not during an in-flight rename.
- No durable pre-/post-syscall journal states exist around this primitive; a crash could happen between the rename and a journal write. Do not connect this primitive to an end-user action until a crash-safe state machine and reconciliation are built.
- The original `ApprovedOperationPlan` remains constructible by callers; no unforgeable execution authorization has been implemented. This primitive **must remain internal/unwired** until the M5 approval protocol and Windows evidence gate are complete.
- Windows .NET 10 build, xUnit, WPF and filesystem behavior have **NOT** been verified in this authoring environment.

## Verification gate

Run `python build/scripts/verify_m5_handle_primitive.py` and all prior static gates. On Windows run `pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1`, including temporary-fixture tests for no overwrite, source ID mismatch, Unicode, same-directory limitation, cancellation and file replacement. The tests create and modify **only GUID-named directories under `Path.GetTempPath()`**, not user Workspaces. In addition, independently test handle rights/ACLs, hard links, case-sensitive directories, alternate data streams, junction races, SMB and interruption between syscall and journal event.

Reference: [Microsoft FILE_RENAME_INFO](https://learn.microsoft.com/windows/win32/api/winbase/ns-winbase-file_rename_info).
