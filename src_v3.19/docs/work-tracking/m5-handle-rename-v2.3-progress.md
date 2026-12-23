# M5 v2.3 — Windows handle-bound no-overwrite primitive

**Candidate / unaccepted.** Developed from M5 v2.2 without activating mutation in UI/CLI.

Implemented:
- Internal Windows-only same-directory rename primitive using Win32 handle and File ID validation.
- OS-enforced no-replace mode, reparse and cross-directory rejection, error-aware results.
- xUnit Windows fixtures in isolated GUID-named temp directories; no user-file fixtures.
- ADR-029 and new static guard verifying class is internal, not used from user-facing paths, and requires no-replace API.

Validation performed here:
- Static Python checks and archive integrity only (see v2.3 report).
- No `dotnet` or `pwsh` in container; no compilation, xUnit execution, Windows API runtime tests, WPF smoke, or execution authorization.

Next release blockers:
1. Windows `dotnet restore/build/test` including new tests; resolve any compiler or runtime issues.
2. Runtime source and parent directory handle-based checks, physical temp name reservation with safety and no overwrite.
3. Durable journal state transitions tied to each syscall and crash reconciliation.
4. Unforgeable, short-lived batch approval; Undo and Recovery before enabling UI execution.

**M0–M5 formal acceptance: NONE; the live end-user rename feature remains disabled.**
