## Candidate checkpoint v3.18 (2026-11-02)

Added read-only Windows File ID/occupancy checkpoint for journal-verified prefixes that
contain ONLY direct renames. Double-observes every original and prospective target,
and all parent directories; rejects changed identities, foreign occupants, reparse
paths, ambiguous journal and all executed physical staging. Advisory digest only,
never permission to mutate. Python reference tests pass; 9 C# cases AUTHORED,
NOT compiled or run. .NET/Windows acceptance and actual Undo remain open.
See ADR-043 and `m5-v3.18-verified-prefix-disk-checkpoint.md`.

## Candidate checkpoint v3.17 (2026-11-01)

Added memory-only verified-prefix interrupted Undo simulator; started/applied/failed/intent steps are blocked and the result has no write authorization. Python tests passed; C# authored but NOT COMPILED or RUN. Still no batch executor or physical recovery. See ADR-042 and `m5-v3.17-interrupted-undo-progress.md`.

## Candidate checkpoint v3.16 (2026-11-01)

Added read-only inverse Undo rehearsal and Python reference tests; nine C# tests authored but not run. **No .NET SDK on execution environment; no Windows acceptance or actual Undo.** Keep real file rename disabled pending verified execution journaling, identity handling, recovery, Windows build/xUnit and WPF smoke. See `m5-v3.16-logical-undo-rehearsal.md`.

> **LATEST v3.15 SOURCE CANDIDATE — NOT WINDOWS BUILT (2026-11-01):** Added `ReadOnlyRenameRehearsalService`: rebuilds logical schedule from preview + preflight, simulates path occupancy and GUID slots (no filesystem access), rejects inconsistent steps and verifies final ownership. Eight xUnit test cases authored, not run. Python reference: 13/13 tests and 894 schedule simulations pass. No batch execution, Undo or recovery enabled. See `m5-v3.15-logical-rehearsal.md`.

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

> **v3.6 SOURCE CANDIDATE — NOT WINDOWS BUILT (2026-11-01):** The Windows verification gate now binds TRX and build evidence to the source SHA-256 captured before build, rechecked after tests and during ZIP packaging. No M0–M5 milestone accepted; no batch execution or Undo/Recovery. See `docs/testing/m5-source-bound-build-evidence-v3.6.md`.

> **M5 v3.5 (2026-11-01):** Evidence archive now fail-closes positive build status when TRX files/steps are missing or contradictory. Includes `global.json` in source fingerprint. Local Python tests only; Windows .NET SDK unavailable, so build/xUnit and WPF acceptance remain open. Batch execution and Undo/Recovery remain unimplemented.

> **M5 v3.4 (2026-11-01):** Added a one-click Windows evidence collection path, .NET 10 SDK prerequisite check, SHA-256 source/build evidence manifest and 7 passing Python packaging tests. **No Windows .NET build/xUnit or WPF runtime tests have run** in this environment; no milestone is accepted. Batch Execution/Undo remain unimplemented and file renaming disabled.

> **LATEST M5 v3.3 SOURCE CANDIDATE (2026-11-01):** File ID read boundary now rejects noncanonical/UNC/ADS/device Windows paths before opening a handle, with source tests and Windows xUnit cases. **NOT built/tested on Windows, no formally accepted milestones, no file mutation.** See ADR-038.

> **LATEST v3.2 (SOURCE ONLY):** Fixed native filename policy drift for trailing spaces before an extension and missing 255-code-unit cap; updated C# regression fixtures and Python parity gate. No .NET build, Windows xUnit or file executor. See ADR-037 and `m5-v3.2-filename-parity-progress.md`.

> **LATEST 2026-11-01 v3.1 (SOURCE CANDIDATE):** Corrected the internal Windows handle-bound rename primitive to reject `CONIN$` and `CONOUT$` device aliases, consistent with Preview and Mapping. Added OS-independent source regression and xUnit tests for DOS-device names and native x64 `FILE_RENAME_INFO` buffer offsets. These have **not** been compiled or run under .NET; rename UI remains disabled. `python build/scripts/verify_v31_native_boundary.py` and `pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1`. See `docs/work-tracking/m5-v3.1-native-boundary-progress.md`.

> **LATEST 2026-11-01 v3.0 build-evidence hardening candidate:** Windows gate now requires explicit, fresh passing UnitTests and ContractTests TRX before reporting build/test PASS; parser selftests run independently on Linux. Still no .NET build/xUnit or WPF smoke evidence, no accepted milestones and no M5 file mutation. See `build-evidence-v3.0-progress.md`.

> **LATEST v2.9:** Added isolated reference-model fault-injection tests (12/12 PASSED on Linux). This is not an executable C# engine and not acceptance. .NET/Windows build and runtime still unverified. See ADR-035 / `m5-fault-injection-v2.9-progress.md`.

> **LATEST v2.8 SOURCE CANDIDATE — NOT BUILT OR ACCEPTED:** Read ADR-034 and `docs/work-tracking/m5-execution-readiness-v2.8-progress.md`. New read-only readiness check combines journal, schedule and current File ID observations. It never authorizes mutation, reserves a temporary name, or enables UI/CLI writes. Windows .NET 10 build/xUnit/WPF gates remain open.

> **LATEST v2.7 SOURCE CANDIDATE — NOT ACCEPTED:** Separate hash-chained staging-intent SQLite journal (header, entries, seal), with fail-closed incomplete/reopened inspection. No file stage reservation, no rename, no Undo/Recovery; Windows build/xUnit still NOT RUN. See ADR-033 and `m5-durable-staging-intent-v2.7-progress.md`.

> **LATEST 2026-10-31 v2.6:** Read-only M5 temporary-name candidates for symbolic slots, not reservations. Source not built on Windows; see ADR-032 / m5-staging-candidates-v2.6-progress.md. Historical status below is older. Formal accepted milestones: NONE.

> **v2.5 READ-ONLY DISK RECONCILIATION SOURCE CANDIDATE — NOT BUILT/ACCEPTED:** Reconciles the verified v2 journal and regenerated schedule with two current file-identity observations, blocks ambiguous staging and reports differences without autorun, Undo or file mutation. ADR-031; `m5-disk-reconciliation-v2.5-progress.md`. Windows .NET 10/xUnit/WPF acceptance remains OPEN.

> **v2.4 SOURCE CANDIDATE — NOT BUILT / NOT ACCEPTED:** Added v2 journal protocol state replay and read-only inspector (ADR-030). Unknown/started/applied/failed steps are not automatically recoverable; tampered/legacy events fail closed. No execution wiring, Undo or recovery. Build/xUnit/WPF Windows pending. See `m5-durable-state-replay-v2.4-progress.md`.

> **v2.3 CANDIDATE — NOT BUILT / NOT ACCEPTED:** Added internal Windows handle-bound no-overwrite single-file rename primitive; not registered for use by UI/CLI and no M5 executor/Undo/recovery. See ADR-029 and `m5-handle-rename-v2.3-progress.md`. Windows .NET 10 and temp fixture tests not run.

> **CURRENT v2.2 SOURCE CANDIDATE — NOT BUILT OR ACCEPTED:** M5 scan-time Windows file identity
> added through a read-only scanner decorator, persisted in existing Workspace JSON,
> with fail-closed audit when the identity is missing or changed. Windows .NET 10 / WPF
> verification is still outstanding. NO file mutation. See ADR-028 and
> `m5-scan-identity-v2.2-progress.md`. Historical summary below has older version references.

> **LATEST SOURCE CANDIDATE v2.1 (2026-10-31):** Windows handle identity observation + read-only audit. No disk writes or execution authorization; Windows build/xUnit still UNVERIFIED. See ADR-027 and `m5-identity-v2.1-progress.md`. No milestone accepted.

> **LATEST SOURCE CANDIDATE v2.0 (2026-10-31):** M5 logical scheduling. A new read-only graph scheduler orders file renames and uses symbolic staging slots. No user-file mutations, build, xUnit or Windows/WPF tests have run. See ADR-026 and `m5-logical-schedule-v2.0-progress.md`. Previous v1.9 review remains acknowledgement-only. No milestone accepted.

> **LATEST SOURCE CANDIDATE v1.9 (2026-10-31): M5 read-only review dialog**. Review command presents the actual source/target rows, issues and short-lived expiration, requiring explicit confirmation (plus staging confirmation when applicable). UI captures the same snapshot as the preview and discards stale results on rule/table changes. It only appends `ReviewAcknowledged` through the v1.8 review service; `ExecutionAuthorized=false`. See ADR-025 and `m5-review-ui-v1.9-progress.md`. **No .NET build/xUnit or WPF run has been performed. No File.Move/Copy/Delete/Undo/Recovery. No milestone accepted.**

> **Newest candidate (2026-10-31): M5 v1.8 read-only plan review and acknowledgement**. See ADR-024 and `m5-review-v1.8-progress.md`. The previous v1.7 journal and v1.6 preflight remain source-only candidates. No .NET build/test or Windows acceptance, no WPF approval UI, no real rename executor, Undo, or Recovery. Review acknowledgement is NOT execute authorization.

# Current work — 2026-10-31

**Formal accepted milestone: NONE.** Windows .NET 10 restore/build/xUnit and interactive WPF validation have not been run.

Current artifact: **M5 durable Operation Journal v1.7 SOURCE CANDIDATE**, built on read-only preflight v1.6 and M4 v1.5. See ADR-023 and `m5-journal-v1.7-progress.md`. SQLite schema was checked in Python, but the actual .NET implementation has not been compiled/tested. Read `m5-preflight-v1.6-progress.md` and ADR-022. v1.6 does not modify files. Inherited M4 formula safety remains unchanged. Read `m4-formula-safety-v1.5-progress.md` and ADR-021. Prior v1.4 safety rules remain in place. Existing M0–M4 Windows build/xUnit/WPF acceptance is still unverified.

- M0: solution, CI and baseline domain models authored; Windows acceptance open.
- M1: Workspace scanner, SQLite and WPF UI authored; Windows acceptance open.
- M2: rules and preview authored; no file mutation executor; advanced polish pending.
- M3: metadata providers, builder, explorer and resolver authored; real ExifTool and Windows validation pending.
- M4: read-only table import/matching, XLSX/CSV export, explicit manual correction, sheet selector, metadata/table template integrated into preview. v1.5 rejects cached Excel formulas by default, requires user opt-in to read cache, checks XLSX archive/row integrity; Windows validation open.
- M5: read-only preflight + separate SQLite append-only journal source authored, but C# uncompiled/unverified. NO execution/approval/Undo/recovery. M6–M7: presets/CLI, Windows integration, performance and release outstanding.

**No real file rename/copy/move/delete executor.** Full merged V1+V2 scope is required before release.
