# M1 Draft Implementation Report — 2026-10-31

**Status: CANDIDATE ONLY, NOT BUILD-VERIFIED, NOT ACCEPTED.**

This is a separate development copy of M0 v0.4. The M0 source package remains intact. Per the previously agreed quality gate, M0 must pass `dotnet restore`, `dotnet build`, `dotnet test`, and manual Windows WPF shell smoke before this M1 candidate is merged or treated as completed.

## Prepared

- SRS-003: SQLite schema v1, migration guard, local DB path, workspace save/load/list, atomic replace of scanned file index, async file-entry enumeration.
- SRS-004: read-only explicit recursive scan with cancellation, safe default reparse handling, relative paths, file descriptors, deterministic workspace path IDs.
- Added tests for workspace Unicode and JSON roundtrip, atomic rollback after uniqueness failure, rejected out-of-scope paths, newer database version, scanner recursive/nonrecursive behavior, cancellation and symlinks.
- Contract change documented in `ADR-011` (proposed).
- Added a Python SQL engine validation script that extracts the actual CREATE TABLE migration source, runs it in SQLite, and confirms unique constraint rollback and foreign key enforcement.

## Executed local checks

```text
python3 build/scripts/verify_dependencies.py
STATIC ARCHITECTURE GATE: PASS
Projects: 15; references: 32; central packages: 6

python3 build/scripts/test_verify_dependencies.py
Ran 5 tests ... OK

python3 build/scripts/verify_m1_sql_schema.py
M1 SQLite SQL verification: PASS (schema v1, tables, unique rollback, foreign key).
```

These are Python static/SQLite checks, not evidence that the C# repository or scanner runs.

## Missing, no success claim

- .NET SDK `dotnet restore/build/test` (unavailable here).
- Windows WPF smoke test.
- SRS-005 workspace UI.
- Scanner and SQLite integration tests need execution on .NET 10.
- Large workspace benchmarks, cache invalidation and filesystem ID extraction.

## Next task

On Windows, run `pwsh -NoProfile -File .\\build\\scripts\\verify-m1.ps1`. Inspect logs and correct actual C# compile/test problems, then complete manual M0 WPF check. Only after passing those gates resume SRS-005 UI work and formal M1 acceptance.
