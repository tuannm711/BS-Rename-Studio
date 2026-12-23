# ADR-011 — Candidate M1 Workspace and scanner contracts

**Status:** PROPOSED — NOT ACCEPTED, pending M0 Windows gates and M1 C# tests. 2026-10-31.

## Context

The user asked to continue development. M0 had passed Python static gates, but the original .NET 10 Windows build, C# tests and WPF smoke test were blocked by absence of an SDK, network access and a project GitHub repo. The existing M0 artifact remains unchanged.

## Candidate design

- Introduce `WorkspaceRecord` and `WorkspaceSummary` domain records. Files are **not** included in `WorkspaceRecord`; the repository streams them separately so large workspaces need not be a single JSON blob.
- Add `IWorkspaceRepository` to Application, independently implemented by `SqliteWorkspaceRepository` in Persistence. No layer inversion or WPF direct storage calls.
- SQLite v1 creates `Workspaces` and `FileItems` with foreign keys, uniqueness and index. Schema version is checked. Future/unversioned unknown databases fail closed. Existing workspace file lists are replaced in a transaction, and a failing replacement rolls back.
- Use local user profile (`LocalApplicationData`) by default; caller may specify a portable database path. SQLite WAL and synchronous FULL apply only to the application DB, never to user file rename operations.
- `SafeFileScanner` implements the existing streaming `IFileScanner` with cancellation, explicit traversal, no recursion into reparse points, and a conservative rejection of reparse-point roots/ancestors. It does **not** support `FollowReparsePoints=true` yet.
- FileItemId is SHA-256(path) truncated to a GUID (workspace index identity), **not** a durable filesystem identity. `FileSystemIdentity` is null. This is explicitly not sufficient evidence for rename/recovery authorization.
- A failure accessing a directory stops the scan. Silent partial scans are forbidden. Diagnostic streaming and resilient per-directory policy require a separately reviewed contract.
- M1 scanner does not read any EXIF/video/music metadata. Future M3 providers use same file descriptors.

## Safety

No file rename, copy, move, delete or metadata write has been implemented. Repository writes ONLY its own SQLite database. File paths and names are stored locally; database should not be published as it can expose personal paths.

## Review items

1. Windows build/test and WPF launch for M0 remain mandatory before accepting M1 code.
2. M1-SRS-005 UI workspace virtualized list, filters, and drag/drop remain unimplemented.
3. Scanner is an I/O-bound async iterator, but UI must consume it through a background worker rather than enumerating on WPF dispatcher; `Task.Yield()` alone does not guarantee UI responsiveness.
4. Need Windows tests for junction ancestor, UNC/long paths, and 10k/100k scan/cancel performance.
5. Confirm chosen SQLite runtime and package versions with restore and license review.
