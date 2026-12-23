# M3 v1.1 — Raw metadata + precedence resolver candidate

**Date:** 2026-10-31  • **Status:** provisional source, not accepted.

## Authored

- Added `RawMetadataTag` domain payload and explicit raw-inventory flag, without breaking existing constructors.
- Added `RawMetadataPolicy`, capped/sanitized displayable inventory, no response cache for GPS/raw mode.
- Added `MetadataConflictResolver`, stable source precedence, diagnostics for competing non-equal values; service now queries all capable providers per canonical key.
- Extended ExifTool, ffprobe and Office parser results with on-demand raw provenance/tag fields; full ExifTool enumeration is opt-in.
- Upgraded WPF Inspector with raw toggle, warning column, filtering, and consent-change stale-result guards.
- Added seven xUnit source tests and a M3-specific Python static checker. Updated M3 Windows verification script, README, ADR-017, current work/debt.

## Gaps (explicit)

- No .NET SDK or Windows WPF runtime here. Build, xUnit and UI smoke **remain not executed**.
- ExifTool is not installed here, so full tag execution was not verified. ffprobe JSON parsing C# still requires .NET run.
- Raw inventory capped at 256 sorted tags with truncated values; pagination/exhaustive provider coverage remain open.
- Provider precedence UI and user-configurable source overrides are not included.
- No real file rename/move/delete executor; M4–M7 not implemented.
