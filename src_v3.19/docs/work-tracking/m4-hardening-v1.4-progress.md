# M4 safety hardening v1.4 — source candidate

**Date:** 2026-10-31. **Acceptance: NO.** This continues the cumulative M0–M4 source from v1.3.

## Changed source

- `ManualTableMappingService.cs`: re-check all inherited Matched FileItemIds against current Workspace before grouping targets, rejecting stale IDs and reparse points with blocking errors and no assignment.
- `ManualTableMappingService.cs`, `ExactTableMappingService.cs`: reject Win32 superscript reserved COM/LPT device names.
- `M4SafetyHardeningTests.cs`: authored regression tests for four scenarios (with parameterized names); .NET/xUnit not run.
- `verify-current-windows.ps1` and GitHub Actions: one end-to-end Windows build/test gate, explicit JSON/log/TRX evidence.
- Added ADR-020 and manual Windows smoke checklist.

## Performed here

- Validated all existing project, XML/XAML, SQLite, M1–M4 and supplemental v1.4 Python gates: successful.
- No .NET SDK, PowerShell 7 or interactive Windows desktop are available in the current environment. Build/test status is **NOT RUN** (not PASS).
- `verify_m4_v14_safety.py` uses source presence/ordering assertions only, not actual C# execution.

## Still required before M5 execution work

- Run `pwsh -NoProfile -File .\\build\\scripts\\verify-current-windows.ps1` on Windows 11 and inspect reports.
- Fix the actual reported compiler/test failures (if any); do not assume there are none.
- Verify WPF UI, real metadata tools, XLSX/CSV interoperability, cancellation and privacy with test data.
- Do not enable real file operations until an authorized operation plan, collision checks, durable journal and recovery have been implemented and tested.
