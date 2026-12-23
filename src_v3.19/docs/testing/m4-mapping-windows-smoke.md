# M4 Windows acceptance checklist — NOT EXECUTED

## Automated

- Windows 10/11 + .NET 10 SDK + Python 3 + PowerShell 7:
  `pwsh -NoProfile -File ./build/scripts/verify-m4.ps1`
- Confirm .NET restore, Release build, entire xUnit suite and M4-filtered xUnit pass; archive actual logs.

## Manual workflow

1. Open desktop → create Workspace containing two folders with `IMG_001.jpg` in both. Import CSV with columns `RelativePath,NewName`. Map by relative path; both should match distinct FileItemId.
2. Switch to UniqueFileName mode: matching `IMG_001.jpg` must be **Ambiguous**, never auto-pick one.
3. Import UTF-8 BOM CSV containing Vietnamese text and `0001`; confirm exact preservation, no implicit number conversion. Try semicolon delimiter.
4. Import XLSX with `0000` custom numeric format (stored number 1) and shared/inline string columns; verify display `0001`. Select worksheet by exact name.
5. Import XLSX with a formula lacking cached result, legacy `.xls`, malformed CSV, and invalid worksheet relationship: error visibly, no silent data fabrication.
6. Duplicate row key, duplicate target, missing key, reserved Windows target `CON.txt`, and reparse point: show blocking state.
7. Run Match / Preview and inspect file table target. Changing mapping column/workspace/rescanning must clear stale preview.
8. Export CSV with file name beginning `=HYPERLINK(...)`, `+`, `-`, `@`, whitespace + formula. Confirm Excel opens all as literal text; existing report must never be silently overwritten.
9. Verify zero filesystem rename/copy/move/delete. Save/export concerns only the *new report file*.
10. Exercise large CSV/XLSX, cancellation, screenreader keyboard navigation and high DPI.

## Acceptance status

**UNVERIFIED** until Windows .NET build and tests + manual evidence are recorded. `.xls`, XLSX report and extended formula merging remain scope debt for full combined release.
