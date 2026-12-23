# ADR-042 — Read-only interrupted-batch Undo: verified-prefix rehearsal

Status: **Source candidate only — not compiled, not accepted**  
Date: 2026-11-01

## Context

v3.15 checks the complete forward logical rename schedule, and v3.16 checks the
inverse of an **entirely completed** schedule. A real batch may be interrupted
at any step, including after a file is staged to a temporary location. Undoing
the entire schedule in that situation is wrong: many moves never happened.
The v2 read-only journal replay distinguishes `Pending`, `IntentRecorded`,
`Started`, `Applied`, `Verified`, and `Failed` logical step evidence, but this
evidence is neither an OS file-handle lock nor proof of the current filesystem.

## Decision

Add `ReadOnlyInterruptedUndoRehearsalService` in `SmartRename.Filesystem` and
`InterruptedUndoRehearsalResult` in `SmartRename.Domain`.

- Require a freshly rebuilt and successful **whole forward schedule** memory rehearsal.
- Require the exact operation identifier, ordered step count, schedule digest,
  and a contiguous prefix of journal steps in `Verified`, followed only by `Pending`.
- Refuse `IntentRecorded`, `Started`, `Applied`, `Failed`, duplicate/out-of-order,
  invalid or missing journal steps, mismatched digests, and terminal `CompletionRecorded`.
- Permit only the report dispositions `PreparedOnly`, `StepVerifiedAwaitingNext`,
  `AllStepsVerifiedNotCompleted`, and `InterruptedNeedsInspection` **when** the
  individual phases meet the verified-prefix condition. This is a diagnostic
  result, not a statement about actual files.
- Simulate the verified forward prefix, then invert only those steps in reverse
  order. For staging, logical stage/finalize actions are reversed with a GUID
  **symbolic** slot (never a physical filename).
- Check no-replacement occupancy, path spelling, file-owner conservation,
  empty symbolic slots and full restoration of the original simulated map.
- Create a distinct operation-bound, schedule-bound, prefix-bound SHA-256 digest.
- Keep all mutation/automatic recovery permission flags **false**. Do not
  register this service in the desktop UI, CLI, or existing execution adapter.

## Security limits / consequences

This does **not** read the trusted hash-chained journal directly. An external
caller may fabricate an `ExecutionEvidenceAssessment`; consequently even a
`IsConsistent=true` result means ONLY that *if* the specified verified prefix
were the exact physical sequence, its inverse would be logically consistent.

The real executor/recovery design must re-read and verify the durable journal
hash chain, bind physical staged names, compare the actual Windows `FILE_ID_INFO`
for every file and occupied destination, handle uncertainty between `Started`
and `Verified`, acquire retained handles and no-replace filesystem operations,
require a user decision, and journal every physical recovery step before writes.
An ambiguous physical status must fail closed with manual inspection.

All test and status labels must distinguish Python reference simulations from
C#/.NET xUnit and actual Windows file operations.
