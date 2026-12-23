# Smart Rename Studio — M2 rules and read-only preview candidate v0.7

**Date:** 2026-10-31  **Status:** CODE AUTHORED / STATIC CHECKS PASS / .NET BUILD AND TEST NOT RUN / NOT ACCEPTED.

## Baseline

Derived from `Smart-Rename-Studio-M1-WorkspaceUI-v0.6`. All 15 projects preserved, no standalone refactor. M0 and M1 Windows build / tests / WPF acceptance remain unverified.

## Authored in v0.7

1. `SmartRename.Rules.RuleCompiler`: schema v1 rule compiler; JSON settings validation; 128-rule maximum; template parser with escaped braces, field references, optional fallback literal or field; declared metadata required-key list; Regex with 200 ms timeout; rejects unknown sort/setting/type/token.
2. `DeterministicPreviewService`: read-only `IPreviewService` and `IPreviewValidationService`; deterministic sort and counter; rule-by-rule traces; original extension preserved by default; manual override of target filename with explicit state.
3. Rule types (code authored): `Replace`, `RegexReplace`, `WildcardReplace`, `Prefix`, `Suffix`, `Insert`, `RemoveRange`, `Case`, `Sequence`, `TemplateName`, `SanitizeFileName`, `SetExtension`.
4. Windows filename validation: invalid chars, reserved names, trailing space/dot, max name length; intra-batch duplicate targets (case-insensitive) and target occupied by unchanged indexed source.
5. `WorkspaceCoordinator.CreatePreviewSnapshotAsync` for saved indexed files; explicit 10,000-item candidate limit. Quick Find & Replace WPF UI connected to read-only Preview button and target-name column; other tabs not falsely presented as working.
6. New xUnit source: `M2RulesPreviewTests.cs` with compile rejection, fallback, Unicode, regex, deterministic counters, collision, reserved names, override, cancellation/no-mutation, repeatable digest cases.
7. `ADR-013`, source structural gate `verify_m2_structure.py`, Windows script `verify-m2.ps1` and updated Windows CI workflow.

## Verification evidence, authoring container

- `python build/scripts/verify_m2_structure.py` — PASS (static markers, not code semantics).
- `python build/scripts/verify_dependencies.py` — PASS (15 projects, allowed references, no direct mutation calls in UI/domain/app).
- `python build/scripts/test_verify_dependencies.py` — PASS, 5/5 Python tests.
- `python build/scripts/verify_m1_ui.py` — PASS (static UI only).
- `python build/scripts/verify_m1_sql_schema.py` — PASS (SQLite SQL syntax/migration cases executed by Python).
- `.NET 10 restore/build/test` — **NOT RUN** (no dotnet CLI installed here).
- Interactive Windows WPF smoke — **NOT RUN**.
- xUnit M2 test outcomes — **UNKNOWN UNTIL WINDOWS BUILD**.

## Known defects / pending work

- Full Advanced Rename editor, conditional rule AST, scopes, metadata sorting, complex group resets and additional transforms are not implemented. M2 incomplete.
- Metadata adapters are M3, so missing required EXIF/Audio/Video/PDF/Office values with no fallback block preview.
- Preview digest does not yet include canonical metadata field values; M3/M5 must implement fingerprint/cache invalidation.
- Actual target-exists filesystem probe, multi-directory path graph handling, safe operation approval and journal are not implemented (M5). `Validation.IsValid` is NOT authorization to execute.
- Preview candidate uses in-memory collection, limit 10k; requirements for 100k+ must be addressed before release.
- Advanced UI and cross-page preview persistence incomplete; current page preview only and reread on request.
- GUI accessibility, localization, DPI, error presentation, cancellation and large-data responsiveness need real tests.

## Next step

On Windows with .NET 10 SDK, Python 3 and PowerShell 7 run `pwsh -NoProfile -File .\build\scripts\verify-m2.ps1`, inspect build outputs and fix actual C# failures. Then run manual workspace + quick rename WPF smoke with a Unicode test fixture. Keep M0/M1/M2 unaccepted pending required gates. Afterward finish M2 Advanced editor / rules and proceed M3 Metadata Core without removing Excel/CSV requirements from the one full V1+V2 release.
