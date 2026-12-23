# Smart Rename Studio — M3 Metadata Engine candidate v0.9

**Date:** 2026-10-31  | **Formal milestone acceptance:** NONE  | **State:** source implemented, static checks PASS, external ffprobe JSON fixture PASS, .NET/Windows unverified.

Built on M2 candidate v0.8 (15-project solution) with NO executor or file mutation. This candidate increment adds:

1. `MetadataRegistry` canonical namespace and field helpers; `IMetadataKeyProvider` per-file capabilities; `NormalizedMetadataService` with source fields, explicit states, bounded concurrency, short-lived fingerprint cache and deterministic provider fallback.
2. `ToolProcessRunner` using explicit `ArgumentList` and redirected bounded stdout/stderr, 15-second call deadlines and cancellation/process-tree termination; no shell.
3. `ExifToolMetadataProvider` read-only adapter and JSON parser for EXIF image fields, GPS, common audio tags and PDF info. DateTimeOriginal without offset stays local; OffsetTimeOriginal preserved when present. ExifTool executable NOT available in authoring environment.
4. `FfprobeMetadataProvider` for codec, dimensions, rational FPS, duration, audio metadata and track; chooses real video stream over attached cover art. Linux ffmpeg-generated WAV independently inspected using real ffprobe JSON output.
5. `OfficeMetadataProvider` direct read of constrained, DTD-disabled OOXML core properties (`docProps/core.xml`), with Unicode and date semantics; does not process macros.
6. Updated Windows composition to inject actual Metadata Engine into shared read-only rename preview; WPF Metadata Explorer now reads selected file fields on demand and shows status/source/timezone. GPS has explicit checkbox (off by default).
7. Added 10 xUnit M3 source tests (not executed) for EXIF dates, audio/video, Office, GPS, provider fallback and failure, capability boundaries; static verifier + Windows verification script + CI hook.

## Checks actually performed

| Gate | Result |
|---|---|
| Python static dependency graph (15 projects) | PASS |
| M1 UI/XML, M2 structure & advanced UI static | PASS |
| Python SQLite schema/rollback scenarios | PASS |
| Python architecture verifier tests | 5/5 PASS |
| M3 source/XML structural check | PASS |
| Real ffmpeg-generated WAV → ffprobe JSON CLI fixture | PASS |
| Actual ExifTool execution | NOT RUN (binary absent) |
| .NET 10 restore/build/xUnit tests | NOT RUN (SDK absent; network download blocked) |
| Windows WPF interaction | NOT RUN |
| All M0–M3 formal acceptance | NOT ACCEPTED |

## Limitations / next

- Source code is a candidate, **not proof that it compiles**. Windows CI and manual smoke are required.
- ExifTool and ffprobe are external prerequisites for metadata formats they handle; no binary or redistribution assertion is made. Packaging, versions and licenses remain to verify.
- PDF uses ExifTool for standard info fields; no dedicated encrypted PDF parser yet. Legacy Office formats unsupported.
- Metadata Rule Builder's visual designer, raw-tag inspection, metadata-driven sort, conflict precedence UX and wider fixture coverage remain. GPS is enabled for Inspector only; preview currently denies it.
- Metadata cache is bounded and short-lived; not an execution-time guarantee. Execution/Undo remain future M5.
- The original single-release goal **V1 + V2 including metadata and CSV/Excel** remains unchanged.

Run Windows verification:
`pwsh -NoProfile -File .\build\scripts\verify-m3.ps1`

Follow with `docs/testing/m3-metadata-smoke.md`. Do not promote M3 on static checks alone.
