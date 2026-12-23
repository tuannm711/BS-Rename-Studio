# M3 Windows manual/automated smoke — NOT YET EXECUTED

1. Install .NET 10 SDK and Python 3, run `pwsh -NoProfile -File ./build/scripts/verify-m3.ps1`. Record restore/build/test exit codes and TRX.
2. Configure trusted ExifTool and ffprobe in PATH, record exact versions, checksums, licenses; ensure ExifTool Windows distribution keeps `exiftool_files` with executable. No binary included in candidate ZIP.
3. Open WPF app; index test folder containing filenames with Vietnamese Unicode and nested paths. Open Metadata Explorer and inspect a selected JPG with camera model, capture date (one without timezone, another with offset), GPS (off/on).
4. Verify all tags are normalized, source and raw-tag names shown, timestamps remain local or offset-aware, GPS off returns AccessDenied. Check missing tags and unreadable files distinctly; no guessing from names.
5. Inspect MP3/FLAC (album/track/duration), MP4/MOV/MKV (codec, fps, duration, width/height), PDF (title/author/pages), DOCX/XLSX/PPTX (core props).
6. Inspect RAW/HEIC, multi-stream video with cover art, encrypted/corrupt PDF, malformed OOXML ZIP, missing exiftool/ffprobe binary; inspect provider state and blocking diagnostics.
7. Advanced Rename: preview `{Exif.DateTaken:yyyyMMdd|File.ModifiedUtc:yyyyMMdd}`. Check fallback, error state, no filesystem changes; test metadata condition when key is missing.
8. Inspect process cancellation, output limits, 10k+ file batch and resource use, symlinks and Unicode EXIF filename support on Windows.
9. Confirm sources are unchanged byte-for-byte after inspection and preview. Verify with hashes.

Acceptance: All items must pass with captured evidence; a static Python check or Linux ffprobe fixture alone does not suffice.
