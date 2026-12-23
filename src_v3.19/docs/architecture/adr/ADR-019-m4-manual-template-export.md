# ADR-019 — M4 v1.3 Manual Mapping, Table+Metadata Templates and XLSX Export

Status: PROPOSED — code candidate, no Windows verification.

## Decision

- XLSX reports use minimum OOXML package structure and `inlineStr` cells; no formula elements, macros, external links or embedded code. Existing destination files are protected with `FileMode.CreateNew`. Cancelled partial report cleanup affects only files created by this operation.
- Manual mapping requires source row number plus exact Workspace-relative path. It does not guess among same-basename files, accept directory traversal, select reparse points or suppress blocking duplicate assignments. Mappings are not execution authorizations.
- Table template substitution is declarative and bounded. Resolves a limited set of file metadata keys and `Table.Column` values through normalized Metadata Engine, with optional fallback, per-row error state, and GPS disabled by default. Final proposed names are validated through M2 Preview and are not passed to filesystem execution.
- Sheet names are read from the selected OOXML workbook and displayed in a picker. Workbook macros, formulas and links are never evaluated.

## Tradeoffs

- Legacy binary XLS, advanced Excel formatting and full formula/expression scripting remain open work.
- The table template renderer is separate from the M2 full Rule Compiler for now; before M5, consolidate expression grammar and audit consistency to prevent divergent preview behavior.
- A reported valid preview is not authorization to change files; the M5 executor will need a fresh disk conflict check and explicit approval.
