# M2 Advanced Rename — Windows interactive smoke checklist

**Status: NOT EXECUTED.** Do not work on irreplaceable files. Requires a disposable folder and a successful .NET 10 restore/build/test run.

1. Open WPF; confirm all 8 tabs and Advanced Rename without exceptions at normal and 150% DPI.
2. Import at least 150 disposable files with names containing accented Vietnamese characters, `.jpg`, `.png` and `.txt` extensions. Verify workspace index pagination (100/50) still works.
3. Add a `Prefix` rule and a `Replace` rule. Change their order and Preview twice. Verify the resulting names and trace order differ when expected.
4. Disable an invalid rule; it should not block the remaining valid rules. Re-enable it and verify a validation warning.
5. Set scope `FilesOnly` and verify folders are skipped. Set `DirectoriesOnly` and verify files are skipped; skipped rules should retain original names.
6. Add condition `File.Extension Equals .jpg` and preview: matching JPGs get the change, PNGs do not. Check explanation text.
7. Add condition `File.SizeBytes GreaterThan 1000` with a small and large file; verify only large file changes. Change numeric field to `File.Name` and ensure rule compilation blocks it.
8. Add condition `Exif.DateTaken Equals 20261031` before metadata providers are implemented; affected previews should block as metadata is missing, never silently skip.
9. Select a row on page 1; confirm rule-by-rule trace. Navigate to page 2; confirm its preview result remains displayed without recalculation. Select a row on page 2 for trace.
10. Edit text in a rule: all previously displayed preview targets should clear. Preview again and verify refreshed results.
11. Duplicate, move and delete a rule; preview reflects current ordering and never retains prior previews.
12. Test a forbidden name (`CON`) or two targets that collide, and verify blocked status, not a filesystem action.
13. Cancel a preview, then verify application responsiveness and that no user file was moved, renamed, copied, deleted or edited.
14. Close/reopen. Verify the existing indexed Workspace loads. Advanced draft rules are currently **not persisted**, and UI must not suggest otherwise.
15. Verify keyboard navigation/screen-reader announcements, no clipped controls, and a readable trace for a long filename. Capture any defects; this step is not automatically passed.

**Pass criterion:** xUnit/Windows gates and manual smoke must pass with captured evidence. All writes to user source files remain forbidden in M2.
