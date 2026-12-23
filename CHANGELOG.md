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
- **Move into folders**: file photos by year and month, or music by artist and album. Undo brings the files back and removes the folders it created, if they are empty.
- **Explorer menu**: right-click files or folders and choose *Rename with Smart Rename Studio*. Any number of files opens one window.
- **Command line** `srs`: preview, rename, history and undo for scripts and Task Scheduler, with JSON output. Runs share their history with the app.
- **Thumbnails** of JPEG and PNG photos on the Metadata screen.
- 16 built-in presets, `.srsw` workspaces, Vietnamese and English, light and dark themes.

### Downloads

| File | Use |
|---|---|
| `SmartRenameStudio-0.1.0-setup.exe` | Installer in Vietnamese and English, for the current user; no administrator rights. Includes the app and `srs`, opens `.srsw` files, adds the Explorer menu. |
| `SmartRenameStudio-0.1.0-portable.exe` | The app as one file, runs without installing. |
| `srs-0.1.0.exe` | The command line on its own. |
| `SHA256SUMS.txt` | Checksums of the files. |
| `THIRD-PARTY-LICENSES.txt` | Licences of the libraries and fonts inside the app. |

### Good to know

- The files are **not code-signed** yet, so Windows SmartScreen may warn the first time. Compare the checksum before you choose *Run anyway*.
- Settings, presets and journals are in `%APPDATA%\SmartRename`. Uninstalling leaves them there, so past runs can still be undone after reinstalling.
- Only one run changes files at a time. A second window or `srs` waits its turn and says so.
- Files move between folders of the same drive only.
- On Windows 11 the Explorer entry is under *Show more options*.
