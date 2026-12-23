# M0 Windows Verification & Exit-Gate Checklist

**Scope:** `SRS-001`, `SRS-002` only. No live rename functionality is expected.

## Prerequisites

- Windows 11 x64, or another supported Windows version selected for testing.
- .NET 10 SDK (`dotnet --list-sdks` includes 10.x), Python 3, internet to restore NuGet packages.
- Local copy of repository unpacked from the newest M0 package, or pushed to a PRIVATE GitHub repository with Actions enabled.

## Automated gate (mandatory)

From the repository root, in PowerShell 7:

```powershell
pwsh -NoProfile -File .\build\scripts\verify-m0.ps1
```

This runs:

1. Python architecture/layer/solution/package checks.
2. Five static-validator self-tests (including deliberately broken fixture cases).
3. `dotnet --info`.
4. `dotnet restore SmartRenameStudio.slnx`.
5. `dotnet build SmartRenameStudio.slnx -c Release --no-restore`.
6. `dotnet test SmartRenameStudio.slnx -c Release --no-build --no-restore --logger trx;LogFilePrefix=M0` (logger argument is passed as one argument by the script).

Evidence is stored in `build/verification/M0/verification-summary.json` and step-specific logs; xUnit TRX results are in test-project `TestResults` folders. **Do not mark M0 PASS if a command failed or was not run.**

## Manual UI shell smoke test (mandatory, separate from automated gate)

Run `dotnet run --project src/SmartRename.Desktop/SmartRename.Desktop.csproj -c Release` on Windows. Verify:

- [ ] App opens a window without unhandled exception.
- [ ] Eight tabs present and can be activated: Quick, Advanced, Metadata Explorer, Metadata Rule Builder, Excel/CSV Mapping, Presets, History/Recovery, Settings.
- [ ] Shell explicitly says M0: no real file mutations supported.
- [ ] App closes normally; no filesystem changes are performed.
- [ ] Basic keyboard Tab / Ctrl+Tab navigation and UI scaling at 125% and 150% do not break the shell.
- [ ] Record Windows version, .NET SDK, date, tester and screenshots (if available).

A GitHub Actions hosted agent is not an interactive desktop, so CI green alone does not complete this UI smoke check.

## Exit decision

M0 may be marked complete only when the automated Windows build/test gate is PASS, the manual WPF smoke checklist is signed off, and issues are resolved or approved as non-blocking. If not, keep `current-work.md` at **M0 in progress**. M1 (`SRS-003`, `SRS-004`) begins only after that gate.

## Privacy and evidence

Logs can contain local path names. Do not publish logs publicly without review; use private CI artifacts or internal storage. The summary JSON intentionally contains no file content.
