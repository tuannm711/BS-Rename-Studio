# ADR-016 — M3 Metadata Rule Builder and filtered Inspector (v1.0 candidate)

**Status:** PROPOSED, not accepted. **Date:** 2026-10-31. **Related:** ADR-013–015.

## Context

M3 v0.9 supplied the canonical metadata service and a basic Inspector, but the Metadata Rule Builder screen remained a placeholder. Building a second ad-hoc template evaluator inside WPF would create preview drift, and allowing unrestricted tag access could expose GPS data without consent.

## Decision

1. Keep a **single Rename Rule Compiler** (`IRuleCompiler`); WPF obtains it and canonical registered field names via `SmartRename.Windows` composition, not direct file/metadata adapter access. The builder constructs a standard `TemplateName` rule with `FilesOnly` scope and `preserveOriginalExtension=true`.
2. The builder permits manual editing, three example templates, insertion of registered tokens with optional formats and registered fallback fields, compilation feedback, preview of the same Workspace snapshot and promotion into the existing Advanced rule list. The filename field selection comes from `MetadataRegistry` to prevent catalog divergence.
3. GPS metadata tokens are not permitted in builder previews even when the separate Inspector GPS consent has been enabled. Existing `DeterministicPreviewService` also uses `MetadataPolicy(PermitGps=false)` for every rule preview. No GPS consent is silently inferred or persisted.
4. Inspector filtering is in-memory over previously resolved **canonical** metadata fields: search key, normalized value, provider, source tag and raw value, filter by state. Provenance columns display only the raw tag/value associated with a resolved canonical field, **not an exhaustive raw metadata inventory**; full raw dump remains separate work and requires privacy/size safeguards.
5. Changing the selected file or revoking GPS consent clears both the visible and backing Inspector rows. Asynchronous results are discarded if the selection or consent changes during provider I/O; builder preview similarly discards stale results after draft or Workspace changes. No metadata is written back to files.
6. Keep existing 10k snapshot cap and preview validation limitations; no execution or filesystem target overwrite checks are introduced by M3.

## Risks / follow-up

- Manual template parsing can compile syntactically valid unregistered `Exif.*` token names; builder rejects compiled dependencies that are not in the registry. Existing Advanced editor still requires full canonical key validation before final release.
- Some metadata values may contain characters forbidden in Windows filenames, such as slashes and colons. The name validator blocks these; the UI must **not** silently sanitize metadata content.
- Supported tags/metadata values are format- and provider-dependent. External ExifTool and ffprobe distribution, Windows runtime behavior, broad fixtures, raw-tag inventory, precedence conflict UI and sortable metadata table remain pending.
- This is a source candidate. Static/XAML checks do not prove .NET compilation or WPF interaction.

## Acceptance

Run `pwsh -NoProfile -File .\build\scripts\verify-m3.ps1` on Windows with .NET 10 SDK and Python 3, then `docs/testing/m3-builder-smoke.md`, together with the existing M0–M3 smoke matrices. Only accept M3 when all required evidence is captured.
