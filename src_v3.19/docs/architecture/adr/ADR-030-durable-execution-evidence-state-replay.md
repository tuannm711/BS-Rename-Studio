# ADR-030 — M5 durable execution evidence replay (v2.4)

Status: **source candidate / NOT ACCEPTED** (2026-10-31).

## Decision

Add a **read-only state machine** over existing `OperationEvents` in `operations.db`, without altering the journal schema or authorizing filesystem mutation. The journal reader verifies append-only sequence/hash/head integrity; `ReadOnlyExecutionStateInspector` then applies a **v2 protocol** to classify the last recorded state. The verifier never executes or undoes a rename.

The first event of a v2 execution-evidence stream must be `PlanPrepared` with JSON fields `ProtocolVersion=2`, `ScheduleDigest` (64 uppercase hex characters) and `StepCount` (1..10000). Subsequent step events must provide the same `ProtocolVersion` and `ScheduleDigest`, with a 1-based `StepIndex`. The only allowed step progression is:

`StepIntent -> StepStarted -> StepApplied -> StepVerified`.

`StepFailed` may follow `StepStarted`/`StepApplied` and requires manual inspection. `OperationCompleted` is accepted only when all steps reached `StepVerified`. `OperationInterrupted` requires inspection and terminates further mutation-event replay. `RecoveryInspected` may follow an interrupted/failed operation but it does NOT certify the filesystem; it never enables auto-undo.

A step sequence cannot advance to step N+1 until step N has been verified. Duplicate, out-of-order, malformed, mixed-digest, unknown, or trailing events fail closed with `InvalidJournal`. Legacy review journals (e.g. standalone `ReviewAcknowledged`) return `UnsupportedProtocol`; they are not execution-evidence journals.

## Crash-window interpretation

| Last observed evidence | Read-only classification | Required action |
|---|---|---|
| `PlanPrepared` | Prepared only | No inferred filesystem change |
| `StepIntent` | Intent recorded | Inspect before a new execution attempt |
| `StepStarted` | Unknown whether OS rename took effect | Manual disk identity/path inspection |
| `StepApplied` | OS response may have been recorded, not verified | Inspect source/target identities |
| `StepVerified` | Verification recorded; **not** a durable disk guarantee | Continue only under a future protected executor protocol |
| `OperationCompleted` | Completion recorded in journal | Audit actual disk before trusting a result |
| Bad hashes / unexpected transitions | Invalid | Block; preserve evidence |

The SHA-256 chain detects uncoordinated corruption, **not malicious modification**: it is not a signature or authenticated log. SQLite durability is not an atomic transaction with NTFS metadata. Hardware failures, races with other processes, directory-reparse swaps and shared/network filesystems remain open.

## Safety boundary

This change adds only models, replay logic and an inspector. No new DI registration for `IOperationExecutor`, no user-data writes, no UI/CLI execution command and no automatic recovery. The existing internal Windows rename primitive remains unwired. Future execution must enforce atomic journal + OS mutation sequencing as far as feasible, exclusive identity validation through handles, staging and crash-recovery workflows validated on Windows, before any UI authorization.

## Verification

`python build/scripts/verify_m5_durable_replay.py` is source policy only. `tests/SmartRename.UnitTests/M5DurableReplayTests.cs` covers deterministic transitions, duplicates, wrong digest, interruption, legacy events, SQLite restart and tampering. Those tests require .NET 10 on Windows and have **not been run** in the current environment. Do not mark M5 accepted.
