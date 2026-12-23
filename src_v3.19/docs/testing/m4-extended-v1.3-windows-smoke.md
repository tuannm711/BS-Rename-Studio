# M4 v1.3 Windows Acceptance Checklist

Run on Windows 10/11 in a disposable directory with .NET 10 SDK, Python 3, PowerShell 7, ExifTool/ffprobe as available. Never use production source files for first functional tests.

1. `pwsh -NoProfile -File ./build/scripts/verify-m4.ps1` — requires restore/build/xUnit success for ALL modules and `M4ExtendedMappingTests`.
2. Launch WPF desktop; verify no XAML exceptions. Import a test folder and ensure it remains unchanged.
3. CSV: UTF-8 Vietnamese paths, leading-zero IDs, semicolon separators, quoted newlines. Verify exact matching and blocking unmatched rows.
4. XLSX: Choose workbook, pick each sheet in dropdown, re-import and validate correct rows. Test a workbook with unsafe external references; ensure nothing external is fetched or executed.
5. Manual mapping: two identical basenames under different parents; map via exact relative path; verify conflicting manual assignment is rejected. Test `..`, absolute path, reparse points and unknown paths.
6. Table template: `{Table.Code}_{File.Stem}.jpg`, then `{Table.Code}_{Exif.DateTaken:yyyyMMdd|File.ModifiedUtc:yyyyMMdd}.jpg`. Confirm missing tags fall back only if an explicit fallback exists. GPS tokens should be refused.
7. Export CSV/XLSX and open with Microsoft Excel. Verify `=`, `+`, `-`, `@` literal values are not executed as formulas and text `0001` remains text. Try existing target file: exporter must not overwrite it.
8. Cancel export/import in the middle of large test data. Verify existing file content intact; partial newly created report is cleaned up when practical.
9. Verify all source files and folders are unmodified after preview, manual changes and export. Check sizes/hashes before and after.
10. Test 10,000-file preview boundary and >100,000-row source limits. Review UI responsiveness and the explicit refusal message; larger scale is a future milestone.

The implementation is NOT accepted until this checklist and Windows CI are actually executed and recorded.
