# M5 Windows File Identity v2.1 — source candidate / NOT BUILT

Date: 2026-10-31. Based on v2.0 read-only logical scheduling candidate. All prior milestones remain **unaccepted** until Windows .NET 10 restore/build/xUnit and WPF smoke have passed.

Implemented as source:

- Domain models for Volume Serial + File ID 128-bit and typed observation statuses.
- Windows read-only handle observation using native Win32 APIs and no overwrite/rename rights.
- Read-only identity audit comparing exact preview/schedule, re-running preflight, inspecting parents, source identity and destination occupants, then checking source identity a second time.
- Explicit failures for stale preflight/schedule, reparse parent, non-matching source, newly occupied target, case alias mismatch and mid-audit source changes.
- xUnit test cases using fake OS identity observations, plus a guarded Windows native temp-file test.
- Static gate and Windows CI gate integration.

Deliberately NOT implemented: write-enabled executor, OS identity baseline during workspace scan, handle retention during rename, physical temporary-name reservation, Undo or Recovery. No WPF Execute button. The audit is diagnostic only.

Checks: run the v2.1 static script and full M0-M5 suite; results are recorded separately. Actual C# tests have NOT run in this environment (no .NET SDK/Windows). **No acceptance is claimed.**
