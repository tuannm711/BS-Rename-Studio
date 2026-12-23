# ADR-015 — M3 multi-provider read-only metadata core

Status: PROPOSED / not accepted. Date: 2026-10-31.

## Decision

- Keep the `IMetadataService` and `IMetadataProvider` contracts from M0; add `IMetadataKeyProvider` to advertise per-file capabilities instead of conflating missing and unsupported tags.
- Normalize metadata via versioned `MetadataRegistry` (`srs-metadata-v1`) with explicit `MetadataState`, value kind, provenance, and timezone semantics. Raw ExifTool/ffprobe tags cannot become canonical keys automatically.
- Implement provider ordering ExifTool → ffprobe → OOXML; fallback may recover from a failed primary provider. A failed unresolved key must be `ProviderFailed` with a blocking diagnostic. All paths/tags supplied as individual process arguments; no shell.
- Enforce read-only external tools (`-json -G1 -n` for ExifTool; `-show_format -show_streams -of json` for ffprobe). Bound process duration and output; cancel/kill process trees.
- Default `PermitGps=false`; GPS fields returned as `AccessDenied` and never passed to providers unless user opts in. Metadata Explorer has an explicit opt-in checkbox. Rule-preview GPS consent workflow remains a backlog item and currently blocks access via default policy.
- Parse OOXML `docProps/core.xml` only with DTD prohibited and a bounded XML input; never unzip external content or execute macro code.
- Cache only complete, successful reads for 2 minutes, max 512 entries, keyed by file identity/path/size/mtime/request/policy; do not treat it as forensic validation or a substitute for M5 revalidation.
- Do not bundle third-party executables before license and checksum review; use external PATH-installed tools for prototype.

## Alternatives and rejected shortcuts

- Filename-derived dates or inferred camera models: rejected (falsifies metadata).
- Treating EXIF local timestamps as UTC: rejected (time semantics wrong).
- Converting all missing/unsupported/read errors to an empty string: rejected (can produce incorrect batch names).
- Reading hidden GPS by default: rejected (privacy).
- Calling ExifTool or ffprobe from WPF or the rule evaluator: rejected (violates module boundaries).
- Shipping unverified third-party binaries in ZIP: rejected (license/provenance).

## Follow-up required before formal M3 acceptance

Actual Windows .NET build/tests + WPF smoke; ExifTool and ffprobe executable/Unicode-path integration fixtures; PDF metadata and encrypted/corrupt input fixtures; video streams, RAW/HEIC, audio metadata fixtures; conflict resolver and raw-tag explorer; cancellation/fault-injection; metadata-conditional preview with opt-in GPS handling; required security/license checks. This candidate is not a completed M3.
