# Metadata contract — M0

`MetadataField` has CanonicalKey, typed JSON NormalizedValue, Kind, State, provider, raw tag, timezone semantics, units, and immutable warnings. Missing != blank. Unknown local EXIF time != UTC. GPS is opt-in. Providers are read-only and failures must return per-file structured diagnostics; they must not crash batches. Cross-provider conflict resolver and raw tag inventory belong to M3. The concrete mapping from ExifTool/ffprobe/PDF/OOXML to canonical fields requires registry versioning and fixture coverage.
