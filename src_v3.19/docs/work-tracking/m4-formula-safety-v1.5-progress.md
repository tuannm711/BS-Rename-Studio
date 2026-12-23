# M4 v1.5 — Excel formula trust and OOXML integrity

**Date:** 2026-10-31  
**Based on:** v1.4 source candidate  
**Milestone acceptance:** NOT ACCEPTED. No .NET SDK/Windows WPF available in authoring environment.

## Implemented in candidate source

- A read-only, default-deny policy for Excel cells with formulas; optional explicit cached-formula import setting in WPF. Trust-policy changes invalidate the previous import and preview.
- ZIP/XML preflight for part duplication, path traversal, cumulative uncompressed XML length, archive entry count.
- Worksheet row sequence and cell coordinate checks; rejects duplicate cell addresses and out-of-row coordinates.
- New C# xUnit cases: denied formula-by-default, explicit cached-value opt-in, missing cache, duplicate/invalid cells/rows, duplicate OOXML parts.
- New v1.5 static source check; included in the Windows gate; old v1.4 and earlier checks retained.

## Open

- No build/xUnit or WPF smoke was run, and no acceptance claims can be made for these C# changes.
- Importing older `.xls` and large-table streaming is still incomplete.
- Spreadsheet numeric/date display formatting is not fully matched to Excel; user should validate previews before M5.
- Cached formula values can be stale. M5 must not trust mappings without disk snapshot and collision verification.
- M5 safe executor, durable journal and undo are not implemented.

## Verification

Run the static suite then execute the full Windows gate:

```powershell
python build/scripts/verify_m4_formula_safety.py
pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1
```

Full release remains V1 + V2 merged. This source-only candidate is not a releasable desktop executable.
