# ADR-034 — M5 v2.8 Read-only Execution Readiness Inspection

**Status:** Accepted as design decision, implementation remains SOURCE CANDIDATE; Windows/.NET acceptance outstanding.

## Context

v2.7 sealed journal evidence proves only that a candidate staging-name proposal was recorded. It does not prove that the proposal still matches the current snapshot/schedule, that file identities remain unchanged, or that the proposed temporary names remain unoccupied. Directly handing sealed intents to a file-mutation primitive would be unsafe.

## Decision

Introduce `IReadOnlyExecutionReadinessService` in Application and an adapter in Filesystem that combines: current workspace/preview/preflight, regenerated logical schedule, deterministic staging digest, exact sealed journal entries, refreshed identity audit, two fresh checks of each proposed temporary destination, and a final source identity observation.

Every inconsistency fails closed with a stable error code. Even a successful report has `CanExecuteFileMutation=false`, `HasReservedPhysicalNames=false`, and `CanAutomaticallyRecover=false`. The service does not append journal events, create files, reserve names, invoke Win32 mutation, or wire to UI/CLI.

Readiness reports are temporary diagnostic evidence, not execution authority. The future executor must acquire and retain live handles and perform atomic no-replace operations while journaling each step. Source-file, parent and target races remain possible after this read-only check. No automated recovery is permitted based solely on this report.

## Limitations

- v2.8 checks batches **with at least one symbolic staging slot**; all-direct batches are a separate follow-up protocol.
- The low-level `WindowsHandleBoundRenamePrimitive` is still unwired.
- No `.NET` build, xUnit, Windows API runtime, WPF, crash injection or Explorer behavior is verified in this environment.
- The journal SHA chain detects accidental corruption, not a malicious database writer.

## Verification

Run `python build/scripts/verify_m5_execution_readiness.py` for source checks. On Windows with .NET 10 SDK and Python 3 run `pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1`, plus manual WPF and controlled temporary directory tests. Never mark M5 accepted on static checks alone.
