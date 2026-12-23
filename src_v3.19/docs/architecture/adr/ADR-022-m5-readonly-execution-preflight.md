# ADR-022 — M5 read-only execution preflight (candidate)

**Status:** Candidate, NOT Windows/.NET validated  
**Date:** 2026-10-31  
**Scope:** M5 first slice; NO file writes, NO approval issued

## Problem

M2 and M4 previews only validate in-memory names. They do not prove that real sources still exist, are unchanged, or that real destination paths are free. M5 must not start with `File.Move` or with approval of a mutable client-side `OperationPlan`.

## Decision

1. Introduce `IExecutionPreflightService.InspectAsync(WorkspaceSnapshot, ValidatedPreview)` as a read-only gate, separate from the existing `IOperationPlanner`, `IOperationExecutor` and `IRecoveryService`. Outputs are `ExecutionPreflightResult` and rows. **Nothing returned here authorizes execution.**
2. `IPathObservationReader` isolates filesystem reads and enables deterministic xUnit fixtures. The Windows adapter reads only attributes, length and UTC last-write time, returning `Missing`, `Present` or `Unavailable` explicitly. No file content is opened. Unexpected access errors must block, not be interpreted as nonexistent files.
3. Reject non-absolute or non-normalized source/target paths, snapshot-mismatched IDs, duplicate sources/targets, missing sources, changed size/time, reparse-point sources or ancestors, target occupancy outside the moving batch and rejected preview rows. Do not assume a target is free if inaccessible.
4. Limit this slice to **same-parent file renames**. Cross-folder moves, directory renames and writes remain blocked, not silently omitted from full-release scope.
5. Build a dependency graph for occupied targets of participating source files; detect swaps/other cycles and case-only renames, flagging a future temporary staging requirement. Do not create temporary names or call `File.Move` yet.
6. Do not block the entire preview merely because it also includes unchanged files or folders. Mark identical-path rows as no-ops.
7. Reuse M2-preview validation state but **do not trust it as a filesystem execution authorization**. Actual M5 execution needs new durable journal, file identity/TOCTOU controls, staging strategy, lock/handle checks, opt-in confirmation and crash recovery.

## Acceptance

Static: run `python build/scripts/verify_m5_preflight.py`, all inherited static gates and architecture checks.  
Windows: compile .NET 10 and execute `M5ReadOnlyPreflightTests` along with all existing xUnit suites; perform manual non-mutating preflight smoke on local NTFS volume and SMB network share. Verify no preflight calls alter timestamps or file content.  
Until these tests pass, only label this a source candidate.

## Consequences

- Avoids false safety claims from Preview-only validation.
- Directory and move operations remain explicitly unimplemented until a compatible dependency-aware journal and executor can be built and tested.
- Risk of source replacement with same size and last-write timestamp remains; before any file-write implementation, OS identity and immediate recheck are mandatory.
