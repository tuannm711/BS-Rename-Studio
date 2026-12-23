# ADR-018 — M4 CSV/XLSX exact table mapping (candidate)

- Date: 2026-10-31
- Status: PROVISIONAL — uncompiled Windows candidate; M0–M3 gates unresolved.

## Context

The full V1+V2 release requires precise mapping of imported Excel/CSV rows to Workspace files. Matching only by filename is unsafe when folders contain identically named files. Import must preserve formatted identifiers and prevent formula injection.

## Decisions

1. Application contracts `ITableImportService`, `ITableMappingService`, and `ITableReportExportService` separate table I/O from the desktop. Domain records remain immutable.
2. `SmartRename.Mapping` contains a bounded RFC-4180-style CSV importer and a read-only XML/ZIP XLSX/XLSM importer. OOXML values are read from shared strings, inline strings or cached results; no macros, external targets or formulas are evaluated. Source digest is SHA-256.
3. Numeric Excel values formatted with a simple zero-only number format (e.g. `0000`) are displayed with leading zeros. Complex Excel formatting, dates and arbitrary formulas are **not** guaranteed to match Excel's Display Text. Caller must inspect imported values.
4. Supported exact join modes: normalized relative path; name plus parent; globally unique name. Ambiguous match, duplicate source key, multiple rows mapping one file and duplicate target in the same parent directory are blocking.
5. A mapping result is advisory preview data only; no file mutation is enabled. Workspace preview is recomputed with the existing `IPreviewValidationService` for matched target names.
6. CSV export creates a new report (no overwrite) and quotes/prefixes spreadsheet-formula-like values. Avoid emitting dangerous untrusted text as formulas.
7. Windows composition root may reference Mapping adapter. `verify_dependencies.py` is updated to encode this sole adapter composition exception.

## Explicit deferred work / gaps

- Legacy binary `.xls` requires a dedicated well-reviewed reader. Import fails explicitly; it never guesses.
- XLSX report generation, rich formula-to-metadata mapping, sheet dropdown, interactive manual row reassignment, arbitrary number/date format emulation and high-volume streaming remain unfinished.
- Excel worksheet selection is supplied by exact name; there is no sheet catalog UI yet.
- .NET runtime/Windows WPF tests are pending. Automated Python checks are structural only.
- M5 is responsible for filesystem preflight, destination collisions against live disk and atomic rename/recovery. M4 never authorizes an operation.
