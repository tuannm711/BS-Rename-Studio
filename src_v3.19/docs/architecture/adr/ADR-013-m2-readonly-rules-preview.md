# ADR-013 — M2 typed rules and read-only preview candidate

**Status:** PROPOSED (2026-10-31). Uncompiled candidate; M0/M1 remain unaccepted.

## Context

The initial release combines the previously planned V1 and V2, including metadata and spreadsheet mapping. The v0.6 M1 candidate stores a read-only index but cannot preview names. M2 adds the *same* deterministically evaluated declarative rule program for both preview and later execution planning; it does not introduce a file-mutating executor.

## Decision

- Implement the rule compiler in `SmartRename.Rules`, consuming `RuleSetDefinition` schema version 1; unsupported/malformed rule/settings/token/sort produce blocking `AppError`, never silent skipping. Disabled rules are ignored. No scripts, shell commands or dynamic .NET evaluation.
- `RuleCompiler` parses template into literal/token/fallback parts with explicit type-sensitive formats. Allow fixed `File.*` tokens and syntactically valid namespaced metadata keys (`Exif.*`, `Audio.*`, `Video.*`, `Pdf.*`, `Office.*`). Runtime metadata providers arrive in M3. A fallback may be another token including format (`{Exif.DateTaken:yyyyMMdd|File.ModifiedUtc:yyyyMMdd}`) or a literal (`{Audio.Artist|'Unknown'}`). Escaped `{{` and `}}` are literals.
- `DeterministicPreviewService` implements both `IPreviewService` and `IPreviewValidationService`: orders entries, evaluates enabled rule steps sequentially, retains traces, validates Windows target filenames, checks duplicate batch destinations case-insensitively and checks occupied unchanged source paths *within the indexed batch*.
- Default pipeline transforms filename stem only and preserves the original extension. `SetExtension` is an explicit extension-changing rule; template `preserveOriginalExtension=false` is an explicit opt-in. This preview does **not** perform file operations.
- Default counter follows deterministic source ordering with canonical path and GUID tie-break; per-parent reset is supported for the `Sequence` rule. Metadata sorting, conditional AST, scope filtering, name editing in advanced UI and more extensive rule catalog remain outstanding M2 tasks.
- Quick UI enables *only* basic find-and-replace preview. Workspace snapshot is bounded to **10,000 entries** in this candidate, not the final performance target. Other tabs remain clearly labeled not ready.
- Existing source, target, stale scan, symlink, directory rebasing, cross-volume collisions and approval will be revalidated at M5, before any execution. A `ValidatedPreview` from M2 is **not** an approved execution plan.
- Regex patterns are bounded to 2,048 characters; runtime regex timeout is 200 ms. Unavailable metadata without fallback is blocking; read failures do not silently fabricate values.

## Known limits / follow-up

1. No .NET 10 Windows build/test/smoke evidence exists. Scripts include static gates but those are not acceptance.
2. No M3 metadata provider exists; metadata-dependent templates may compile but yield blocked preview unless fallback is available. Canonical metadata values need to be included in the snapshot digest during M3/M5.
3. Preview performs **no actual filesystem target-existence probe**, no source fingerprint refresh and no path authorization; this is not a readiness signal for Execute.
4. Scope/conditions, counter groups beyond parent, sort by metadata, full token registry and configurable case-sensitive filesystem policy are not complete.
5. UI only shows preview rows for current 100-entry page; preview is recomputed after filtering/paging if needed. No advanced editor yet.
6. Windows filename checks are conservative and incomplete for paths with alternate names/case-sensitivity/reparse rules, extended-length path support, directory operation graph. Full safety requires M5.
7. Existing M1 scanner memory staging (200k max) and preview candidate bound (10k) must be stress-tested and replaced/optimized before release.

## Verification

Static only: `python build/scripts/verify_dependencies.py`, `python build/scripts/verify_m1_ui.py`, `python build/scripts/verify_m2_structure.py`. On Windows: `pwsh -NoProfile -File .\build\scripts\verify-m2.ps1`, then manual WPF smoke for Quick Replace. No review/merge or milestone acceptance until M0 Windows gate and code tests pass.
