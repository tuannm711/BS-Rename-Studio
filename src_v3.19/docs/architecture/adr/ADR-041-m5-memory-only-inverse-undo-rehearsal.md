# ADR-041 — Memory-only inverse Undo rehearsal

- **Status:** Candidate; NOT ACCEPTED on Windows
- **Date:** 2026-11-01
- **Scope:** M5 read-only logical verification; NOT actual Undo or crash recovery

## Context

The v3.15 forward rehearsal confirms that a proposed rename schedule maintains its planned file ownership with abstract staging slots. It cannot show whether a COMPLETED batch has a logically reversible schedule, especially for case-only renames and cycles requiring staging.

## Decision

Introduce `ReadOnlyUndoRehearsalService` in `SmartRename.Filesystem` which (1) verifies a supplied forward schedule by regenerating and replaying it; (2) reverses its steps and symbolic slot operations; (3) simulates the inverse against the planned final occupied paths; (4) requires no occupied target replacement, correct symbolic slot ownership, constant file count, and exact restoration of original paths; and (5) binds the inverse steps to the verified forward schedule using a distinct digest domain.

The result type explicitly denies file mutation, automatic Undo, automatic recovery and physical reservation capabilities. The component is not registered as an executor or UI action.

## Safety limitations

- Source evidence is not live disk state. A real operation could be interrupted at ANY step, and its actual filesystem occupancy would differ from the planned final state.
- Symbolic slots are NOT reserved disk paths. A future physical Undo may require a fresh, safely journaled staging decision.
- Windows file identity, native handles, TOCTOU-safe parent directories, journal integrity, and manual recovery consent remain unimplemented or unaccepted as part of an end-to-end executor.
- .NET 10 compilation and xUnit have NOT run in this environment; Python models do not constitute implementation verification.

## Acceptance criteria before production use

Windows .NET 10 restore/build, UnitTests+ContractTests, Win32-specific integration tests, WAL/full-synchronous journal crash injection, parent handle protections, explicit user approval and no-overwrite native renames must all pass. The one-file primitive stays internal and not wired to the application until then.
