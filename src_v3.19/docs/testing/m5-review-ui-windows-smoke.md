# M5 v1.9 — Windows review dialog smoke checklist

**Source candidate only.** This checklist has NOT been executed. Use disposable test folders and no important documents. A completed review must never rename a file.

1. Start the app on Windows 11 after successful .NET build/xUnit. Add three disposable files and save a Workspace. Generate Quick Rename preview. Verify "Review proposed changes" becomes enabled only after preview completes.
2. Open review; verify every affected original and proposed absolute path, digest, expiration timestamp and issues are correct. Confirm the DataGrid can scroll and shows long Unicode/Vietnamese names. Verify closing the dialog does NOT append acknowledgement.
3. With an ordinary non-staged batch, the record button must be disabled until the primary checkbox is checked. Record consent and verify a single `ReviewAcknowledged` event in `operations.db` (do not inspect private paths in telemetry). Confirm the original files remain unchanged and the review button is disabled until a new preview.
4. Make a swap operation A↔B or a dependency chain that requires temporary staging. Verify secondary staging checkbox appears and acknowledgement stays disabled until both checkboxes are checked.
5. Induce a real file collision or remove/modify a source after preview. Verify preflight blocks review, displays an issue and disables the confirmation button. Repair it and regenerate preview.
6. Change Quick/Advanced/Builder/Mapping settings after preview. Verify review button immediately disables, and generating a new preview is required. Switching Workspace or rescan also invalidates the old preview.
7. Prepare a review, leave the modal open until its 10-minute expiration, then click record. Verify no recorded success and no renamed file. If the UI checkbox still appears checked, the service must still deny the expired review.
8. With `operations.db` write access denied, verify the journal failure is reported as failure, not success. Confirm originals and targets unchanged.
9. Use keyboard-only navigation including focus in checkbox, DataGrid, Close and Record buttons. Check minimum resolution, high DPI scaling, screen reader labels, dark/light system modes if applicable.
10. Verify `File.Move`, `File.Copy`, `File.Delete` are not reached by any UI action and that all source file contents and names remain byte-for-byte unchanged across the entire checklist.

Record test machine/OS, .NET SDK version, command outputs, failing cases and screenshots before acceptance. The review dialog is **not** an execution permission interface.
