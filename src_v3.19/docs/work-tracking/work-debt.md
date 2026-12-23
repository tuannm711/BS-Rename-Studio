> **v3.15 OPEN:** In-memory schedule rehearsal is source-only. Run Windows .NET 10 restore/build/xUnit with real TRX and WPF/Win32 smoke tests. It does not validate physical target reservations, handle-bound rename, journaling around mutation, startup reconciliation or Undo. No execution authority.

> v3.12: M4 key matching and Windows-target collision comparison were decoupled; 3 xUnit regressions awaiting Windows. See `m5-v3.12-mapping-target-collision.md`. Build/Windows acceptance and M5 executor/Undo remain open.

> **v3.11 OPEN:** Index CAS source and Python SQLite reference test passed. C# build/xUnit and Windows multi-process rescan smoke remain OPEN. Index fingerprinting is O(N) per scan start/commit; benchmark large indexes before release.

> **LATEST SOURCE CANDIDATE v3.10 — NOT WINDOWS BUILT (2026-11-01):** Workspace root settings now invalidate the stored file index atomically on change. Index replacement re-checks root settings inside the SQLite write transaction to reject a stale scan. Added 2 xUnit cases (not run) and SQLite/guard regression checks. No batch executor or Undo. See `docs/work-tracking/m5-v3.10-workspace-root-invalidation.md`.

> **LATEST SOURCE CANDIDATE v3.9 — NOT WINDOWS BUILT (2026-11-01):** Workspace settings and indexed rows now load through a single bounded SQLite read transaction. This prevents hybrid old/new preview snapshots during a concurrent rescan. Three .NET xUnit fixtures authored but NOT run; real SQLite WAL Python concurrency fixture and guard self-tests passed. No batch rename or Undo. Read `docs/work-tracking/m5-v3.9-atomic-index-read.md`.

> **v3.8 verification pending:** Multi-root and Unicode canonical order changes have only
> passed Python/SQLite checks. C# xUnit must confirm unchanged index order and digest;
> Windows .NET 10 build/WPF validation and all execution/Undo gates remain OPEN.

> **v3.4 still blocking:** Windows 11 machine with .NET 10 SDK, PowerShell 7 and Python 3 must run `Verify-on-Windows.cmd`; inspect `SmartRename_Windows_Verification_Evidence.zip` for build errors and TRX. Source-only package tests do not resolve D-001, D-002, D-007 or any native/WPF runtime risk.

> **M5 v3.3 outstanding (2026-11-01):** Run .NET 10 restore/build and both xUnit suites with verified TRX on Windows; confirm native File ID read on drive root/temp file and reject UNC/device/ADS. Batch executor/Undo/Recovery remain unimplemented, do not enable file mutation.

> **v3.2 release blockers:** Native filename parity is corrected in *source only*. Windows .NET build, xUnit, WPF smoke, real Win32 fixture tests, TOCTOU/parent-handle protections, batch execution and Undo/Recovery remain OPEN. No production mutation can be enabled.

> **v3.0 unresolved gate:** The updated Windows verification workflow has NOT been executed. Collect Windows .NET 10 build logs, both TRX files and manual WPF/File ID evidence before any accepted milestone or file mutation. See `docs/testing/m0-m5-windows-build-evidence-v3.0.md`.

> **v2.9 outstanding gate:** Reference-model fault tests passed, but .NET 10 Windows restore/build/xUnit, real Win32 handle tests, UI smoke, and staged crash-recovery acceptance remain unverified. No user-file mutation authorization.

> M5 v2.8: Windows build/xUnit/real Win32 runtime NOT RUN; readiness is read-only; staged physical mutation, transaction journaling, Undo/Recovery pending. Full merged V1+V2 not releasable.

> **v2.7 OPEN:** Intents are journaled but not physical reservations; testing .NET 10/xUnit on Windows is still blocked. The eventual executor must independently validate file handles and no-overwrite rename, with crash tests and safe recovery.

## M5 v2.6 outstanding

- D-052: Temporary-name candidates are not actual reserved names; no execution-time atomic staging journal, no guarantee a candidate stays free. Future executor must use no-overwrite Windows handle-based rename and persist physical stage intent before mutation.
- D-053: v2.6 source-only tests must be compiled/run with .NET 10 Windows before acceptance; M0–M5 unaccepted.
- D-054: v2.5 recovery still cannot resolve symbolic staging without a durable physical stage path and File ID. Do not auto-recover using candidates or hash/digest.


- [ ] M5 v2.5: Windows .NET 10 build/xUnit/fixture validation of read-only disk reconciliation, including junction, swap, hardlink and race cases; diagnostics are NOT execute/Undo authority.
> **v2.3 outstanding:** Internal handle rename primitive has not been compiled or Windows-tested. Parent directory replacement races, actual journal step state machine, physical staging, batch approval, and Undo/recovery remain unresolved; do not wire primitive into UI/CLI.

> **v2.2 open debt:** Windows/.NET 10 build and xUnit have NOT run; file ID baseline is now
> captured by source code but not runtime verified. Old Workspace indices require rescan;
> unsupported volumes remain read-only. Scanner + audit release handles immediately and
> cannot solve TOCTOU during execution. M5 execution/Undo/recovery are NOT implemented.

> **v2.1 critical open debt:** M0-M5 .NET 10 build/xUnit/WPF verification not run; scanner does not yet record Windows OS identity; audit handles are released and cannot prevent TOCTOU during future mutations; no physical staging, no rename execution, no recovery. Do not mark any milestone accepted.

# Work debt / risks — 2026-10-31

| ID | Risk/debt | Blocking before | Status |
|---|---|---|---|
| D-001 | No .NET 10 SDK in authoring environment; cannot compile .NET/WPF | M0 completion | OPEN — Windows verification script ready |
| D-002 | Real NuGet package restore and Windows CI run not executed | M0 completion | OPEN — Windows workflow ready, no project repository identified |
| D-003 | `ApprovedOperationPlan` transport record is constructible by callers, not an authorization capability | M5 | OPEN — ADR-009 proposed |
| D-004 | Metadata registry/provenance candidate authored; precedence conflict UI and raw inventory not implemented | M3 | PARTIAL — ADR-015/016 |
| D-005 | SQLite migrations/journal not implemented; SRS-003 belongs to M1 per handoff | M1/M5 | OPEN — ADR-010 proposed |
| D-006 | Third-party executable redistribution/licenses require verification | M6/M7 | OPEN |
| D-007 | Unit/contract code uncompiled; E2E/recovery UI/benchmark suites not present | M0/M5/M7 | OPEN — additional M0 tests authored but not run |
| D-008 | Technical spec §J lists SQLite migrations in M0 but §J1/handoff assign them to M1 | Scope clarity | OPEN — ADR-010 proposed; don't silently broaden M0 |
| D-009 | Automated CI cannot prove interactive WPF launch | M0 completion | OPEN — manual smoke checklist provided |
| D-010 | Verify new atomic Workspace+index SQLite transaction against real .NET tests / cancellation | M1 acceptance | CODE AUTHORED, NOT TESTED — ADR-012 |
| D-011 | M1 UI source not WPF compiled or manually tested; UI accessibility and DPI not validated | M1 acceptance | OPEN |
| D-012 | Workspace 200k-entry in-memory scan staging cap; filtering is exact-case substring and offset pagination | M7 performance / M1 UX | OPEN — design limits explicit |

| D-013 | M2 read-only evaluator + first Advanced editor authored but not compiled/tested; metadata sorting, compound conditions, group counters and advanced editor polish outstanding | M2 acceptance | OPEN — ADR-013 |
| D-014 | Preview does not probe actual filesystem target collision or revalidate snapshot and metadata fingerprints; not an execution authorization | M5 | OPEN — ADR-013 |
| D-015 | Preview loads at most 10k indexed files, while M1 staging cap 200k; memory/performance/streaming needs redesign | M7 | OPEN |

| D-016 | M2 v0.8 Advanced editor has basic universal parameter inputs; no complete localization, accessibility, or settings persistence; requires WPF smoke | M2/M6 acceptance | OPEN — ADR-014 |

| D-017 | M3 v1.0 builder/filtered Inspector authored but not compiled or WPF smoke tested | M3 | OPEN — ADR-016 |
| D-018 | Full raw tag inventory, registry-strict Advanced rule validation, optional GPS preview consent policy and metadata-field sorting not implemented | M3/M7 | OPEN |
| D-019 | External metadata binaries, licenses, checksums and test corpus on Windows not validated | M3/M7 | OPEN |

## M3 v1.1 remaining debt (not accepted)

- Complete Windows .NET 10/xUnit/WPF and real ExifTool verification for v1.1.
- Raw inventory limited to first 256 sorted provider tags, and values clipped at 512 characters; build streaming/pagination for exhaustive inventory.
- Add provider precedence selection UI and cross-provider discrepancy detail comparison, without logging private raw values.
- Metadata security hardening: privacy-aware redaction for optional export and cache expiration tests, malformed tag-heavy fixtures, and externally configurable tool paths.

## M4 v1.2 candidate remaining debt (not accepted)

- D-020: .NET 10 build/xUnit and Windows WPF smoke for all M0–M4 still unverified; M4 test cases only authored.
- D-021: Legacy binary XLS import, XLSX export and complex Excel display style/date handling incomplete (ADR-018).
- D-022: Custom Excel field-to-metadata/rule pipeline, manual reassignment, sheet chooser, full 100k+ streaming/pagination not done.
- D-023: M4 batch preview relies on M2 10k-entry cap; live filesystem destination collision/recovery requires M5. No execution capability.
- D-024: Mapping report CSV formula injection protection requires actual Excel/LibreOffice interoperability smoke testing; review alternative quoting policies on relevant spreadsheet clients.

## M4 v1.3 candidate open validation

- D-025: XLSX report OOXML must be opened in Microsoft Excel on Windows; verify no formula is evaluated, preserve Unicode/leading zeros and cancel cleanup.
- D-026: Manual mapping and template preview C# xUnit authored, but have not run; verify integration in WPF with real datasets.
- D-027: Table template is intentionally a limited declarative renderer, not arbitrary script/expression support; expanded formulas and raw metadata conditions remain future work.
- D-028: `.xls` binary import, 100k+ streaming/caching, custom Excel date/number styles and sheet picker keyboard accessibility still need completion before full release.

## M4 v1.4 build/safety checkpoint (NOT accepted)

- D-029: Full `verify-current-windows.ps1` must be run on Windows 11 with .NET 10; capture JSON + logs + TRX, fix build/test failures before M5.
- D-030: v1.4 stale/reparse mapping guards and reserved device-name tests are authored but **C# unexecuted**. Manual CSV/XLSX+WPF smoke remains mandatory.
- D-031: `.xls` import, large-table streaming, external ExifTool corpus, metadata sorting and presets/recovery remain open, as previously documented.

## M4 v1.5 pending acceptance / follow-ups

- Run real .NET 10 build and xUnit `M4FormulaSafetyTests` on Windows, then WPF Excel mapping smoke. Do not treat Python source checks as runtime proof.
- Implement a verified legacy `.xls` reader (separate sandboxed adapter or approved library); keep the current explicit unsupported error meanwhile.
- Validate Excel date/number display conversion and large-table streaming with a real cross-format corpus; establish maximum memory budget.
- Confirm cached-formula opt-in UX and stale-value warnings with user testing before release.

## M5 v1.6 read-only preflight CANDIDATE (NOT accepted)

- D-032: Preflight observations are transient and do not lock handles or verify immutable Windows file IDs. Time-of-check/time-of-use remains unresolved; **never** use this result directly as execution approval.
- D-033: Directory rename, cross-directory Move/Copy, collision-safe staging, transactional journal, approval service and Undo are **not implemented**. Source-only read-only preflight deliberately blocks directory rename and move.
- D-034: C# compilation and xUnit (including M5 tests) still await Windows .NET 10 SDK, interactive WPF smoke, and real filesystem/symlink fixture checks. Python static validation is not runtime acceptance.
- D-035: Preview does not yet expose complete snapshot identity or immutable OS file identity for execution approval. A signed/nonce-bound preflight/preview contract must be designed and revalidated immediately before any write, without trusting user-constructible `ApprovedOperationPlan`.

## M5 v1.7 journal candidate remaining debt (NOT accepted)

- D-036: SQLite journal source and schema tested statically / via Python SQLite; C# `SqliteOperationJournal` xUnit and crash durability are unexecuted pending Windows .NET 10.
- D-037: `OperationHeads` + hash chain detect accidental mismatches, **not malicious tampering**. App requires filesystem-state reconciliation and user review before recovery.
- D-038: Approval protocol, OS file handle/identity locking, target reservation, step state machine, staged multi-file rename and verified Undo are NOT built; UI/file mutation remains disabled.
- D-039: Journal event payloads may contain private paths; avoid logs/telemetry, secure per-user database directory and test path/account ACLs before release.
- D-040: Each append replays the full event chain before inserting (O(n) per append; O(n²) total across a large operation). Before enabling 10k+ file batches, implement checkpointed verification with a well-defined, independently verified resume gate, benchmark concurrent SQLite behavior, and avoid weakening fail-closed safety.

## M5 v1.8 review candidate (NOT accepted)

- D-041: Read-only review service and preview digest binding are source-only; Windows C# runtime/xUnit/WPF gates remain unverified. New review is not displayed in WPF.
- D-042: Review acknowledgement has SHA-256 integrity but no OS file-handle proof or unforgeable execution capability; never use it to authorize File.Move.
- D-043: In-process review state expires and is intentionally lost on restart. Journal append retry ambiguity after an uncertain commit needs event reconciliation for exactly-once evidence guarantees.
- D-044: File-identity-based immediate recheck, reservation of target, explicit no-overwrite executor, crash recovery and verified Undo are mandatory before any user-file mutation.

## M5 v1.9 read-only review dialog — outstanding

- D-045: WPF `OperationReviewWindow` is source-only. Run the complete .NET 10 Windows build and xUnit, then manual accessibility / keyboard / window focus smoke per `docs/testing/m5-review-ui-windows-smoke.md`. Never count XML source checks as visual confirmation.
- D-046: UI preview currently holds the full snapshot in memory to bind review. Establish memory and lifecycle limits on 10k files and test cancel/close/review-expiry under slow storage.
- D-047: Review consent is an acknowledgement in local SQLite, not an execution approval. Runtime filesystem state may change even when dialog is open; the future executor MUST verify Windows file identities under handles immediately before each write and use no-overwrite staging.
- D-048: M2, M3, M4 release debt (.xls, metadata corpus, large streaming, presets/CLI) remains. M5 executor, Undo and recovery still unimplemented.

## M5 v2.0 candidate debt

- D-049: Verify logical scheduling on Windows .NET 10/xUnit; source checks are NOT runtime proof.
- D-050: Bind a future executor to non-forgeable authorization, Windows handle identity, real temp-name reservation and no-overwrite atomicity. Logical slots are not physical files.
- D-051: Add validated crash-safe journal/reconciliation, multi-step cancellation, Undo/recovery and directory/move support before final V1+V2 release.
