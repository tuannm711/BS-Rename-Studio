# ADR-020 — Validate inherited mappings and create a consolidated Windows verification gate

- **Status:** Proposed; source candidate v1.4, not Windows accepted
- **Date:** 2026-10-31
- **Scope:** M4 read-only mapping, M0–M4 validation gate; no M5 execution

## Context

A mapping produced from a previous Workspace snapshot could be passed to `ManualTableMappingService.Apply` after the Workspace had been rescanned. The v1.3 target-collision grouping indexed inherited `FileItemId` keys directly into the current `files` dictionary and could throw `KeyNotFoundException`. It also did not re-check previously matched reparse-point assignments. Two separate name validators omitted Windows-reserved numbered device names using the superscript digits ¹, ² and ³.

The previous Windows verification chain was spread across nested milestone scripts and there was no single comprehensive M0–M4 evidence summary. The current sandbox cannot execute .NET or interactive WPF.

## Decision

1. Reject inherited `Matched` rows whose `FileItemId` is no longer in the current Workspace snapshot (`MAPPING_WORKSPACE_STALE`), before any collision grouping. Clear the stale `FileItemId`.
2. Reject inherited matches whose file has become a reparse point (`MAPPING_REPARSE_POINT`). The resolver continues to reject new reparse-point selections.
3. Treat `COM¹`–`COM³` and `LPT¹`–`LPT³`, with or without file extensions, as reserved names in both automatic and manual mapping validation.
4. Add `build/scripts/verify-current-windows.ps1` with distinct static, restore, build and test logs and a `verification-summary.json`. GitHub Actions executes that same script. Manual WPF/ExifTool checks remain separate.
5. No promotion to "accepted" until actual successful Windows build, xUnit test run, interactive WPF smoke and appropriate external tool tests.

## Non-goals

- No real rename/move/copy/delete operations.
- No claim of compiled C# correctness from a structural test.
- No change to the planned combined V1+V2 release scope.

## Validation evidence

- Existing Python architectural checks and supplemental v1.4 structural checks run locally.
- xUnit regression source authored for stale assignment, reparse point, reserved device names and non-regression.
- Windows .NET restore/build/xUnit and interactive WPF have NOT run.

## Next

Run Windows gate, triage compiler/xUnit failures first, then execute the manual WPF and external metadata corpus smoke checklist before proceeding to M5.
