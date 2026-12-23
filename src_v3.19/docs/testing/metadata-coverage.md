# Metadata coverage — M3 v0.9 source candidate (2026-10-31)

Legend: SOURCE = parser/adapter code exists, .NET NOT run; NOT TESTED = no verified runtime coverage; PENDING = not implemented.

| Content | Canonical keys | Source candidate | Runtime acceptance |
|---|---|---|---|
| Filesystem | File.Name/BaseName/Extension/Parent/SizeBytes/CreatedUtc/ModifiedUtc | SOURCE, built-in `NormalizedMetadataService` | .NET/WPF NOT TESTED |
| JPEG/PNG/TIFF/HEIC/RAW/WebP | Exif.DateTaken/Make/Model/ISO/GPS | SOURCE, ExifTool adapter with typed normalization | ExifTool binary absent; NOT TESTED |
| MP3/FLAC/M4A/OGG/WAV | Audio.Artist/Album/Title/Track/Duration | SOURCE, ExifTool + ffprobe fallback | WAV ffprobe JSON fixture works on Linux; C# NOT TESTED |
| MP4/MKV/MOV/AVI/WEBM | Video.Width/Height/Fps/Codec/Duration | SOURCE, ffprobe adapter | C# NOT TESTED |
| PDF | Pdf.Author/Title/Pages | SOURCE, ExifTool adapter | Encrypted/corrupt/real PDF NOT TESTED |
| DOCX/XLSX/PPTX (+ macro container variants) | Office.Author/Title/Created | SOURCE, constrained OOXML core parser | C# NOT TESTED |
| Legacy DOC/XLS/PPT | No canonical reader | PENDING | NOT TESTED |
| Raw XMP/IPTC/all-tags explorer | Unmapped raw metadata | PENDING | NOT TESTED |
| Metadata condition wizard / compound rules | Advanced UI | PENDING | NOT TESTED |

Important semantics:
- Missing != unsupported != provider failed != access denied.
- EXIF DateTimeOriginal without offset is `LocalDateTime`; never guessed UTC.
- GPS is opt-in; Metadata Explorer sets explicit `PermitGps` only on inspection. Preview still defaults to deny GPS.
- Metadata reads use external CLI executables in PATH; these are *not shipped* with this source archive.
- Some formats nominally supported by ExifTool may have no matching tags in specific files; do not assume field coverage solely from extension.
