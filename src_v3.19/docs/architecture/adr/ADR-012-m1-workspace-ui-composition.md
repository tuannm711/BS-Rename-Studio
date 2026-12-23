# ADR-012 — M1 candidate Workspace UI / dependency composition

**Status:** PROPOSED (2026-10-31). Not accepted until Windows .NET 10 compilation, tests and UI smoke.

## Decision

- Keep 15 projects and the eight existing product tabs. Implement SRS-005 candidate within the WPF Desktop project without adding a new project.
- Add an `Application.WorkspaceCoordinator` responsible for scan/create/rescan/page orchestration; it depends on `IFileScanner`, `IWorkspaceRepository` and `IClock` only.
- Reuse `SmartRename.Windows` as the Windows composition boundary: it references the filesystem + SQLite adapters, constructs the coordinator, and exposes it via `WindowsWorkspaceComposition`. `SmartRename.Desktop` references `SmartRename.Windows` but does not reference filesystem/persistence assemblies directly. A narrow exception is encoded in `verify_dependencies.py`.
- UI ViewModel holds observable state; native folder/file pickers and drag/drop events are the only code-behind actions. User file content is never changed by M1.
- Query SQLite with a bounded `FilePageRequest` (1–500 entries) and `FilePageResult` rather than pushing an unbounded table into WPF. Workspace list remains shared between eight navigation tabs.
- Search currently means **exact-case relative path substring** (SQLite `instr`), not arbitrary Regex, glob, or fully Unicode-aware case folding. Deliberately choose literal semantics to prevent SQL wildcard confusion.
- Scanner executes on `Task.Run`, returns a bounded staged collection (max 200,000 entries) before updating index; UI only keeps one page in an ObservableCollection. Future work must replace staging with a disk-backed transaction for larger datasets.

## Limitations / unresolved

1. A new Workspace and its initial index are now inserted atomically in a single SQLite transaction. The new test proves duplicate item IDs roll back both; .NET execution remains unverified.
2. SQLite `LIMIT OFFSET` is adequate for candidate pages but expensive at very large offsets. Evaluate keyset pagination and indexing in performance tests.
3. Workspace path scanning does not yet offer configurable exclusions, skipped-error diagnostics, or import into an existing workspace. Those are release requirements; do not silently present them as completed.
4. Manual WPF smoke and real NuGet restore are blocked. M1 UI source is **not** a verified working Windows application.

## Acceptance gates

Run `python build/scripts/verify_m1_ui.py`, `python build/scripts/verify_m1_sql_schema.py`, `python build/scripts/verify_dependencies.py` and `python build/scripts/test_verify_dependencies.py`. On Windows, run `pwsh -NoProfile -File .\build\scripts\verify-m1.ps1`, then complete `docs/testing/m1-workspace-ui-smoke.md`. Record actual outputs and failures.
