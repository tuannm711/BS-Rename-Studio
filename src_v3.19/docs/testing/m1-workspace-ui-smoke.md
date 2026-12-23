# M1 Workspace UI — Windows manual smoke checklist

**Status: NOT EXECUTED.** Requires Windows 11 x64 + .NET 10 SDK, successful restore/build/test, an interactive WPF desktop session, and a disposable test folder. Never test on irreplaceable documents.

1. Launch `dotnet run --project src/SmartRename.Desktop/SmartRename.Desktop.csproj`. Verify all eight tabs, no application startup exception, status read-only label.
2. Create a disposable folder with 150 test files, subfolder and Vietnamese Unicode names. Click **Add folder**, select it, check file index populates; new Workspace appears in dropdown.
3. Check first page 100 and next page 50; **Previous** returns the initial 100. Ensure scroll remains responsive.
4. Enter exact-case substring; choose Filter. Verify count and that `%` and `_` are literal substring characters, not SQL wildcards. Reset filter and reapply.
5. Choose another test folder or drag/drop multiple files; verify new Workspace can be saved. Use **Saved Workspace** selector to reopen the earlier one.
6. Add files to first disposable folder and select Rescan. Confirm updated count; no original file changes.
7. Test Rescan cancellation on a large disposable tree. Old index must remain unchanged on cancellation. Capture logs.
8. Temporarily rename/move the scanned root from Explorer then Rescan. Error should be visible and previous index preserved.
9. Attempt to choose a folder symlink/junction. Scanner should fail closed and not browse the target.
10. Exit/relaunch and reopen a saved Workspace. Verify state, Unicode and counts.
11. Check table keyboard navigation, scrollbar, tab labels and screen-reader name availability. Layout at 100%, 125%, 150% DPI and window minimum size.
12. Verify no Rename/Execute control is enabled in M1. Verify no user source file has changed its bytes, name, timestamps or folder location as a result of scanning.

**Pass criteria:** Script gates + interactive smoke pass, no unexplained exceptions or data loss, test evidence recorded. M0 manual gates remain independently required.
