> **M5 v3.19 SOURCE CANDIDATE — NOT WINDOWS BUILT:** Added a read-only *staging candidate disk reconciliation* for swaps/cycles. A sealed staging intent + verified journal prefix + independent rehearsal are required; physical candidate paths, source/target paths and ancestors are double-observed by Windows File ID. A matching candidate is NOT a verified execution-time stage binding and NEVER authorizes Undo or rename. Ten xUnit cases written but NOT RUN. See ADR-044 / `docs/work-tracking/m5-v3.19-staging-candidate-disk-reconciliation.md`.

> **M5 v3.18 CANDIDATE (NOT BUILT):** Read-only physical checkpoint for verified *direct-only* journal prefixes. Reconstructs logical locations and observes Windows File ID/metadata twice across both occupied and vacant paths, plus parent directories; staging prefixes fail closed. Nine xUnit cases authored but NOT RUN. No execution/Undo authority. See ADR-043.

> **M5 v3.17 CANDIDATE (NOT BUILT):** Memory-only interrupted-batch Undo now simulates only a contiguous `Verified` journal prefix and rejects ambiguous steps, mismatched schedule digests and out-of-order evidence. It never inspects physical disk state or authorizes automatic Undo. Added Python reference/mutation gates plus C# xUnit tests (not executed); Windows .NET build and real recovery remain open. See ADR-042 and `docs/work-tracking/m5-v3.17-interrupted-undo-progress.md`.

> **M5 v3.16 CANDIDATE (NOT BUILT):** Added a **memory-only logical Undo rehearsal** that reverses a previously verified forward schedule, simulates cycles/temporary slots, preserves file ownership and verifies exact original paths. This is **not operational Undo or crash recovery**, and no filesystem writes are enabled. Nine xUnit tests authored but unrun; independent Python model passes. See `docs/work-tracking/m5-v3.16-logical-undo-rehearsal.md`.

> **M5 v3.15 CANDIDATE (NOT BUILT):** Added a pure in-memory logical batch rehearsal to check chained, cyclic and case-only renames before an eventual executor. No disk mutation, recovery or production wiring. Python reference tests pass; Windows .NET/xUnit/WPF acceptance remains open. See `docs/work-tracking/m5-v3.15-logical-rehearsal.md`.

## Latest candidate: v3.14 (2026-11-01)

M2 Preview, M5 Preflight and the M5 logical scheduler now reject destinations that differ from an existing source only in Unicode normalization (NFC/NFD), even when that source is also moving. This is intentionally conservative until file-handle execution is implemented; exact and case-only dependencies remain supported. Six C# xUnit tests are added but **not executed**. The Python reference/structural guard is not a replacement for .NET 10 compilation and Windows acceptance. **No real renaming, Undo or recovery is enabled.** Run `Verify-on-Windows.cmd` on Windows 11 with .NET 10 SDK to collect actual results.

> **LATEST SOURCE CANDIDATE v3.12 — NOT WINDOWS BUILT (2026-11-01):** Fixed M4 mapping's Windows target collision comparer to remain case-insensitive and NFC-normalized even when table key matching uses IgnoreCase=false. Added three C# regression tests (NOT RUN), Python source guard and CI. See `docs/work-tracking/m5-v3.12-mapping-target-collision.md`. No rename writes enabled; .NET build/xUnit and Windows acceptance remain open.

> **v3.11 Workspace concurrency candidate:** Prevents a stale concurrent rescan from overwriting a newer index using an optimistic SQLite fingerprint check. Unbuilt .NET source; see `docs/work-tracking/m5-v3.11-concurrent-index-guard.md`. No execution or Undo enabled.

> **LATEST SOURCE CANDIDATE v3.10 — NOT WINDOWS BUILT (2026-11-01):** Workspace root settings now invalidate the stored file index atomically on change. Index replacement re-checks root settings inside the SQLite write transaction to reject a stale scan. Added 2 xUnit cases (not run) and SQLite/guard regression checks. No batch executor or Undo. See `docs/work-tracking/m5-v3.10-workspace-root-invalidation.md`.

> **LATEST SOURCE CANDIDATE v3.9 — NOT WINDOWS BUILT (2026-11-01):** Workspace settings and indexed rows now load through a single bounded SQLite read transaction. This prevents hybrid old/new preview snapshots during a concurrent rescan. Three .NET xUnit fixtures authored but NOT run; real SQLite WAL Python concurrency fixture and guard self-tests passed. No batch rename or Undo. Read `docs/work-tracking/m5-v3.9-atomic-index-read.md`.

> **v3.8 candidate (not built):** Stable multi-root Workspace ordering for indexed previews and
> SQLite pages; tests and Windows CI gate added. No user-file rename enabled.
> See `docs/work-tracking/m5-v3.8-deterministic-workspace-order.md`.

> **LATEST SOURCE CANDIDATE v3.7 — NOT WINDOWS BUILT (2026-11-01):** M2 Workspace snapshot identity now includes a SHA-256 content hash of the stored index, instead of relying on a Workspace settings timestamp unaffected by rescans. Added xUnit regressions and Python static mutation gates. No .NET/Windows build, no file-writing executor or Undo. See `docs/work-tracking/m5-v3.7-snapshot-consistency-progress.md`.

> **Latest v3.6 candidate:** Windows build/test evidence is now bound to an immutable source SHA-256 fingerprint checked before and after build and again at ZIP packaging. A changed or missing source fingerprint fails closed. Still NOT built or accepted on Windows, no user-file renames. See `docs/testing/m5-source-bound-build-evidence-v3.6.md`.

> **Latest v3.5 source candidate:** Offline evidence packs now independently validate both xUnit TRX suites and the build/test step summary before reporting PASS; source fingerprint includes `global.json`. Still NOT built or accepted on Windows. See `docs/testing/m5-evidence-integrity-v3.5.md`. No real file mutation is enabled.

> **v3.4 source diagnostic update:** Double-click `Verify-on-Windows.cmd` on a Windows 11 test machine to run the existing gate and locally package TRX, build logs and evidence manifest into `SmartRename_Windows_Verification_Evidence.zip`. This is NOT an app installer or a passed Windows test. See `docs/testing/windows-one-click-verification-v3.4.md`.

> **Latest v3.3 candidate, NOT Windows built:** Local File ID observation is fail-closed on unsupported path namespaces. Read ADR-038 / `docs/work-tracking/m5-v3.3-identity-path-policy-progress.md`. No file-writing executor or Undo is available.

> **LATEST v3.2 SOURCE CANDIDATE — NOT BUILT:** Native rename policy now matches Preview/Mapping for reserved names with spaces before extensions and max filename length. The CLI/UI still cannot rename user files. Run the Windows build/test gate and inspect both TRX files before accepting any milestone.

> **LATEST 2026-11-01 v3.1 (SOURCE CANDIDATE):** Corrected the internal Windows handle-bound rename primitive to reject `CONIN$` and `CONOUT$` device aliases, consistent with Preview and Mapping. Added OS-independent source regression and xUnit tests for DOS-device names and native x64 `FILE_RENAME_INFO` buffer offsets. These have **not** been compiled or run under .NET; rename UI remains disabled. `python build/scripts/verify_v31_native_boundary.py` and `pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1`. See `docs/work-tracking/m5-v3.1-native-boundary-progress.md`.

> **v3.0 verification-hardening candidate (not an app release):** Separate .NET UnitTests/ContractTests and fail-closed TRX evidence checks added to Windows gate. No Windows build/test completed. See `docs/testing/m0-m5-windows-build-evidence-v3.0.md`.

> **M5 v2.9 candidate:** Added 12 self-contained crash-injection reference tests (`python build/scripts/m5_fault_injection_sandbox.py`) that modify **only their own temporary fixtures**. They do not run .NET, validate Windows handles, enable rename or provide recovery. See ADR-035.

> **LATEST v2.8 SOURCE CANDIDATE — NOT BUILT OR ACCEPTED:** Read ADR-034 and `docs/work-tracking/m5-execution-readiness-v2.8-progress.md`. New read-only readiness check combines journal, schedule and current File ID observations. It never authorizes mutation, reserves a temporary name, or enables UI/CLI writes. Windows .NET 10 build/xUnit/WPF gates remain open.

> **CURRENT v2.7 SOURCE CANDIDATE — NOT A WINDOWS RELEASE:** Durable physical staging intent may be recorded to SQLite but never changes or reserves user files. Source and 8 test cases are authored; .NET Windows build/xUnit and WPF remain unverified. Read ADR-033 and `docs/work-tracking/m5-durable-staging-intent-v2.7-progress.md`.

> M5 v2.6 latest source candidate: read-only physical staging candidates. No physical reservations and NO user-file writes. Not compiled/tested on Windows. See ADR-032.

> **Current v2.5 SOURCE CANDIDATE (M5):** Read-only journal-to-disk file identity reconciliation and 13 authored xUnit cases. It never authorizes rename, Undo or recovery. No .NET/Windows build or tests have been executed; see ADR-031 and `docs/work-tracking/m5-disk-reconciliation-v2.5-progress.md`.

> **Current candidate v2.4 (M5):** Read-only durable execution-evidence state replay from verified SQLite journal. No real execution/Undo/recovery. No .NET build or Windows acceptance yet. See `docs/work-tracking/m5-durable-state-replay-v2.4-progress.md`.

> **v2.3 (UNVERIFIED SOURCE CANDIDATE):** Includes an internal Windows handle-based, no-overwrite same-directory rename primitive for isolated test fixtures only. End-user rename remains OFF. Windows .NET build/tests remain mandatory; see ADR-029.

> **v2.2 M5 SCAN IDENTITY (SOURCE ONLY, NOT WINDOWS-VERIFIED):** Workspace scans now
> attempt two consistent Windows File ID observations and store the verified baseline.
> Older Workspace indices must be rescanned; unverified IDs never authorize execution.
> Corrects native `FILE_STANDARD_INFO` boolean marshalling. Still no file mutations,
> .NET build/xUnit/WPF acceptance, Undo, or recovery. See ADR-028.

> **v2.1 READ-ONLY Windows File Identity source candidate:** adds a native Windows handle identity reader + audit. NOT built/tested on Windows, NO rename/move/delete enabled. See ADR-027.

> **Newest source candidate v2.0:** Adds a *read-only logical rename schedule* for rename chains, swaps, cycles and case-only renames. No real file rename path, no write authorization, no recovery. Windows .NET 10 build/xUnit and WPF smoke remain pending. See ADR-026 and the v2.0 report.

> **Newest candidate: M5 v1.9 read-only review UI.** After generating a preview, click **Review proposed changes** to inspect the source/target paths and any warnings. Acknowledgement is stored locally through the v1.8 journal service; **no file renames occur, no execution is authorized**. This is unbuilt source. See ADR-025 and the Windows review smoke checklist.

> **M5 v1.8 source candidate, not a Windows executable.** Adds a short-lived read-only rename review manifest and opt-in acknowledgement recorded in the SQLite operation journal. It cannot rename, copy or move files and is NOT an execution authorization. Build and xUnit on Windows remain unverified. See ADR-024.

> **Latest source candidate: M5 v1.7** — append-only SQLite operation journal, with hash-linked events and an independent operation-head record. No file mutations, Undo, or approval; `.NET 10` Windows build and xUnit are still unverified. Read ADR-023 and `docs/work-tracking/m5-journal-v1.7-progress.md`.

> **Latest source: v1.6 M5 read-only preflight candidate (not compiled or Windows-verified).** It does not rename files. See `docs/work-tracking/m5-preflight-v1.6-progress.md`.

> **LATEST WORKING CANDIDATE: M4 v1.5 (formula trust + XLSX integrity)** — source only; Windows .NET 10 compilation, xUnit, WPF and Excel compatibility still unverified. No source-file mutation. See ADR-021 and `docs/work-tracking/current-work.md`.

> **CURRENT COPY: M4 v1.3 CSV/XLSX TABLE MAPPING CANDIDATE, not compiled or Windows-verified.** Read ADR-018.

> **CURRENT ARTIFACT: M3 v1.1 RAW METADATA / DETERMINISTIC RESOLVER CANDIDATE (NOT WINDOWS BUILD VERIFIED).** Raw inventory requires both GPS consent and the separate raw opt-in; inventory is capped. Source conflicts show warnings. No file mutation. See ADR-017.

> **CURRENT ARTIFACT: M3 v1.0 METADATA BUILDER CANDIDATE (NOT BUILD-VERIFIED).** The Metadata Rule Builder and searchable provenance-aware Inspector are authored; no file-mutating executor is present. Run `pwsh -NoProfile -File .\build\scripts\verify-m3.ps1` on Windows with .NET 10 and follow `docs/testing/m3-builder-smoke.md`.

> **M2 v0.8 ADVANCED UI PREVIEW CANDIDATE (NOT BUILD-VERIFIED).** Adds the declarative compiler, read-only validation, Quick + Advanced WPF rule editor with condition/scope and rule traces. No actual rename/move/copy/delete. On Windows run `pwsh -NoProfile -File .\build\scripts\verify-m2.ps1`, then manually inspect WPF; metadata and spreadsheet modules remain required but not implemented.

> **M1 v0.6 UI CANDIDATE — NOT BUILT/ACCEPTED.** SRS-003, SRS-004, SRS-005 source is authored. No source files are renamed, copied, moved or deleted. M0 Windows gates remain pending. Read `docs/work-tracking/m1-ui-candidate-progress.md`.

> **M1 CANDIDATE (NOT BUILT / NOT ACCEPTED):** This copy prepares SRS-003/SRS-004. See `docs/work-tracking/m1-candidate-progress.md`. M0 Windows .NET and WPF gates remain pending.

# Smart Rename Studio — M0 Foundation scaffold

Offline-first Windows desktop batch file renamer. **Not a functioning file renamer yet.** The full initial release targets merged V1+V2 features including image/audio/video/PDF/Office metadata, Excel/CSV mapping, safe preview, journaling, recovery, WPF UI, CLI and installer/portable.

## Status (latest v1.5 source candidate)

M0–M4 have cumulative **source candidates**: Workspace scanner/SQLite/UI, rule preview, metadata
providers and builder, and Excel/CSV Mapping with text-only XLSX export. v1.5 defaults to rejecting
Excel formulas and adds explicit cached-value opt-in and OOXML integrity checks. The source has
**NOT** been built or xUnit/WPF-tested on Windows, and no milestone is accepted. No actual file
rename/move/copy/delete engine is enabled. Older version notes below are historical.

## Prerequisites

Windows 11 x64, .NET 10 SDK, Python 3 for architecture check, internet for first NuGet restore. WPF build is Windows-targeted. `global.json` permits .NET 10 feature-band roll forward.

## Windows quickstart

```powershell
python build/scripts/verify_dependencies.py
dotnet --info
dotnet restore SmartRenameStudio.slnx
dotnet build SmartRenameStudio.slnx -c Release --no-restore
dotnet test SmartRenameStudio.slnx -c Release --no-build --no-restore
# Optional shell demo, NOT a functional app:
dotnet run --project src/SmartRename.Desktop/SmartRename.Desktop.csproj
```

## Layout

- `docs/product`: canonical requirements v0.2/v0.3, M0 handoff.
- `docs/architecture`: architecture invariants and ADR.
- `src/SmartRename.Domain`: serializable immutable records.
- `src/SmartRename.Application`: service interfaces and real DI clock only.
- `src/SmartRename.*`: future adapters, no fake parsers/executors.
- `tests`: M0 unit and contract test code.
- `.github/workflows/ci-windows.yml`: Windows build/test gate.

See `docs/work-tracking/current-work.md` for what has and has not been tested. `design/ui-prototype.html` is a visual reference, not production.

## M0 verification hardening (2026-10-31)

The repository includes a strict static architecture gate and a Windows-native build/test runner. To verify M0 on a Windows machine with Python 3, .NET 10 SDK and PowerShell 7:

```powershell
pwsh -NoProfile -File .\build\scripts\verify-m0.ps1
```

This creates `build/verification/M0/verification-summary.json` and full step logs. GitHub Actions uses the same runner (the repository must be uploaded and Actions enabled). Interactive WPF launch is checked separately in `docs/testing/m0-windows-verification.md`. **M0 is not done until Windows verification and the manual WPF smoke check pass**. No M1 work is included in this package. SQLite migration sequencing discrepancy is documented in ADR-010.

## M1 UI candidate validation

```powershell
pwsh -NoProfile -File .\build\scripts\verify-m1.ps1
```

Then use `docs/testing/m1-workspace-ui-smoke.md` for the manual WPF test. The UI reads files to build a local SQLite index only; it does not rename or alter source files. It indexes a maximum of 200,000 entries per scan in this candidate, presents 100 rows per page, and searches exact-case relative path substrings.

## M2 v0.8 Advanced Rename candidate (unverified)

The **Advanced Rename** tab now has rule cards for add/duplicate/delete/reorder, enable/disable, three parameters, file/folder scope, optional condition, and a Preview pipeline button. Select a row in the shared table to display a rule trace. Changes clear stale previews, while page navigation keeps the last preview in memory. Rules are **not saved to a preset or Workspace** yet.

Run `pwsh -NoProfile -File .\build\scripts\verify-m2.ps1` on Windows with the .NET 10 SDK, and follow `docs/testing/m2-advanced-windows-smoke.md`. This version does not rename any files, and must not be considered build-verified just because Python checks passed.


## M3 metadata read-only candidate v0.9

Canonical registry, EXIF/audio/PDF via external ExifTool, multimedia via external ffprobe, and OOXML core property inspection are now authored. Select a workspace file then Metadata Explorer → Read metadata. GPS is opt-in. These are source candidates, not Windows-validated builds; **NO file rename, copy, move or delete capability** is enabled. Verify with `pwsh -NoProfile -File .\build\scripts\verify-m3.ps1` and the manual checklist in `docs/testing/m3-metadata-smoke.md`. ExifTool and ffprobe executables are not bundled.

## M3 Metadata Rule Builder candidate v1.0

- Inspect canonical fields, normalized values and raw-source provenance, filter by state and search field/value/provider/tag; full raw tag inventory is not implemented.
- Build photo/audio/Office filename templates with registered metadata keys, optional format/fallback, validate, preview, and add as a `TemplateName` step in Advanced Rename. The same Rule Compiler evaluates all previews; no source file changes occur.
- GPS stays off by default in Inspector and is not permitted in rename preview; selecting a new file or revoking GPS opt-in clears the Inspector rows.
- The metadata reader executables (ExifTool, ffprobe) are **not bundled** and must be installed/approved separately. Source validation is not Windows acceptance.

Run `python build/scripts/verify_m3_builder.py` for source checks and `pwsh -NoProfile -File .\build\scripts\verify-m3.ps1` on Windows for build/test validation.

## M3 v1.1 provisional raw metadata inspection

The Metadata Explorer can now show extra raw tags after the user explicitly opts into GPS/private fields **and** raw inventory; it is intentionally bounded to 256 tags with truncated values and does not provide an exhaustive full dump. Changes to consent clear UI results. Canonical metadata collisions are resolved deterministically and flagged without logging private values. Run `python build/scripts/verify_m3_raw_resolver.py` for static checks and `pwsh -NoProfile -File .\build\scripts\verify-m3.ps1` on Windows for the necessary actual build/test gate.

### M4 extended v1.3 source candidate

Adds XLSX text-only report export, Excel sheet selection, exact manual map repair, and a bounded Table+Metadata template renderer. See ADR-019 and `docs/testing/m4-extended-v1.3-windows-smoke.md`. **Not built or acceptance-tested on Windows**; no actual file rename executor.


## M4 safety hardening candidate v1.4

Previously mapped files missing from the latest Workspace are now rejected before target-collision checks; inherited reparse points and `COM¹`/`LPT²`-style device names are blocked. New xUnit regression tests are included but not yet run.

To verify on Windows 11 with .NET 10 SDK, PowerShell 7 and Python 3:

```powershell
pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1
```

This creates `build/verification/M0-M4/verification-summary.json`, individual logs and TRX files. Interactive WPF, Excel interoperability and real ExifTool checks remain mandatory separate gates. No production file mutation code is enabled.

## M4 v1.5 formula trust (current)

Excel/XLSX formula cells are **blocked by default**, even with cached values. To opt in, check
`Allow cached Excel formula values (may be stale; no calculation)` in Excel/CSV Mapping and
reimport. This does not calculate formulas or prove freshness. XLSX container duplication and
worksheet cell-address consistency are checked before mapping. See ADR-021.

```powershell
python build/scripts/verify_m4_formula_safety.py
pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1
```

This candidate is not an executable or a completed Windows release.

## M5 v1.7 journal validation (pending Windows tests)

The new `SqliteOperationJournal` writes evidence only to app-owned `operations.db`.
Run `python build/scripts/verify_m5_journal.py` for source/SQLite schema checks; on
Windows 11 with .NET 10 SDK run:

```powershell
pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1
```

This does not execute file renames or prove recovery. Do not approve operation steps
based on journal integrity alone.

## M5 v2.0 read-only logical rename schedule

`ReadOnlyRenameScheduleService.Build(snapshot, preview, preflight)` creates an abstract sequence of rename steps for chains and cycles, including opaque staging slots for swaps and case-only name changes. It does not create temporary files or authorize writes.

On Windows with .NET 10 SDK:

```powershell
pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1
```

See ADR-026, `docs/testing/m5-logical-schedule-windows-smoke.md`, and the v2.0 progress report. This candidate is not an installed Windows application.


## M2/M5 v3.13 Unicode target conflict parity (candidate)

The preview and read-only preflight now enforce the same conservative NFC +
case-insensitive Windows target-collision policy as Excel/CSV Mapping. Six
additional C# regression tests cover duplicate names, unchanged occupants and
separate directories. The C# tests have **not been executed** in this Linux
environment (no .NET 10 SDK). No execution or recovery writes are enabled.
See `docs/work-tracking/m5-v3.13-unicode-target-parity.md`.
