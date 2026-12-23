# SMART RENAME STUDIO — M0 VERIFICATION HARDENING (2026-10-31)

## Scope

Incremental hardening of the existing SRS-001/SRS-002 foundation. No M1 or M2 implementation; no SQLite, file scanner, real rename executor, metadata parser or mapping adapter added. This is **NOT** an M0 completion report.

## Changes

1. Strengthened Python architecture checker: validates 15 project inventory against `.slnx`, reference existence and cycles, allowed layers, centrally managed package versions, target frameworks, required documentation and forbidden direct mutation APIs in non-filesystem layers.
2. Added 5 negative/positive Python self-tests for the checker.
3. Added Windows verification script with per-step logs, machine-readable summary, fail-on-error behavior, and automated CI artifact upload.
4. Added semantic C# tests for EXIF local time, missing vs empty metadata, rule compile severities, safe scanning default, workspace serialization, interface cancellation and streaming contracts.
5. Added Windows manual WPF shell smoke checklist; this cannot be replaced by CI compilation alone.
6. Documented the ambiguous M0 SQLite migration wording as proposed ADR-010; SRS-003 remains M1 pending approved clarification.
7. Updated work-tracking, README and GitHub Windows workflow.

## Evidence from execution environment

Environment: Linux container, 2026-10-31, no `dotnet` or PowerShell installed; host DNS cannot resolve `dot.net` for SDK installation. No Windows runner available to this local working copy. No matching Smart Rename Studio repository found in the connected account's repository search.

```text
$ python build/scripts/verify_dependencies.py
STATIC ARCHITECTURE GATE: PASS
Projects: 15; references: 29; central packages: 5
Verified: .slnx inventory, references, cycles, layers, NuGet central versions, UI mutation policy, required files
NOTE: This is not a dotnet restore/build/test and does NOT complete M0.

$ python build/scripts/test_verify_dependencies.py
5 tests passed (baseline, forbidden File.Move, layering, NuGet versions, .slnx manifest).
```

**NOT EXECUTED:** `dotnet restore`, `dotnet build`, `dotnet test`, Windows WPF smoke launch. **Do not infer successful compilation.** C# tests are authored but unexecuted.

## Gates

| Gate | State |
|---|---|
| Static reference, solution, layering, package declaration | PASS in Linux authoring environment |
| Static-validator self-tests | PASS (5/5) |
| Windows .NET 10 SDK restore | NOT RUN |
| Windows Release build | NOT RUN |
| C# unit and contract tests | NOT RUN |
| WPF eight-tab shell manual check | NOT RUN |
| M0 formally accepted | NO |
| M1 begun | NO |

## Next task

On Windows: `pwsh -NoProfile -File .\build\scripts\verify-m0.ps1`. Then complete `docs/testing/m0-windows-verification.md`, fix any real errors, attach logs/TRX and update milestone status only when both gates are green. When M0 is formally accepted, begin SRS-003/004.
