# M4 Table Mapping extended candidate v1.3 — 2026-10-31

**Status: candidate; acceptance: NONE.** Built by extending the complete v1.2 ZIP. No file rename, copy or move executor has been introduced.

## Implemented in source

- `SafeXlsxMappingReport` exports minimal OOXML workbooks with all report values as inline strings (`t=inlineStr`), so CSV formula-injection concerns do not become executable XLSX formulas. Existing export files are never overwritten; cancellation/format errors delete only the report created by this operation.
- Workbook sheet catalog lists XLSX/XLSM sheets using bounded read-only OOXML. Desktop uses browse → choose sheet → import instead of requiring users to type sheet names blindly.
- `ManualTableMappingService` accepts an explicit source-row → Workspace-relative file path correction. Refuses traversal, symlinks, missing or nonunique paths, and re-evaluates duplicate assignments and duplicate filenames.
- `TableMetadataTemplateService` supports `{Table.Column}`, `{File.Stem}`, `{File.ModifiedUtc:yyyyMMdd}` and normalized image/audio/video/document metadata fields, with `|` fallback, per-row diagnostics, privacy-default GPS prohibition, and format-aware dates. Uses the existing preview validator for final filename checks. Does not execute external code, spreadsheets or rename.
- Mapping tab contains manual correction inputs, template preview and separate CSV/XLSX report export.
- Added `M4ExtendedMappingTests.cs` with tests for Excel export package/formula safety, existing-file protection, manual matching collision/traversal, table substitution, metadata fallback and GPS refusal. Tests **authored but not executed**.

## Verification and open work

- Python architecture/static gates may run here. Windows `.NET 10` restore/build/test and WPF smoke **cannot be claimed** without a suitable SDK/runner.
- Spreadsheet client compatibility and real metadata provider integration remain unverified.
- `.xls` binary import, advanced style/date number formats, very large workbooks, and full table-field scripting are **not** provided in this candidate.
- M4 preview is bounded by prior M2 10k workspace limit; M5 disk conflict validation and executor still absent.
- M0–M3 formal gates remain pending.

## Windows verification

`pwsh -NoProfile -File ./build/scripts/verify-m4.ps1`

Expected: static checks; previous M0–M3 gates; full .NET build; M4 legacy and extended xUnit tests. Then manually inspect Excel/CSV/metadata flow with a safe disposable folder.
