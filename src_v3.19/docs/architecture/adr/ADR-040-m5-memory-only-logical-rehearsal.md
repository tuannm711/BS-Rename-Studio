# ADR-040: M5 memory-only logical rename rehearsal

**Status:** Proposed (2026-11-01); not accepted until .NET build/Windows tests pass.

## Context

M5 has a read-only logical schedule, an internal unwired handle-bound rename primitive and read-only journal/identity evidence, but does not have a tested, crash-safe production executor. Simulating a schedule provides another opportunity to detect graph errors without changing physical files.

## Decision

Provide an isolated `ReadOnlyRenameRehearsalService` in the Filesystem module and immutable report types in Domain. The service recomputes and compares the schedule from original inputs, then applies every step to an in-memory Windows-case-insensitive occupancy map and GUID-only staging slots. Each step enforces no-overwrite and preserves the total file count. The end state must exactly match all preview destinations, including case-only spelling.

The report exposes `CanExecuteFileMutation = false`, `HasReservedPhysicalNames = false`, and `CanAutomaticallyRecover = false`. The service must not access the filesystem, journal or UI/CLI execution surface. No DI registration is added.

## Alternatives rejected

- Wiring native rename before Windows build and crash-recovery validation: unsafe and out of scope for a source candidate.
- Calling memory-only rehearsal an approved plan: produces a false TOCTOU-safety guarantee.
- Relying solely on schedule digest: cannot catch a forged digest plus forged step list; rebuild and full step equality are required.

## Consequences / verification

Adds 8 authored C# xUnit cases, an independently runnable Python graph reference model (13 tests, 894 schedule examples), and CI checks. Neither Python nor source assertions prove C# compilation; Windows .NET 10 build, xUnit, real Win32 file identities, journaled physical staging, Undo and recovery remain release blockers.
