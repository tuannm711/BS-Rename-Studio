> **M5 v3.19 SOURCE CANDIDATE — NOT WINDOWS BUILT:** Added a read-only *staging candidate disk reconciliation* for swaps/cycles. A sealed staging intent + verified journal prefix + independent rehearsal are required; physical candidate paths, source/target paths and ancestors are double-observed by Windows File ID. A matching candidate is NOT a verified execution-time stage binding and NEVER authorizes Undo or rename. Ten xUnit cases written but NOT RUN. See ADR-044 / `docs/work-tracking/m5-v3.19-staging-candidate-disk-reconciliation.md`.

> **LATEST v3.18 SOURCE CANDIDATE — NOT WINDOWS BUILT:** Added a read-only verified-prefix physical disk checkpoint for direct-only rename schedules. It obtains hash-checked journal replay through inspector, reconstructs expected occupancy, double-observes all source/target paths and ancestor directories using Windows File IDs, rejects physical staging and inconsistent results. All write/auto-recovery flags false. C# xUnit added but NOT RUN. Read ADR-043 and `docs/work-tracking/m5-v3.18-verified-prefix-disk-checkpoint.md`.

> **LATEST v3.17 SOURCE CANDIDATE — NOT WINDOWS BUILT:** Added the read-only M5 *interrupted* verified-prefix Undo simulator, binding a logical schedule to journal replay phases and reversing only confirmed steps. Uncertain/started/applied/failed steps fail closed, and all file-mutation/recovery flags remain false. Python reference checks pass; C# xUnit authored but NOT RUN. Read ADR-042 / `docs/work-tracking/m5-v3.17-interrupted-undo-progress.md`.

> **LATEST v3.15 SOURCE CANDIDATE — NOT WINDOWS BUILT:** Added a pure in-memory M5 logical schedule rehearsal (chain, swap, cycle, case-only) that validates every simulated occupancy and slot transition and independently rebuilds the schedule. It does not touch the filesystem, journal, UI/CLI or authorize rename/Undo. C# xUnit cases AUTHORED NOT RUN; Python reference model passes. See `docs/work-tracking/m5-v3.15-logical-rehearsal.md`.

> **LATEST SOURCE CANDIDATE v3.12 — NOT WINDOWS BUILT (2026-11-01):** Fixed M4 mapping's Windows target collision comparer to remain case-insensitive and NFC-normalized even when table key matching uses IgnoreCase=false. Added three C# regression tests (NOT RUN), Python source guard and CI. See `docs/work-tracking/m5-v3.12-mapping-target-collision.md`. No rename writes enabled; .NET build/xUnit and Windows acceptance remain open.

> **LATEST CANDIDATE v3.11 — NOT WINDOWS BUILT:** Concurrent Workspace rescans now use a SQLite index fingerprint CAS; stale scans cannot overwrite a newer saved index. See `docs/work-tracking/m5-v3.11-concurrent-index-guard.md`. Windows .NET/xUnit/WPF still NOT RUN; no file mutation is enabled.

> **LATEST SOURCE CANDIDATE v3.10 — NOT WINDOWS BUILT (2026-11-01):** Workspace root settings now invalidate the stored file index atomically on change. Index replacement re-checks root settings inside the SQLite write transaction to reject a stale scan. Added 2 xUnit cases (not run) and SQLite/guard regression checks. No batch executor or Undo. See `docs/work-tracking/m5-v3.10-workspace-root-invalidation.md`.

> **LATEST SOURCE CANDIDATE v3.9 — NOT WINDOWS BUILT (2026-11-01):** Workspace settings and indexed rows now load through a single bounded SQLite read transaction. This prevents hybrid old/new preview snapshots during a concurrent rescan. Three .NET xUnit fixtures authored but NOT run; real SQLite WAL Python concurrency fixture and guard self-tests passed. No batch rename or Undo. Read `docs/work-tracking/m5-v3.9-atomic-index-read.md`.

> **LATEST SOURCE CANDIDATE v3.8 — NOT WINDOWS BUILT (2026-11-01):**
> Read `docs/work-tracking/m5-v3.8-deterministic-workspace-order.md`. Workspace index enumeration,
> page reads, and M2 snapshot now use the same deterministic ordering, including multi-root
> relative-path collisions and supplementary Unicode. Added real SQLite Python checks and
> xUnit cases (not run). No .NET 10 build, Windows WPF test, batch executor or Undo.

> **LATEST SOURCE CANDIDATE v3.7 — NOT WINDOWS BUILT (2026-11-01):** M2 Workspace snapshot identity now includes a SHA-256 content hash of the stored index, instead of relying on a Workspace settings timestamp unaffected by rescans. Added xUnit regressions and Python static mutation gates. No .NET/Windows build, no file-writing executor or Undo. See `docs/work-tracking/m5-v3.7-snapshot-consistency-progress.md`.

> **M5 v3.6:** Do not claim a Windows build/test PASS unless `verification-summary.json` contains the build-time `sourceFingerprintSha256`, both TRX test suites pass, and offline evidence packaging rechecks the same fingerprint. Running Python tests here is not Windows acceptance. No user-file mutation is enabled.

> **LATEST v3.5 EVIDENCE-INTEGRITY SOURCE CANDIDATE (NOT BUILT):** Offline ZIP packaging no longer trusts summary PASS alone; requires recorded successful build steps and independently validates both TRX suites. Source fingerprint covers `global.json` and explicit build inputs and excludes generated outputs. No .NET/Windows build or execution acceptance has occurred. See `docs/testing/m5-evidence-integrity-v3.5.md`.

> **LATEST M5 v3.4 DIAGNOSTIC CANDIDATE — NOT WINDOWS BUILT:** One-click Windows gate and evidence packaging added; 7 Python fixture tests cover path isolation, manifest digests, symlink rejection and failure evidence. Run `Verify-on-Windows.cmd` on Windows with .NET 10 SDK, PowerShell 7 and Python 3. No rename executor/Undo/Recovery is activated. Read `docs/testing/windows-one-click-verification-v3.4.md`.

> **LATEST v3.3 SOURCE CANDIDATE — NOT BUILT:** M5 read-only File ID observer now rejects UNC/device/ADS/noncanonical Windows paths and DOS aliases, matching the local path policy of the still-unwired native primitive. See ADR-038 and `docs/work-tracking/m5-v3.3-identity-path-policy-progress.md`. Windows build/xUnit/WPF remain OPEN; no mutation enabled.

> **LATEST v3.2 SOURCE CANDIDATE — NOT COMPILED:** Native Windows filename policy now trims device-name stems and enforces 255 code-unit cap, matching Preview/Mapping. See ADR-037 and `docs/work-tracking/m5-v3.2-filename-parity-progress.md`. Windows .NET build/xUnit/Win32/WPF gates remain OPEN; native primitive UNWIRED.

> Current source candidate: M5 v3.1 native boundary guard; no .NET/Windows build evidence and no enabled file executor. See docs/work-tracking/m5-v3.1-native-boundary-progress.md.

> **LATEST v3.0 BUILD EVIDENCE CANDIDATE, NOT BUILT:** Windows verification now requires real TRX results for BOTH UnitTests and ContractTests; see `docs/testing/m0-m5-windows-build-evidence-v3.0.md` and `docs/work-tracking/build-evidence-v3.0-progress.md`. No M5 execution or Undo activated. Windows build and xUnit still NOT RUN.

> **LATEST M5 v2.9 SOURCE CANDIDATE — NOT WINDOWS BUILT:** ADR-035 and `docs/work-tracking/m5-fault-injection-v2.9-progress.md` add 12 sandbox-only dynamic fault-injection tests. These are Python reference-model tests, NEVER C# execution approval. No application file mutation is enabled. Windows .NET 10 build/xUnit/WPF gates remain OPEN.

> **LATEST v2.8 SOURCE CANDIDATE — NOT BUILT OR ACCEPTED:** Read ADR-034 and `docs/work-tracking/m5-execution-readiness-v2.8-progress.md`. New read-only readiness check combines journal, schedule and current File ID observations. It never authorizes mutation, reserves a temporary name, or enables UI/CLI writes. Windows .NET 10 build/xUnit/WPF gates remain open.

> **LATEST v2.7 SOURCE CANDIDATE (NOT COMPILED OR ACCEPTED):** Read ADR-033 and `docs/work-tracking/m5-durable-staging-intent-v2.7-progress.md`. Durable staging-intent journal is evidence only, not an executable approval/reservation. Do not wire to GUI, CLI or execute file mutations. .NET Windows build/test gates remain open.

> **LATEST M5 v2.6 SOURCE CANDIDATE (NOT BUILT):** Read-only physical staging NAME CANDIDATES only, never reservations; no write API, WPF or CLI wiring. Read ADR-032 and `docs/work-tracking/m5-staging-candidates-v2.6-progress.md`. Run Python source gate and Windows .NET/xUnit before accepting.

> **M5 v2.5:** The read-only disk reconciler is diagnostic evidence, not execution authority; do not wire `IOperationExecutor` or any UI/CLI mutation. Symbolic staging cannot be recovered without recorded physical staging paths and file identities. Read ADR-031; Windows .NET 10 build/xUnit acceptance is still pending.

> M5 v2.4 contract: Replay is READ-ONLY evidence only. Never use journal phases, hashes, review acknowledgement or completion-recorded to automatically execute, undo or recover files. `.NET build/test` and Windows API acceptance remain pending.

> **LATEST v2.3 SOURCE CANDIDATE — NOT BUILT:** ADR-029 introduces an internal, UNWIRED handle-bound no-overwrite rename primitive for temp-dir Windows tests. It is NOT an execution service, approval, or an activated user-file mutation feature. Run `python build/scripts/verify_m5_handle_primitive.py` and Windows .NET/xUnit gates before any acceptance.

> **LATEST v2.2 (NOT BUILT / ACCEPTED):** Read ADR-028 and `docs/work-tracking/m5-scan-identity-v2.2-progress.md`.
> WindowsWorkspaceComposition wraps SafeFileScanner with WindowsIdentityCapturingScanner; an
> absent scan FileSystemIdentity now FAILS the read-only M5 audit. Prior Workspaces must be
> rescanned. No File.Move, execution authorization, Undo or recovery. Windows build/xUnit/WPF
> gates are still mandatory. Run `python build/scripts/verify_m5_scan_identity.py`.

> **LATEST v2.1 (NOT BUILT):** Read ADR-027 and `docs/work-tracking/m5-identity-v2.1-progress.md`. Windows handle identity audit is read-only, NOT an execute authorization; do not turn on file mutation. Windows .NET 10 and WPF validation remain mandatory. Run `python build/scripts/verify_m5_file_identity.py`.

> **CURRENT v2.0 M5 READ-ONLY LOGICAL SCHEDULER (NOT BUILT).** Read ADR-026 and `docs/work-tracking/m5-logical-schedule-v2.0-progress.md`. The scheduler produces only symbolic stage slots and a deterministic, non-executable ordering. It never creates a real temporary path or authorizes File.Move. Run `python build/scripts/verify_m5_readonly_schedule.py` and Windows build/xUnit before acceptance.

> **CURRENT v1.9 M5 REVIEW UI SOURCE CANDIDATE (NOT BUILT).** Read ADR-025, `docs/work-tracking/m5-review-ui-v1.9-progress.md`, `docs/testing/m5-review-ui-windows-smoke.md` and ADR-024 first. The modal shows a read-only review and can record a single acknowledgement in SQLite. It NEVER authorizes or carries out file mutations. Run `python build/scripts/verify_m5_review_ui.py` and the entire Windows build/xUnit gate before accepting.

> **LATEST CANDIDATE: M5 v1.8 READ-ONLY REVIEW (NOT BUILT).** Read ADR-024 and `docs/work-tracking/m5-review-v1.8-progress.md`. Review acknowledgements are NOT permission to execute; NO File.Move/Copy/Delete is wired. Reuse `ValidatedPreviewDigest` for both M2 and M5. Run `python build/scripts/verify_m5_review.py` and Windows gate before considering acceptance.

> **LATEST SOURCE CANDIDATE: M5 v1.7 DURABLE SQLITE JOURNAL, NOT BUILT.** Read `docs/architecture/adr/ADR-023-m5-durable-journal-before-execution.md` and `docs/work-tracking/m5-journal-v1.7-progress.md`. M5 journal uses `operations.db`; NO user-file writes, approval, Undo or Recovery. Run static gate and .NET Windows build/xUnit before acceptance. Earlier guidance below is historical.

> **LATEST CANDIDATE: M5 v1.6 READ-ONLY PREFLIGHT** — read ADR-022 and `docs/work-tracking/m5-preflight-v1.6-progress.md`. NO file writes, NO approval; M0–M4 are still unaccepted and Windows build/xUnit unverified. Run the M5 static gate and Windows .NET tests before declaring acceptance.

> **LATEST CANDIDATE: M4 v1.5** — read ADR-021 and `docs/work-tracking/m4-formula-safety-v1.5-progress.md` before modifications. Source is NOT build-verified. Excel formulas are denied by default, cached values require explicit UI opt-in, and risky OOXML containers are blocked. No file mutation permitted. Run `verify_m4_formula_safety.py` and the full Windows gate before claiming acceptance. Earlier headers below are historical.

> **CURRENT COPY: M3 v1.1 RAW/RESOLVER CANDIDATE, not .NET build-verified.** Read ADR-017 and `docs/work-tracking/m3-raw-resolver-v1.1-progress.md` before editing. Do not claim Windows or ExifTool runtime success.

> **CURRENT COPY: M3 v1.0 metadata builder and read-only preview CANDIDATE, not compiled or accepted.** M0/M1 Windows gates remain pending. Read ADR-013, `docs/architecture/adr/ADR-014-m2-advanced-conditional-preview.md` and `docs/work-tracking/m2-advanced-v0.8-progress.md`. No file-mutating executor or disk conflict check exists.

# Instructions for coding agents

Read **before any code**:
1. `docs/product/functional-spec-v0.2.md`
2. `docs/product/technical-spec-v0.3.md`
3. `docs/architecture/system-overview.md`
4. `docs/work-tracking/current-work.md`
5. `docs/work-tracking/work-debt.md`

Scope is ONE full release: merged V1+V2. No deferring metadata, Excel/CSV mapping or recovery. The untouched M0 v0.4 source artifact remains separately available. This directory is a PROVISIONAL M3 v1.0 candidate incorporating the unaccepted M0/M1/M2 and M3 v0.9 source. It MUST NOT be marked accepted until Windows build/test and manual WPF smoke gates pass. For earlier milestones see ADR-010 through ADR-013, their progress notes and Windows verification scripts.

Invariants: no overwrite by default; one rule evaluator for preview/execute; metadata read-only; preserve EXIF timezone semantics; strict ambiguous mapping handling and CSV formula-injection protections; durable journal and recovery; no shell execution from names; guard reparse points and paths; privacy by default.

No production stubs that return fake success. Keep `Domain` independent, adapters depend inward, UI doesn't directly touch filesystem. Any contract change needs ADR and tests. Update `current-work.md` and `work-debt.md` honestly. Never claim Windows build succeeded without actual logs.

Acceptance for M0: run `python build/scripts/verify_dependencies.py`, then on Windows `dotnet restore SmartRenameStudio.slnx`, `dotnet build SmartRenameStudio.slnx -c Release --no-restore`, `dotnet test SmartRenameStudio.slnx -c Release --no-build --no-restore`. Report command outputs, not invented results. Do not ACCEPT or MERGE M1 until those gates pass. Draft candidate implementation is unverified. Read ADR-011 and m1-candidate-progress.md.

M0 verification hardening: run `python build/scripts/verify_dependencies.py` and `python build/scripts/test_verify_dependencies.py`. On Windows with Python 3 and .NET 10 SDK run `pwsh -NoProfile -File .\build\scripts\verify-m0.ps1`. Review `docs/testing/m0-windows-verification.md` for the required manual shell check; don't mark M0 complete based on Linux static checks. Read `docs/architecture/adr/ADR-010-m0-sqlite-scope.md` before adjusting M0/M1 scope.


M3 v0.9 note: Source candidate only (Windows/.NET acceptance still pending). Metadata reads are read-only, GPS access must remain opt-in; external tools must not be redistributed without version/license approval. See ADR-015 and `docs/work-tracking/m3-metadata-v0.9-progress.md`.

M3 v1.0: See ADR-016 and `docs/work-tracking/m3-builder-v1.0-progress.md`. Run `python build/scripts/verify_m3_builder.py` for static source validation, and `pwsh -NoProfile -File .\build\scripts\verify-m3.ps1` on Windows for actual .NET build/tests. Manual WPF smoke remains mandatory.

M4 v1.2 source candidate: read ADR-018 and `docs/work-tracking/m4-table-mapping-v1.2-progress.md`. Run `python build/scripts/verify_m4_structure.py` (static) and `pwsh -NoProfile -File .\build\scripts\verify-m4.ps1` on Windows. `.xls` unsupported; CSV/XLSX mapping is preview-only. Never label the version accepted before real build/xUnit/WPF checks.

## M4 v1.3 current working candidate

Read `docs/work-tracking/current-work.md`, ADR-019 and `docs/work-tracking/m4-mapping-v1.3-progress.md`. Run `python build/scripts/verify_m4_extended.py` for structural checks and `pwsh -NoProfile -File .\build\scripts\verify-m4.ps1` for full Windows acceptance. Source tests and static gates do not establish readiness. M4 import/mapping/report functions are read-only and never authorize rename.


## v1.4 safety candidate (2026-10-31)

Read ADR-020 and `docs/work-tracking/m4-hardening-v1.4-progress.md`. The inherited mapping validator now rejects missing/reparse file assignments; Windows superscript device names are blocked. Test on Windows with `pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1` and keep `build/verification/M0-M4/` evidence. This is a source-only candidate. NO .NET build or interactive WPF tests were run here; do not mark any milestone accepted.

## v3.14 delta — Unicode source occupancy

Read `docs/work-tracking/m5-v3.14-unicode-source-alias-progress.md` before modifying Preview/Preflight/Schedule. If the target aliases an indexed source only after NFC normalization (within the same parent), fail closed rather than producing a mistaken dependency graph. Exact-spelling and case-only dependencies continue to work. M5 execution/Undo remain unavailable pending .NET/Windows verification.

## v3.16 candidate checkpoint (2026-11-01)
The M5 `ReadOnlyUndoRehearsalService` is memory-only, not registered or authorized for physical Undo. See `docs/work-tracking/m5-v3.16-logical-undo-rehearsal.md`. Do not promote without .NET 10 Windows compilation, xUnit and actual execution/recovery safety design.
