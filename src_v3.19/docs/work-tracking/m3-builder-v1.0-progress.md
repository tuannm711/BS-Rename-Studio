# M3 Metadata Rule Builder — candidate v1.0 progress

**Date:** 2026-10-31. **Formal accepted milestones:** NONE. Built on M3 metadata core v0.9; it remains uncompiled and unaccepted.

## New source

- Windows composition exposes `GetTemplateTokenKeys()` from the metadata registry and `IRuleCompiler` through its existing boundary.
- WorkspaceViewModel: registered field/fallback catalog, format selection, token insertion, photo/audio/Office example templates, validation, preview and promoting a `TemplateName` to Advanced Rename. Builder uses the SAME `RuleCompiler` and `DeterministicPreviewService` as other previews. GPS is prohibited in rename preview.
- Metadata Explorer: search over normalized fields and provenance; field state filtering; canonical field/raw tag/raw value display; revocation of GPS clears backing and visible data, and in-flight reads are rejected when selection/consent changes. Builder previews are rejected when formula/Workspace changes mid-flight.
- WPF main window: functional Metadata Rule Builder tab, enhanced Inspector and promotion to Advanced editor.
- New `M3MetadataTemplateBuilderTests.cs` (authored, **NOT executed**) for compiled metadata dependencies, EXIF local-date semantics, fallback, missing tags and read-only preview.
- ADR-016, Windows manual smoke, additional static verifier integrated into M3 script and Windows CI.

## Validation carried out in authoring container

- `python build/scripts/verify_dependencies.py` — PASS, 15 project boundary checks.
- `python build/scripts/test_verify_dependencies.py` — 5/5 PASS.
- `python build/scripts/verify_m1_ui.py` — PASS.
- `python build/scripts/verify_m2_structure.py` — PASS.
- `python build/scripts/verify_m2_advanced_ui.py` — PASS.
- `python build/scripts/verify_m1_sql_schema.py` — PASS.
- `python build/scripts/verify_m3_structure.py` — PASS (real generated WAV via ffprobe and Unicode OOXML ZIP fixture).
- `python build/scripts/verify_m3_builder.py` — PASS (XAML bindings/event handlers/privacy and source structure).

**Not run:** .NET restore/build/xUnit, WPF on Windows, actual ExifTool binary, comprehensive RAW/HEIC/MKV/PDF fixtures, full metadata security/performance tests. No M0–M3 acceptance may be asserted.

## Pending

1. Windows build and xUnit compile fixes (if any), interactive smoke and ExifTool fixtures.
2. Full raw-tag inventory with GPS redaction, provenance conflicts/precedence UI and metadata sorting.
3. Compound conditions and persistence of templates/Advanced rules; performance on 10k/100k files.
4. M4 Excel/CSV mapping, M5 execution/recovery, M6 CLI/install, M7 benchmark/security.

**Single-release target remains V1+V2 merged, metadata and Excel/CSV mandatory. No source file mutation is enabled.**
