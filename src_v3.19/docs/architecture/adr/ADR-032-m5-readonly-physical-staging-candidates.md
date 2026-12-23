# ADR-032 — Read-only physical staging candidate preparation (v2.6)

**Status:** Proposed / source-only, Windows .NET 10 build and xUnit unverified, 2026-10-31.

## Problem

A same-directory rename cycle A↔B cannot be executed without temporarily moving one file out of its current name. M5 v2.0 emits **symbolic slots**, not disk paths; M5 v2.5 recovery therefore correctly flags staging as unknown. Binding a human-readable guess to a slot is unsafe: an attacker or another process may create a file between the time we check the destination and the time we rename.

## Decision

M5 v2.6 adds a **read-only candidate generator**, NOT physical reservation. For every validated `StageInReservedSlot` + `FinalizeReservedSlot` pair, it:

1. Regenerates the entire deterministic logical schedule and rejects mismatches.
2. Requires one complete stage/finalize pairing and matching original scan-time Windows File ID.
3. Checks parent directories for reparse points, rechecks the source identity through a read-only observer and checks candidate filename absence twice.
4. Generates random 128-bit hex names with a fixed `'.srs-stage-'` prefix, with eight bounded retries. Neither token nor candidate supplies any permission.
5. Returns proposed paths and a SHA-256 digest bound to preview and schedule. Any incomplete cycle candidate causes an empty, rejected result.

A candidate is only *observed* as unoccupied, never atomically reserved. Do not infer that it remains free, that a file was staged, or that Undo can use the candidate. This code remains independent from WPF and CLI, and never calls a mutation API.

## Requirements for later Safe Execution (not implemented)

- After actual Windows build/xUnit/temporary-folder crash testing, generate or revalidate an unpredictable temp name **inside the execution transaction**, using no-overwrite handle-based rename. If occupied, select another name; do not delete or overwrite an existing item.
- Journal durable per-step **physical temp path + source File ID + volume + step/slot IDs BEFORE mutation**, and record the observed File ID and result AFTER mutation. Each write must have an unambiguous event protocol and crash boundary.
- Do not treat a hash, preview approval, candidate observation or recorded success as sufficient authority to execute or recover. Reconcile with current file identities and require manual review if state is ambiguous.
- Validate ADS/reserved names, directory chains, privilege/ACL and permissions while the executor holds necessary Windows handles.
- No recovery or automatic resume without explicit authorization and fully verified state, particularly after partial rename of cycles.

## Testing

- Source boundary: `python build/scripts/verify_m5_physical_staging_candidates.py`.
- C# tests: `M5PhysicalStagingCandidatesTests` (pending Windows .NET SDK).
- Windows gate: `pwsh -NoProfile -File .\\build\\scripts\\verify-current-windows.ps1`.
- Additional manual Windows tests needed for SMB/network volumes, FAT/exFAT/NTFS, race/collision, case-only rename, reparse, crashes and identity changes.

**No production filesystem mutation is enabled.**
