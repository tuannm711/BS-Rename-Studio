# M5 v2.4 — Durable execution evidence replay candidate

Date: 2026-10-31. **M0–M5 acceptance remains OPEN.**

## Changes

- `Domain/DurableExecutionReplayModels.cs`: explicit non-authorizing dispositions and per-step evidence phases.
- `Application/ExecutionEvidenceReplay.cs`: versioned, deterministic, fail-closed journal protocol and read-only inspector.
- `Application/Contracts.cs`: `IReadOnlyExecutionStateInspector` contract.
- `UnitTests/M5DurableReplayTests.cs`: ten C# tests covering order, crash-window ambiguity, completion, legacy, restart and SQLite tampering.
- `build/scripts/verify_m5_durable_replay.py`: static policy guard, included in Windows verification script.
- ADR-030 documents crash semantics and release blockers.

## Intentionally not included

- No `IOperationExecutor` implementation or DI registration. No `File.Move`, `SetFileInformationByHandle` or Windows rename call in the replay engine.
- No automatic Undo/Recovery. No assumption that an event proves a filesystem rename actually happened.
- No validated on-disk execution session or guaranteed exactly-once OS operation; reconciliation must be designed and tested separately.

## Verification status

- Python/static checks can be run on Linux.
- .NET restore/build/xUnit **not run**; .NET SDK not available in this environment.
- Windows rename primitive and interactive WPF acceptance **not run**.
- Source candidate only; no milestone accepted.

Next: Windows CI verification and safe independent-disk reconciliation design, then journal-controlled executor with temp-file fixture acceptance (never user data during early tests).
