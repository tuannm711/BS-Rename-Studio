# ADR-031 — Read-only disk reconciliation after a suspected interrupted rename (v2.5)

Status: **PROVISIONAL SOURCE CANDIDATE / NOT ACCEPTED**, 2026-10-31.

## Context

`ExecutionEvidenceReplay` v2.4 verifies a journal protocol state, but even a complete `StepVerified` chain cannot establish the current on-disk identity. An OS rename may have completed before a journal write, a target might have been replaced later, or a staging slot may never have been materialized. SQLite transactions and Windows rename metadata are not one atomic transaction.

## Decision

Provide `IReadOnlyDiskReconciliationService` and an implementation in `SmartRename.Filesystem` that:

1. Reads the **verified journal** through `IReadOnlyExecutionStateInspector`. Rejects invalid, unsupported, missing and mismatched journal evidence **before any disk observations**.
2. Reconstructs the exact logical schedule from the persisted original Workspace, preview and original preflight and compares steps, counts and SHA-256 schedule digest. It does not re-run preflight on a post-crash disk and mislabel expected changes as a fresh error.
3. Uses the scanned **Windows volume + 128-bit File ID** as an identity baseline, checks each relevant path via `IWindowsFileIdentityReader` twice, and rejects unsafe ancestor reparse points. It does not use filename equality as proof of identity.
4. Reports that a given identity is present at its original path, target path, both, neither, or that observations are unavailable/conflicting. A target match does not prove **when, why, or by whom** it was moved.
5. Treats case-only renames and **every symbolic staging step** as unresolvable without an actual, journal-bound physical staging path. Never guesses a temporary pathname.
6. Returns `CanAutomaticallyResume = false`, `CanAutomaticallyUndo = false`, `CanExecuteFileMutation = false` in **every** outcome.

No service registration for automatic execution, automatic rollback or auto-recovery is added. UI and CLI still cannot rename user files.

## Limitations and non-claims

- Each `ObserveAsync` closes its handle; the complete inspection does not retain a lock. Two matching reads narrow but **do not eliminate** TOCTOU races.
- A new file reusing a file ID after deletion, a compromised journal, unsafe/network filesystem semantics, cross-volume files and hardlinks are not automatically resolved.
- In a rename chain, the original source path can subsequently contain another file's identity; the report must show **observed identity**, not infer a historical execution path.
- The original Workspace/schedule must be available and trustworthy; a journal digest alone cannot recreate exact source-to-destination bindings.
- The scanned file's size/time may have changed legitimately, so mismatches are warnings rather than permission to overwrite.
- Staging requires a future bounded reservation protocol that persists the exact physical temp path and identity before mutation.

## Next gate

Run `python build/scripts/verify_m5_disk_reconciliation.py` (source checks only). On Windows run `pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1` and the actual xUnit tests with real, disposable NTFS files. Verify open-handle race behavior and parent-reparse changes before considering any executor. No milestone is accepted without these results.
