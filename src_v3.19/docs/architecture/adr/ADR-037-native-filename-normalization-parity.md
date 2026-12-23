# ADR-037 — Keep Windows filename policy aligned across preview, mapping and native boundary

**Date:** 2026-11-01  
**Status:** Proposed — source candidate, Windows/.NET acceptance pending

## Context

The pre-existing Preview and both Excel/CSV mapping paths normalize the basename up to the first dot using `TrimEnd(' ')` before testing reserved Windows device names. The internal native write boundary in v3.1 did not. Thus an input such as `CON .txt` could be accepted by the internal primitive even though Preview and Mapping reject it. Similarly, the native method had no explicit 255-character limit on its filename. This inconsistency is unacceptable even while the primitive is not wired into the application.

## Decision

1. Reject a basename that becomes a reserved Windows device alias after trailing spaces are removed, in *all* validation layers. Native `SafeWindowsFileName` now uses the same conservative trim as Preview and Mapping.
2. Reject file names over 255 UTF-16 code units at the native boundary, matching existing Preview/Mapping policy. Windows filesystems may have different limits; the release will use conservative fail-closed behavior until tested.
3. Add matching cross-layer xUnit test inputs and source-level policy/mutation tests. Keep the internal native primitive unwired from CLI/WPF.
4. The static parity check is **not** evidence that C# builds or Windows normalizes any particular name. The actual native test on Windows and end-to-end validation remain acceptance gates.

## Safety / release consequences

No File.Move, no batch executor, no new source-file mutations, no Undo or Recovery. These changes correct *source-policy drift*, not time-of-check/time-of-use races or unverified Windows behavior. Use `python build/scripts/verify_v32_filename_parity.py` for source-only checks and `pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1` for Windows build/tests. Manual WPF/Win32 smoke is mandatory.

## Sources

- Microsoft: [Naming Files, Paths, and Namespaces](https://learn.microsoft.com/windows/win32/fileio/naming-a-file)
- Go Windows path-handling reference: [filepathlite path_windows.go](https://go.googlesource.com/go/+/10cfbfcbc92423b7bf8c2400be13a6b486502e38/src/internal/filepathlite/path_windows.go)
