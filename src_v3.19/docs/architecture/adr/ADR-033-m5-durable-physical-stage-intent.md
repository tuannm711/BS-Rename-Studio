# ADR-033 — Durable physical-stage intent evidence (v2.7)

**Status:** Proposed; source-only, not .NET/Windows build verified (2026-10-31).

## Context

ADR-032 prepares *read-only* candidate names for symbolic staging slots, but their absence is only momentary. A crash-safe execution system will need to know the exact proposed stage path and original source identity before each attempted mutation. Appending an event to the normal execution-v2 journal would break the existing replay protocol, and would incorrectly risk treating a preparation event as execution evidence.

## Decision

- A new `IDurableStagingIntentService` records a **separate journal with a fresh GUID**, never the actual execution operation ID. No component is registered to the GUI/CLI.
- Header `PhysicalStageIntentOpened` binds preview digest, schedule digest, staging candidate digest and count. Follow with one `PhysicalStageCandidateRecorded` event per canonical candidate (slot GUID, file GUID, full original/temporary paths, scanned File ID, logical step numbers). End with `PhysicalStageIntentSealed`.
- Every append passes through the existing SQLite `OperationEvents` + `OperationHeads` append transaction and hash chain (WAL and synchronous=FULL). Journal integrity is inspected before showing any record.
- A missing final seal is `Incomplete`; malformed header, duplicated paths/slots, mismatched digest or premature seal is `Invalid`. Only a complete digest-matching journal is `Sealed`.
- `Sealed` means **durable intent evidence ONLY**. It is NEVER permission to rename or recover, and DOES NOT reserve any physical path. End-user file mutation stays disconnected.
- Staging candidate SHA-256 format is now held in `PhysicalStagingCandidateDigest` in Domain, shared with both read-only preparation and journal validation.

## Privacy and threat boundary

The operation journal stores **absolute paths in plaintext** under the user's local app data. Do not copy full JSON payloads into logs, telemetry or error reports. Protect and limit access to the SQLite database using the operating system's user-profile ACL. SHA-256 hash-chaining detects accidental corruption; it is not an authentication signature against an attacker who can rewrite the database.

## Important gaps

- The service is not an executor and never calls `File.Move`, `SetFileInformationByHandle` or `CreateFile` to reserve a stage name.
- Verify/read are two journal queries; a concurrent update could make an observation stale. No automatic action follows from inspection.
- Asynchronous journal append can be interrupted between transactions. This produces an incomplete, non-actionable journal, not a partial file rename.
- The eventual Windows executor must use fresh handle-based identity checks and an atomic no-overwrite operation at execution time, retry on conflicts, verify the resulting File ID, and journal outcomes with crash-injection testing.
- The entire codebase still requires real `.NET 10 restore/build/test` and interactive WPF/Win32 verification before any milestone is accepted.

## Tests and gates

- `python build/scripts/verify_m5_durable_staging_intent.py`: source-boundary checks only.
- `M5DurableStagingIntentTests`: 8 xUnit tests authored for actual SQLite persistence/restart/incomplete/rejection (not run here).
- `pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1` is the required Windows build/test gate.

**Do not wire the intent service into UI/CLI or activate file mutations.**
