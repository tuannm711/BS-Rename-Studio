# M4 Table Mapping candidate v1.2 — 2026-10-31

**Candidate only — no Windows .NET/WPF acceptance.** Inherits M0–M3 v1.1 unaccepted source.

## Implemented in source

- Domain and Application interfaces for table import, exact matching and safe report export.
- CSV import with UTF-8 BOM, custom separator/encoding, RFC-style quotes/newlines, max rows/columns, SHA-256 digest and preserved original cell text.
- Bounded XLSX/XLSM importer with sheet by name, shared and inline strings, cached formula values, and basic `0000` number format preservation; rejects external sheet targets and unsafe XML structures.
- Exact join by RelativePath, Name+Parent and UniqueFileName; unmatched, ambiguous, duplicate and invalid-target diagnostics; no guessed match.
- Read-only WPF Mapping screen: import settings, choose columns/strategy, map/preview, paginate indexed Workspace read via existing 10k preview boundary, show up to 2000 mapping results, CSV report export.
- CSV reports escape spreadsheet formula injection and never overwrite an existing report. No file rename/copy/move/delete functions are introduced.
- 10 C# xUnit test cases authored (not executed) and M4 static verification/PowerShell/CI gate added.

## Validation

- `python build/scripts/verify_m4_structure.py`: PASS (structure/XML only).
- `python build/scripts/verify_dependencies.py`: PASS (15 projects, 47 references).
- `python build/scripts/test_verify_dependencies.py`: PASS (5 Python tests).
- Previous M2/M3 structure scripts: PASS.
- `.NET 10 dotnet build/test`: **NOT RUN**; SDK unavailable in working environment.
- Windows WPF and real provider binaries: **NOT RUN**.

## Remaining M4 and earlier debt

- `.xls` binary adapter not implemented; import explicitly rejects it.
- XLSX result export, complex formula-to-metadata/Excel variable integration, manual mapping overrides, fuzzy suggestions and a workbook sheet selection dropdown remain.
- Excel display formatting is deliberately limited; date styles, merged cells and complex custom formats are not emulated.
- Filter/virtualization over all mapping rows, streaming XLSX beyond current bounded parsing and processing more than 10k Workspace entries remain.
- M0/M1/M2/M3 Windows build/testing acceptance remains pending. No milestone is declared accepted.
