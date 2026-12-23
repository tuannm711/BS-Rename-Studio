# Smart Rename Studio — M2 Advanced Rename candidate v0.8

**Date:** 2026-10-31  
**State:** SOURCE AUTHORED / PYTHON STATIC GATES PASS / .NET AND WPF UNVERIFIED / NOT ACCEPTED.

## Baseline and changes

Based on `Smart-Rename-Studio-M2-Candidate-v0.7`; preserves all 15 existing projects and the offline-first, V1+V2 single-release scope.

- **Domain:** Extended `RuleDefinition` with optional `RuleCondition` and `RuleTargetScope`; schema remains v1. Added explicit operators and scopes.
- **Rules:** Compiler validates one condition per rule, numeric comparisons only on `File.SizeBytes`, and includes required metadata condition keys. Evaluator skips nonmatching rules with traces; *missing* metadata in a condition is blocking. Changes are evaluated on original file metadata, not intermediate renamed stem.
- **Desktop:** `AdvancedRuleRow` view state and Advanced Rename tab support add, duplicate, remove, enable/disable, reorder, A/B/C parameters, scope, optional condition and read-only batch preview. Shows per-file trace on selection. Rules are drafts and are not yet persisted.
- **Workspace VM:** Reuses the single preview service for Quick/Advanced. Read-only preview remains available across page changes within one workspace; preview cleared on rule change, quick input change, rescan or workspace switch.
- **Tests authored:** `M2AdvancedRulesTests.cs` — 7 xUnit cases (ordering, conditional extension skip, directory scope, numeric size, missing metadata, compiler rejection, disabled rule) plus old M2 tests. None executed under .NET SDK in this environment.
- **Verification:** Added `verify_m2_advanced_ui.py`, wired into `verify-m2.ps1` and Windows CI, manual smoke checklist and ADR-014.

## Actual checks run in authoring environment

| Command or check | Result | Evidence scope |
|---|---|---|
| `python build/scripts/verify_m2_advanced_ui.py` | PASS | XML well-formed; event handler and marker checks |
| `python build/scripts/verify_m2_structure.py` | PASS | Existing M2 source structure policy |
| `python build/scripts/verify_dependencies.py` | PASS | 15 projects, refs and layer static policy |
| `python build/scripts/test_verify_dependencies.py` | PASS 5/5 | Python verifier tests |
| `python build/scripts/verify_m1_sql_schema.py` | PASS | SQLite schema/rollback tests using Python sqlite3 |
| `python build/scripts/verify_m1_ui.py` | PASS | Existing M1 UI structural checks |
| `.NET 10 restore/build/xUnit` | NOT RUN | SDK absent in authoring container |
| Windows WPF interactive smoke | NOT RUN | Requires Windows with successful build |

**Do not infer that the C# code compiles from the static checks above.** In particular, UI bindings, dependency injection and WPF behavior require manual verification and correction if they fail.

## Remaining M2 risks / work

1. Visual design of the Advanced Rule Editor is an initial functional structure, not a polished Figma-verified UI. Universal fields A/B/C still need per-type controls and contextual field hints.
2. M2 does not support compound AND/OR condition AST, metadata-driven ordering, group counter reset beyond parent or full transformation catalog.
3. Metadata (ExifTool, ffprobe, PDF/Office) is M3; no metadata has been fabricated. Excel/CSV mapping is M4 and remains mandatory for the sole full product release.
4. 10,000-file in-memory candidate preview cap; later scaling/streaming required.
5. Validation doesn't probe real destination existence nor authorize file mutations; M5 transaction/journal/recovery remain mandatory.
6. Preset persistence, CLI/Explorer and installers are not implemented yet.
7. M0/M1/M2 are **NOT accepted** without full Windows .NET build/test and interactive smoke evidence.

## Next required verification

```powershell
pwsh -NoProfile -File .\build\scripts\verify-m2.ps1
```

Then perform `docs/testing/m2-advanced-windows-smoke.md`. Fix resulting real build/runtime errors; only after these gates may formal acceptance be considered. Advance development toward M3 Metadata Core on a separate clearly labeled candidate if the above gate is still pending; do not misrepresent acceptance.
