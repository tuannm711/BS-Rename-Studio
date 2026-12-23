# ADR-044 — Observe candidate staging paths without claiming execution bindings

Status: **Source candidate, not compiled or Windows-tested**. Date: 2026-11-02.

## Decision

Add `ReadOnlyStagingDiskReconciliationService` as an isolated diagnostic for swap/cycle
schedules containing a symbolic temporary slot. Unlike ADR-043's strict direct-only
checkpoint, this service accepts a sealed `DurableStagingIntentInspection` and a
matching `ReadOnlyPhysicalStagingPlan`. It regenerates the verified journal prefix
using the existing interrupted Undo rehearsal, then substitutes the *candidate*
physical path for each symbolic stage/finalize while computing a hypothetical
occupancy of all sources, destinations and temporary filenames.

It checks the staged file's expected Windows File ID, all other file identities,
scanned size/timestamp, expected vacancies and stable/non-reparse ancestor paths
via TWO independent read-only observations. Every proposal must match its exact
stage/finalize step sequence, source File ID and the sealed candidate digest.
Missing/changed candidates, collisions, unsealed intent, any uncertain journal
phase, foreign occupants or unstable observations fail closed.

## Critical distinction: candidate is not a verified execution path

The v2 execution journal does **not** persist the physical staging path that a
future executor actually used. A `PhysicalStageCandidateRecorded` event is only
an intent to try a name; it does not prove that the name was successfully used.
A positive report means **the proposed candidate hypothesis is consistent with
current observations**; it does NOT mean that execution used that name. Even
matching File IDs can be manipulated externally; observing twice is neither a
lock nor an atomic snapshot and remains vulnerable to TOCTOU/ABA.

The report's `HasVerifiedExecutedStageBinding`, `CanExecuteFileMutation`,
`CanAutomaticallyUndo`, `CanAutomaticallyResume`, `CanAutomaticallyRecover`,
`HasHeldFileLocks` and `IsAtomicDiskSnapshot` remain **false**. This service is
not wired into any mutation path/UI/CLI and does not change the native rename
primitive, journal protocol or user files. ADR-043 remains the more restrictive
checkpoint for direct-only prefixes; it is not superseded.

## Future requirements

A real M5 executor must durably bind the physical staging pathname and observed
File ID to the exact operation, schedule, slot and sequence **before and after**
using the handle-bound rename primitive. It must handle crash windows, trust
boundaries, no-replace filesystem semantics, and recovery after an uncertain
started/applied event. Only then can the product consider automatic recovery,
subject to .NET 10 compile, xUnit, Windows API and fault-injection acceptance.
