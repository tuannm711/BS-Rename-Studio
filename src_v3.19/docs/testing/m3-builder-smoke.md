# M3 v1.0 Metadata Builder & Inspector manual smoke — NOT RUN

Prerequisites: Windows 11 x64, .NET 10 SDK, Python 3, trusted ExifTool and ffprobe on PATH, sample JPG (with and without EXIF dates and GPS), FLAC/MP3, MP4, PDF, DOCX. Record exact tool versions, hashes and provenance separately before release.

## Tests

1. Run `pwsh -NoProfile -File .\build\scripts\verify-m3.ps1`. Save restore/build/test output, TRX, and run summary. A green static test alone is not acceptance.
2. Launch the WPF app, import a directory containing several images, music files, PDFs and Office files, including Vietnamese Unicode names. Verify the indexed list displays and selection works.
3. **Metadata Explorer:** select a file and press Read metadata. Verify canonical key/value, state, provider, original source tag, raw value and timezone. Type search for a key, value and source tag; switch state filter. Selecting another file must clear the previous file's metadata.
4. **GPS privacy:** default GPS checkbox unchecked. GPS fields must return AccessDenied. Check the box and re-inspect only for a test image with consent; uncheck and verify all previously shown GPS data disappears. Repeat the permission change during an in-flight metadata read and verify stale GPS data never reappears. Builder and rename preview must still deny GPS tokens.
5. **Builder:** click Photo/Audio/Office examples, Validate and Preview. Change the formula while a preview is running and verify stale results are not applied. Check date format, counter and extension preservation in the shared file table. For files without capture date, fallback to filesystem modified date; absent required tags without fallback must block.
6. Select an available field, set format and optional fallback, click Insert. Invalid format/type must be rejected without silently corrupting formula. Test an unknown field typed manually; builder must block it. Check values with slashes/colons cause blocked preview (no silent sanitize).
7. Click Add to Advanced and verify the new `TemplateName` rule is present, selected, and has the formula; Advanced tab activates. Preview the full pipeline and inspect step-by-step traces.
8. Cancel a long-running preview and verify no source files were changed. Compare file hashes before/after; confirm no `File.Move`, `File.Copy`, `File.Delete`, or metadata writes occur.
9. Restart app, verify known limitation: builder draft and Advanced rule set aren't saved yet; never claim settings persistence.
10. Exercise corrupt, encrypted, missing-provider and Unicode-path test assets. Inspect error classification and ensure no fabricated metadata or filename timestamps.

**Acceptance:** Windows build and xUnit green; WPF interaction evidence captured; EXIF/ffprobe/Office fixtures passed; privacy checks passed; original file hashes unchanged. Until then M3 is a candidate, not an accepted milestone.
