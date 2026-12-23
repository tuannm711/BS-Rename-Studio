# M0–M4 Windows verification checklist (v1.4)

**Important:** Completion of this document requires output from a real Windows 11 machine. Local static checks do not count as a .NET build.

## Automated gate

Prerequisites: Windows 11 x64, .NET 10 SDK (`dotnet --info`), PowerShell 7 (`pwsh`), Python 3, and access to the NuGet packages declared in `Directory.Packages.props` for first restore.

Open PowerShell 7 in the extracted `Smart-Rename-Studio` directory:

```powershell
pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1
```

The command must exit `0`, and the generated `build/verification/M0-M4/verification-summary.json` must show `dotnetBuildAndTests=PASS`. Keep the *.log files and TRX files as evidence. If it fails, fix the FIRST reported compiler/test error before continuing and rerun the full gate. Never treat `PASS` from a Python-only script as completion.

## Manual WPF acceptance (not automated above)

1. Launch the desktop executable, load Unicode-named files and folders; check cancel/reopen/paged search and advanced rule preview.
2. Import a CSV with accented Vietnamese and keys such as `0001`. Import an XLSX with multiple sheets; select a sheet and verify preview and manual reassignment.
3. Perform a Workspace rescan removing a mapped file; verify the stale row is rejected without the app crashing. Try `COM¹.txt`, `LPT².jpg` as proposed names; verify blocked.
4. Inspect JPEG EXIF, audio/video via real ExifTool/ffprobe, Office/PDF metadata, and GPS consent/revocation. Confirm no private GPS remains after consent is revoked.
5. Export XLSX and CSV reports and open them with desktop Microsoft Excel, verifying leading zeros, Unicode, no evaluated formulas, no overwrite and cancellation behavior.
6. Confirm no application path can rename, move, delete or overwrite source files in this candidate.

Report all steps as pass/fail, with OS/.NET versions, logs/screenshots, and any blocked capability. `.xls` import and full interactive performance remain known feature debt; this is not product-release acceptance.
