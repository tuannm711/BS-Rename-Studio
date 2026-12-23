# M5 v1.7 — Durable operation journal source candidate

**Date:** 2026-10-31  
**Status:** CODE AUTHORED / SQL SCHEMA CHECKED — .NET 10 build and xUnit NOT RUN; WPF NOT RUN; no milestone accepted.

## Implemented in candidate

- `OperationJournalEvent` / `OperationJournalIntegrity` domain transport records, separate read-only `IOperationJournalReader` application contract.
- `SqliteOperationJournal`, backing `IOperationJournal` and reader, with separate local-only `operations.db` schema 1. Does not edit user-selected files.
- Append-only event sequence inside SQLite transactions; WAL + synchronous FULL, distinct operation ID, strict JSON-object event payload <= 64 KiB, allowlisted event types.
- SHA-256 chain and independent transactional `OperationHeads` record to detect accidental corruption, sequence gaps and truncated tail if head is intact. NOT cryptographic authentication/tamper-proof evidence.
- `VerifyAsync`, `ReadEventsAsync`, `ListOperationIdsAsync` for inspection after process restart. Fail closed on detected chain violations.
- xUnit test sources for persistence/reopen, concurrency, invalid payload, tamper, tail deletion, cancellation and newer schema version.
- SQLite schema exercised by `build/scripts/verify_m5_journal.py`, integrated into Windows verification gate.

## Not implemented / not accepted

- No end-to-end `dotnet restore/build/test` in this authoring environment: .NET SDK unavailable and external install URL cannot resolve.
- No append/replay xUnit result, Windows fs/SQLite durability crash simulation, UI or real ExifTool verification.
- No trusted approval service, file OS identity locking, safe target reservation, executor, Undo, Recovery or writable UI controls.
- No guarantee that journal alone can detect a malicious replacement of the whole DB or infer what occurred between an OS rename and journal append. Current full-chain validation on every append will also need performance work before large batches.

## Next actions

1. On Windows 11 with .NET 10 SDK, run `pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1`; fix any build/xUnit failure and preserve logs.
2. Execute abrupt process termination tests after journal intent and around simulated filesystem steps. Inspect without automatically committing a recovery action.
3. Design and validate single-use approval and verified OS file identity/revalidation before enabling a constrained same-folder executor. Directory rename/move/copy remain in scope for the merged full release but are intentionally blocked at this checkpoint.
