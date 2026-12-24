# Changelog

Versions follow [Semantic Versioning](https://semver.org). The release workflow publishes the
section of the tagged version as the release notes.

## [0.1.1] - 2026-12-24

### Changed

- The app is now called **BS Rename Studio** (it was Smart Rename Studio), and lives at
  [github.com/tuannm711/BS-Rename-Studio](https://github.com/tuannm711/BS-Rename-Studio). The program file is
  `BSRenameStudio.exe`. *Update* in v0.1.0 brings you here; settings, presets, workspaces, undo history and the
  command `srs` stay as they are. A shortcut pinned to the taskbar has to be pinned again.

### Downloads

- `BSRenameStudio-0.1.1-setup.exe` (installer) or `BSRenameStudio-0.1.1-portable.exe` (one file, no installation).
- The two files named `SmartRenameStudio-…` are the same programs; they are there so that v0.1.0 can update itself.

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
- **One-click update**: the app tells you when a newer version is on GitHub. *Update* downloads it, checks its SHA-256, installs it and opens it again; nothing is installed without your click. Works for the installed and the portable version, and can be switched off in Settings.
- **Its own title bar**: minimise, maximise and close match the theme, light or dark. Snapping and the Windows shortcuts still work.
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
- The only thing the app does on the network is to ask GitHub for the latest version number, and to download it when you click *Update*. Your files and their names never leave the computer.
- Files move between folders of the same drive only.
- On Windows 11 the Explorer entry is under *Show more options*.
