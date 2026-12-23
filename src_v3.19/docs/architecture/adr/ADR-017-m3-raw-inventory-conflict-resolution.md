# ADR-017 — M3 raw tag inventory & deterministic provider resolution

**Status:** PROPOSED (unverified candidate). **Date:** 2026-10-31. Relates to ADR-015/016.

## Decision

1. `MetadataPolicy.IncludeRawTags` is an explicit secondary option. A full raw tag inventory is requested only when **both** `PermitGps` and `IncludeRawTags` are true; this is important because unrestricted raw tag outputs may contain GPS, location, and private attributes not enumerated in canonical keys. Without those options, ExifTool uses targeted allowed tags and never performs `-all`; rule preview never opts in to raw data. UI displays full-inventory warnings. Raw values are never stored in Workspace or logs.
2. Define `RawMetadataTag` distinct from canonical `MetadataField`. Raw inventory is transient. Drop source-path identifying tags, sort deterministically, show at most 256 tags, truncate values over 512 characters (plus marker), and reject external-tool stdout above its existing bounded limit. This is **a capped inventory, not an exhaustive full metadata dump**; a future paginated API is necessary for exhaustive browsing.
3. Normalize across all capable providers for requested keys instead of stopping at the first provider. `MetadataConflictResolver` selects by documented key-family ranking (audio text ExifTool then ffprobe; audio duration/video ffprobe; Office OOXML; EXIF/PDF ExifTool), with provider-ID lexical tie breaking. Prefer offset-aware `Exif.DateTaken` when policy requests that behavior. Conflicts yield warning-level diagnostics without copying raw private values into messages. Provider order must not alter resolution.
4. Provider read errors remain blocking **only for keys unresolved by all applicable providers**. Incomplete diagnostics remain visible as warnings. When GPS/raw is enabled, disable metadata response caching so revoking consent does not leave private payloads in the cache.
5. WPF Inspector now allows browsing capped raw inventory and conflict warnings. GPS consent revocation clears Inspector rows and raw mode; in-flight reads discarded if selection or either consent flag changed. No file mutation is introduced.

## Explicit limits and concerns

- No formal runtime assurance: this copy has not passed Windows `.NET 10` build/xUnit/WPF tests or ExifTool real binary tests.
- Raw tags can reveal unrelated personal information when consented (e.g. artist, author, comment, device); GUI must clearly warn.
- `ExifTool -all:all` availability and tag semantics need Windows/ExifTool integration verification.
- A future resolver UI can surface candidates and source selection, but there is **no user-configurable precedence screen** in this increment.
- Metadata cache fingerprints by file size and mtime only; it must not be treated as a cryptographic content identity.

## Required tests

See `tests/SmartRename.UnitTests/M3RawMetadataConflictTests.cs` for deterministic precedence, conflict diagnostics, opt-in gating, raw caps/source-path filtering and parser fixtures. Also run Windows `build/scripts/verify-m3.ps1`, interactively verify privacy toggle during reads, and test malformed/tag-heavy media files. Static checks are not acceptance.
