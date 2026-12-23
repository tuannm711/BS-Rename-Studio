# ADR-014 — M2 v0.8 Advanced Rule Editor and conditional preview

**Status: PROPOSED — code authored, Windows build/behavior unverified (2026-10-31).** Supplements ADR-013; does not supersede its safety restrictions.

## Context

M2 v0.7 has a deterministic read-only rules engine and Quick Replace UI. Users need to compose and reorder rules without hand-editing JSON, apply rules only to specific file classes, and inspect why an individual file received a particular name. A full metadata registry is not available until M3.

## Decision

- Extend `RuleDefinition` schema v1 with **optional** `Condition` and `Scope` fields, preserving existing four-argument constructors and JSON deserialization compatibility. A `RuleCondition` has a field key, typed comparison operator, literal comparison value and case-sensitivity setting; it does not execute user code.
- `RuleTargetScope`: All, FilesOnly, DirectoriesOnly. `RuleConditionOperator`: Equals, NotEquals, Contains, StartsWith, EndsWith, GreaterThan, LessThan. Numeric operators apply only to `File.SizeBytes`. Comparisons evaluate **source file metadata/name**, not previous intermediate renamed stems. Rules may be skipped by either scope or condition; a skipped step emits a trace explaining it was skipped.
- The compiler validates condition fields and numeric operators. For metadata namespace keys (`Exif.*`, `Audio.*`, `Video.*`, `Pdf.*`, `Office.*`) the compiler declares dependencies. **Missing metadata in a condition blocks preview**, even for `NotEquals`. Do not equate 'missing' to empty string. The M3 adapter will resolve these fields later.
- The Advanced WPF UI supports adding, duplicating, removing, reordering, enabling/disabling and editing rules, condition and scope. Parameter boxes A/B/C use a guidance line for the currently selected rule type. The UI compiles the entire sequence and reuses the same read-only preview service as Quick Rename.
- A clicked file in the shared indexed list displays a line for each attempted rule, including skipped rules and warnings. Preview is kept in VM memory and restored when navigating pages in the *same indexed workspace*. Any change to the rule draft clears previous previews; changing the workspace or rescanning clears previous previews.
- A `ValidatedPreview` is not authority to rename/copy/move/delete. No file mutations are introduced in M2.

## Limits to address

1. The three universal text boxes are a first-pass editor, not a fully contextual field designer. Per-type validation hints, templates, interactive error localization and accessibility review remain.
2. The condition model is one predicate per rule, not an arbitrary nested AND/OR AST. Compound conditions, group-based counters, metadata sort keys and profile persistence are separate work.
3. M3 metadata providers and actual filesystem target existence checks are not yet implemented. A file can be marked Valid by preview **without** being safe to execute; M5 must revalidate.
4. No .NET SDK / Windows WPF smoke evidence is available in the authoring environment. Static XML, handler, architecture checks are not build or behavior evidence.
5. Previews of more than 10,000 indexed files remain rejected until streaming/performance work; scrolling supports a saved page index, not unbounded in-memory UI rows.

## Required acceptance

On Windows, run `pwsh -NoProfile -File .\build\scripts\verify-m2.ps1`, retain logs, then run `docs/testing/m2-advanced-windows-smoke.md` manually. Do not mark M0/M1/M2 accepted until their respective gates pass.
