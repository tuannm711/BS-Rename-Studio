# ADR-021 — Safe cached-formula policy and OOXML integrity checks

**Status:** Candidate, pending .NET/Windows acceptance  
**Date:** 2026-10-31  
**Scope:** M4 Excel/CSV Mapping, read-only imports

## Context

Before this change, the XLSX importer silently accepted cached results of `<f>` Excel formula cells whenever a `<v>` cache existed. Cached values may be stale, or may have been calculated using external links before the file was received. The application cannot guarantee that the cache corresponds to current input data. XML with duplicate row/cell addresses or duplicated OOXML parts could also lead to ambiguous mappings.

## Decision

1. `TableImportOptions.AllowCachedFormulaValues` defaults to **false**. Every formula cell in the selected worksheet is rejected during import, whether or not it has a cached value. It does **not** execute macros, formulas, or links.
2. The Mapping UI has a clearly labeled, unchecked opt-in for using cached values. Changing it invalidates any imported document and preview and requires reimport. Even with opt-in, formula cells lacking `<v>` are rejected.
3. Selected worksheet cell coordinates must be consistent with increasing row numbers; duplicate cells, duplicate rows and invalid coordinates are rejected.
4. Precheck ZIP OOXML entry count (10,000 max), XML part size (96 MiB each), aggregate uncompressed XML metadata (256 MiB), duplicate `.xml`/`.rels` part names, and unsafe traversal paths. Existing 128 MiB input archive cap remains.
5. These are *fail-closed* read-only validation rules. M5 must revalidate mappings, file identity and destination conflicts at actual execution time; an import is never authorization to modify files.

## Consequences

- Excel formula-heavy workbooks will require `Paste Special > Values` before import, or deliberate cached-value opt-in.
- Opt-in reads the stored `<v>` content **without recalculation**; it is not a guarantee of freshness or correctness.
- Some malformed or unusually large spreadsheets will now be rejected with explicit errors.
- Old `.xls` remains unsupported. Streaming/super-large import, formula cache freshness verification and real Microsoft Excel interoperability tests remain open.

## Verification required

- `python build/scripts/verify_m4_formula_safety.py` validates source and sample XML structure only.
- Run `pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1` on Windows to compile and execute xUnit including `M4FormulaSafetyTests`.
- Manual WPF: default imported workbook with formulas rejects; opt-in can import cached results; toggling setting clears previous mapping; no file operations; preexisting source files remain unchanged.
