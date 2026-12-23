# M1 SRS-005 UI candidate progress — 2026-10-31

**Status: CODE AUTHORED — STATIC CHECKS ONLY — NOT BUILD VERIFIED — NOT ACCEPTED.** This is the successor to M1 v0.5; original packages remain separate.

## Implemented in candidate

- WPF file-index workbench shared across eight navigation tabs, current-name/path/type/size/mtime columns, 100-row pages and row/column virtualization.
- Workspace selection, add folder, add files, drag/drop, recursive toggle, saved workspace dropdown, rescan, cancellation and exact-case relative-path substring filter.
- Application `WorkspaceCoordinator` (create/rescan/list/load/page); scan off the WPF dispatcher; source files are never renamed, deleted or moved.
- SQLite `FilePageRequest` / `FilePageResult` with bounded pagination, transactional count and page read; atomic creation of Workspace and initial index in one transaction; no SQLite schema bump.
- Windows composition boundary (ADR-012) preserving UI -> Application design intent; no direct UI filesystem mutations.
- Unit test source for paging/Unicode, literal `%_` filter, failed rescan, cancellation and invalid page sizes.
- M1 UI static checker; Windows candidate verification script, CI flow integration, manual checklist.

## Local evidence (not runtime .NET validation)

- `python build/scripts/verify_m1_ui.py`: PASS
- `python build/scripts/verify_m1_sql_schema.py`: PASS
- `python build/scripts/verify_dependencies.py`: PASS
- `python build/scripts/test_verify_dependencies.py`: PASS 5/5

## Not completed

- Windows restore, build and C# xUnit run; GUI real launch and DPI/accessibility/interaction smoke.
- Formal M0 acceptance. M1 remains a separate unmerged candidate.
- Full workbench editing, configurable exclusions, metadata/rules/preview and rename operations.
- Real .NET test confirmation of atomic Workspace creation and cancellation behavior (ADR-012).
- Large workspace benchmarks, keyset paging, filter semantics beyond exact-case substring.
