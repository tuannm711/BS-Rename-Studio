# ADR-026 — Deterministic read-only rename scheduling (v2.0)

**Status:** SOURCE CANDIDATE, not Windows compiled or accepted. 2026-10-31.

## Problem

M5 preflight (v1.6) identifies target dependencies, case-only renames and cycles; review UI (v1.9) displays intent and stores acknowledgement. Neither gives a stable ordering suitable for a future no-overwrite rename executor. A naive loop can overwrite occupied destinations or fail when renaming `A→B`, `B→C`, or exchanging `A↔B`.

## Decision

1. Introduce `IReadOnlyRenameScheduleService` and `ReadOnlyRenameScheduleService` as a **purely logical, non-mutating** transformation from *the exact WorkspaceSnapshot, ValidatedPreview and ExecutionPreflightResult* into an ordered schedule.
2. Recompute the canonical preview digest; check workspace, preview and preflight content, all IDs, path pairs, item flags, duplicate sources/targets, changed-file dependencies and unchanged occupants. Reject any blocked/invalid inputs or unsupported directory/move operations. Maximum reviewed batch remains 10,000 files.
3. Process every available target before a blocked target (e.g., `B→C` before `A→B`). If no target is free, find a **cycle member** by following target occupants, and move only that member into an **abstract temporary slot**. A case-only rename requires a slot. Every selected staging pivot must already be marked by preflight.
4. `TemporarySlotId` is an opaque GUID; **no temporary file path is generated, reserved, created or deleted**. A future Windows executor must choose a collision-free physical location using robust Windows APIs, hold/revalidate file identities under handles, disallow overwrite and journal each actual rename before/after mutation.
5. Schedule steps are limited to `2 × active files`; all steps have a deterministic order and a versioned SHA-256 consistency digest. This digest is **not a MAC, OS identity proof, approval, or execution authorization**.
6. The existing `ApprovedOperationPlan` remains an unsafe transport record and must never be accepted by an executor without a new, non-constructible authorization path and OS-level verification. Review acknowledgement does not change this.

## Deliberate limitations

- Same-directory file rename only; no directory rename, cross-folder move/copy, reparse point operations or data writes.
- Logical occupancy uses Windows case-insensitive comparisons; per-directory case-sensitive behavior requires a separate future strategy and Windows test corpus.
- The preflight observations are inherently stale; schedule is not a filesystem reservation. It MUST NOT be connected to `File.Move`, WPF execute action or real operator authorization without Windows acceptance, safe destination creation and crash reconciliation.
- No automated rollback, Undo, recovery or CLI mutation. The full V1+V2 release retains these requirements.

## Acceptance and tests

- Source policy: `python build/scripts/verify_m5_readonly_schedule.py` plus all prior M0–M5 Python checks.
- Run Windows `.NET 10` solution restore/build/xUnit. M5 schedule tests cover chains, swaps, cycles, case-only, stationary occupants, duplicate targets, stale preview digests, mismatched dependencies and undeclared temporary staging.
- Manual smoke must include NTFS case-only behavior, fail-closed target occupancy and preflight stale observations. Do **not** enable user-file mutation based on this milestone.
