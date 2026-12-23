# M5 v2.9 — Crash-window reference model (2026-10-31)

Status: **source candidate / sandbox tests passed; M0–M5 Windows acceptance OPEN**.

## What changed

- New `build/scripts/m5_fault_injection_sandbox.py` with 12 dynamic `unittest`
  cases over disposable file fixtures and a SQLite journal.
- Recorded test logs under `build/verification/M0-M5/v2.9-fault-injection.log`.
- Added ADR-035 and an optional CI reference-model job on Ubuntu.
- No new C# execution capabilities and no Desktop/CLI file-write wiring.

## Observed results

- 12/12 sandbox-only dynamic tests passed on Linux.
- Tests cover swaps, 3-cycles, destination occupancy, symlinks, path escape,
  crash after link and unlink, crash after StepApplied, and journal tampering.
- This is NOT a .NET build result and NOT proof that the Windows execution
  primitive handles the same cases correctly.

## Blockers

- .NET 10 SDK absent in this environment and DNS cannot reach `dot.net`.
- No Windows build/xUnit/WPF runtime verification logs.
- Still no production Batch Execution Engine, name reservation, Undo or Recovery.

## Required next milestone

Run `pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1`
on Windows 11 / .NET 10, upload logs or run configured CI after committing
this repository. Repair build errors before any production file mutation wiring.
