# Changelog

Versions follow [Semantic Versioning](https://semver.org). The release workflow publishes the
section of the tagged version as the release notes.

## [0.1.0] - 2026-12-23

First public release: a batch file renamer for Windows 10/11 (64-bit) that never overwrites a file
and can undo every run.

### Features

- **Quick rename**: find and replace, add text, number, change case, clean up, change extension, with a live preview.
- **Advanced rules**: a pipeline of steps with conditions, and a trace of what each step did to each file.
- **Metadata templates**: names built from EXIF, music tags, video, PDF and Office data, for example `{Exif.DateTaken:yyyyMMdd}_{Counter:000}`.
- **Excel/CSV mapping**: rename from a table, with exact matching and a report for every row.
- **Safe by design**: the whole batch is checked first, every step is journalled, and swaps go through temporary names.
- **History**: conditional undo, resume after a stop, and disk reconciliation after a crash or power cut.
- 14 built-in presets, `.srsw` workspaces, Vietnamese and English, light and dark themes.

### Downloads

| File | Use |
|---|---|
| `SmartRenameStudio-0.1.0-setup.exe` | Installer for the current user; no administrator rights. Opens `.srsw` files. |
| `SmartRenameStudio-0.1.0-portable.exe` | One file, runs without installing. |
| `SHA256SUMS.txt` | Checksums of the files. |
| `THIRD-PARTY-LICENSES.txt` | Licences of the libraries and fonts inside the app. |

### Good to know

- The files are **not code-signed** yet, so Windows SmartScreen may warn the first time. Compare the checksum before you choose *Run anyway*.
- Settings, presets and journals are in `%APPDATA%\SmartRename`. Uninstalling leaves them there, so past runs can still be undone after reinstalling.
- Avoid renaming from two windows at the same time: the second one shows the running batch as *Interrupted*.
- The installer's own screens are in English.
