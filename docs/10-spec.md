# 10 · Overall specification

What BS Rename Studio v0.1.0 does, as requirements that can be built and checked. It turns the ideas in [09-huong-tiep-theo.md](09-huong-tiep-theo.md) into a
versioned plan; where the two differ, this document wins.

- Written 23 December 2026. Re-planned the same day: the project owner decided to ship everything
  below in **one version, v0.1.0**, instead of spreading it over v0.2, v0.3, v0.4 and v1.0.
- Requirement IDs (`MOV-3`, `CLI-2`…) are stable. Use them in commits and tests.
- **Must** is required for the release. **Should** may slip.

## 1. Where the project stands

### 1.1. Version numbers

The Rust rewrite was called "4.0" during development, after the C# v3.19 it replaces. It was never
published. The first public release is **v0.1.0**, and versions follow [SemVer](https://semver.org)
from there. "4.0" in documents 01–09 means the code that became v0.1.0.

The app was called **Smart Rename Studio** up to v0.1.0 and is **BS Rename Studio** since. These keep
their first names, because installed copies, scripts or files depend on them:

| Kept | Why |
|---|---|
| `%APPDATA%\SmartRename` | Holds the journals; a new folder would lose the undo of past runs |
| `AppId` of the installer | Windows would install a second copy next to the old one |
| `srs`, `.srsw`, `SRS_*` | Used in scripts, in saved workspaces and by CI |
| Registry names and the pipe `SmartRenameStudio` | Never shown; an update replaces the entries of the old version |
| Installation folder of an updated copy | PATH and shortcuts point to it; new installations use the new name |
| Documents 01, 02, 06, 07, 09 and `src_v3.19/` | They describe the past |

### 1.2. Progress

| Area | State | Evidence |
|---|---|---|
| Engine: rules, templates, metadata, mapping, planning, journal, undo, resume, reconcile | Done | Core tests; 20,000 files with a forced kill |
| App: all 12 Figma frames, Vietnamese and English, light and dark | Done | Scripted and manual runs ([05 §6–7](05-xay-dung-va-kiem-thu.md)) |
| Release work: CI, installer, version information, opening files from the command line | Done | §3 |
| Shared batch preparation, run lock (`COR`, `LCK`) | Done | `batch.rs`, `lock.rs`, `tests/cli.rs` |
| Command line (`CLI`) | Done | `crates/srs-cli/tests/cli.rs`, `smoke.ps1` |
| Move into folders (`MOV`) | Done | `crates/srs-core/tests/moving.rs`, `smoke.ps1` |
| Explorer menu, one window per selection (`EXP`) | Done | `explorer.rs`, `handover.rs`, `smoke.ps1` with 100 files |
| Thumbnails (`THB`) | Done | `thumb.rs`, `thumbs.rs` |
| Installer in Vietnamese (`INS-1`), documented formats (`FMT-1`) | Done | `installer/`, [11-file-formats.md](11-file-formats.md) |
| One-click update (`UPD`) | Done; the installed copy is tested by CI only | `update.rs`, `smoke.ps1` |
| Code signing (`SIG`) | Ready, switched off | CI signs with a throwaway certificate; a real one is **needed from the owner** (§9) |
| `LICENSE` file | Done, after v0.1.0: MIT, copyright holder tuannm711 | [LICENSE](../LICENSE) |

### 1.3. Known limits of v0.1

1. Until a certificate is configured, the programs are not signed, so Windows SmartScreen may warn on first run.
2. Files move between folders of the same drive only.
3. On Windows 11 the Explorer entry is under *Show more options*.
4. Not covered by automatic tests: §3.1.

## 2. Release plan

One release, **v0.1.0**, with everything in §3 to §9. Later versions start from the owner's next
requests; nothing is planned yet. The order of work was: batch preparation and run lock first,
because the command line, moving files and the Explorer menu all build on them.

### Rules for every version

| ID | Requirement |
|---|---|
| `GEN-1` | Must never overwrite a file, in any mode, including undo. |
| `GEN-2` | Must write and fsync a journal record before each file-system change. |
| `GEN-3` | Must keep reading, undoing and reconciling journals written by every earlier public version. Each version adds a journal fixture from the previous one to the tests. |
| `GEN-4` | Must refuse, with a clear message, a journal, preset or workspace written by a newer version. |
| `GEN-5` | Must not do I/O on the UI thread. 20,000 files stay scrollable. |
| `GEN-6` | Must have every UI string in Vietnamese and English. |
| `GEN-7` | Must never send files, file names, settings or anything about the user over the network. The only connection is the update check and download (`UPD`), which can be switched off. |
| `GEN-8` | Must pass Windows CI on `develop` before merging into `main`; releases come from `main` only. |

## 3. Release pipeline

| ID | Requirement | Check |
|---|---|---|
| `REL-1` | Must build, test and lint on `windows-latest` for every push. | `ci.yml` |
| `REL-2` | Must build releases with `x86_64-pc-windows-msvc` and a static C runtime, so the exe runs on a clean Windows. | `smoke.ps1` looks for runtime DLL imports |
| `REL-3` | Must embed the icon and version in the exe. The UI shows the same version, from `Cargo.toml`. | `smoke.ps1` |
| `REL-4` | Must open files, folders or one `.srsw` given on the command line, instead of the last workspace. | `smoke.ps1`, unit tests |
| `REL-5` | Must offer a per-user installer that needs no administrator rights and associates `.srsw`. | `smoke.ps1` installs, opens a `.srsw`, renames |
| `REL-6` | Must leave `%APPDATA%\SmartRename` in place on uninstall. | `smoke.ps1` |
| `REL-7` | Must publish a release when a `v*` tag is pushed, only if the tag matches `Cargo.toml` and is on `main`, with SHA-256 sums. | `release.yml` |
| `REL-10` | Must ship the licence notices of the libraries and fonts inside the exe, generated from `Cargo.lock`. | `third_party_licenses.py` in CI |
| `REL-8` | Must not let a control cover the text on the Settings screen at 1100×680 or larger. | Unit test, CI screenshots |
| `REL-9` | Must let `build.ps1` work with a MinGW gcc on PATH. | Manual, on such a machine |

### 3.1. To try by hand before the tag

No automatic test covers these: drag and drop, the Windows file dialogs, files held open by Excel or
Word, a real graphics driver, Windows 10, the wizard pages of the installer, the Explorer menu
clicked with the mouse, an update from the real GitHub (possible from the second release on), scrolling through thousands of real photos on the Metadata screen. Steps: [05 §7](05-xay-dung-va-kiem-thu.md).

## 4. Shared groundwork

### 4.1. Batch preparation moves into the core

`srs-app/src/jobs.rs::rename` decides which files are locked, re-validates until stable, captures
identities and builds the plan. This is engine logic, and a second front end must not copy it.

| ID | Requirement |
|---|---|
| `COR-1` | Must move that logic to `srs_core::batch::prepare(proposals, snapshot, labels, disk) -> PreparedBatch { request, skipped }`. The app and the command line call the same function. |
| `COR-2` | Must not change behaviour: existing tests stay as they are, and new core tests cover a locked file, a chain broken by a dropped member, and a file that disappears. |
| `COR-3` | Must return skipped files with a stable code as well as the two texts, so scripts do not parse sentences. |

### 4.2. Run lock

| ID | Requirement |
|---|---|
| `LCK-1` | Must allow one executing run at a time per data folder, across processes: an exclusive OS file lock on `journal\.lock`, held from before the journal is created until `End` is written. |
| `LCK-2` | Must release the lock when a process dies. This is why it is an OS lock and not a marker file. |
| `LCK-3` | Must show a run as *In progress* when it has no `End` record, is the newest journal, and the lock is held. Reconcile, undo and resume are disabled for it. |
| `LCK-4` | Must say "another window is renaming files" when the lock is taken, rather than wait silently. |

**Tests:** two processes start a run together and exactly one proceeds; killing the holder frees the lock.

## 5. Command line

New crate `crates/srs-cli`, binary `srs.exe`, depending only on `srs-core`. A separate exe is needed
because the app is a GUI-subsystem program and cannot print to a console properly.

```text
srs preview (--workspace FILE | --preset ID|FILE --input PATH...) [--json]
srs rename  (--workspace FILE | --preset ID|FILE --input PATH...) [--yes] [--skip-errors] [--json]
srs history [--json]
srs undo RUN_ID [--yes] [--json]
```

| ID | Requirement |
|---|---|
| `CLI-1` | Must only preview unless `--yes` is given. `rename` and `undo` without it print what would happen and exit 0. |
| `CLI-2` | Must rename nothing if any file has an error, unless `--skip-errors` is given. |
| `CLI-3` | Must use the same settings, presets and journals as the app. A command-line run can be undone in the app and the other way round. |
| `CLI-4` | Must use exit codes: `0` success, `1` nothing done because of an error, `2` finished but some files were skipped or failed, `3` another run holds the lock. |
| `CLI-5` | Must print UTF-8. `--json` writes one document to stdout with `schema_version: 1`; messages go to stderr. |
| `CLI-6` | Must stop between units on Ctrl+C and still write `End`. |
| `CLI-7` | Must refuse to undo or resume an interrupted run and point to the app. Reconciling stays a decision made while looking at the evidence. |
| `CLI-8` | Should be installed next to the app, with an optional installer task that adds it to the user's PATH. |

**Done when:** a CI test runs preview → rename → undo on a temporary folder using the real binary
and checks files, exit codes and JSON; the user guide has a Task Scheduler example.

## 6. Move into folders by template

**Goal.** `{Exif.DateTaken:yyyy}\{Exif.DateTaken:MM}` files a photo under `2024\05\`, with the same
preview, safety and undo as a rename.

### 6.1. Behaviour

| ID | Requirement |
|---|---|
| `MOV-1` | Must add a rule "Move to folder" with a folder template, usable once per pipeline, in quick, advanced and preset form. It does not change the file name. |
| `MOV-2` | Must resolve the folder relative to a base: the scan root of the file (default) or its current folder. |
| `MOV-3` | Must treat `\` and `/` as separators only in the literal text of the template. In a value read from metadata or a table they are replaced like any forbidden character, so file contents can never create folders. |
| `MOV-4` | Must validate every folder level with `names::validate_component`, and reject `.`, `..`, absolute paths, drive letters and empty levels with `BAD_FOLDER`. |
| `MOV-5` | Must reject a destination on another volume with `OTHER_VOLUME` in the preview. Copy-and-delete needs a different safety model and is out of scope. |
| `MOV-6` | Must reject a destination that passes through a symbolic link or junction with `LINK_IN_PATH`, and check again just before executing. |
| `MOV-7` | Must follow the template rule's policy for missing metadata: error, skip the file, or leave it in its folder with a warning. |
| `MOV-8` | Must move files only. Combining the rule with "Rename folders too" is an error on the folder rows. |
| `MOV-9` | Must show the destination folder in the preview table, the review screen, reports and history, and list the folders that will be created. |

### 6.2. Engine changes

| Where | Before | Change |
|---|---|---|
| `plan::Proposal` | `target()` is always in the same parent | Add `dest_dir: Option<PathBuf>`; `target()` uses it |
| `plan::validate` | One name component | `MOV-4` to `MOV-6`. Duplicate and occupied checks already use full paths, so they work across folders |
| `plan::build_plan` | Finds chains and cycles inside one parent folder | Find them over the whole batch, by full path. A temporary name sits in the **source** folder |
| `plan::StepKind` | `Direct`, `ToTemp`, `FromTemp` | Add `MakeDir` and `RemoveDir`, in folder units of their own, placed just before the first unit that needs them |
| `exec` | Rolls back renames | A folder that ends up unused, because its files failed or were skipped, is removed at the end of the run if it is empty |
| `history::inspect` | Compares file identities | For `MakeDir`: folder present is `Done`, absent is `NotDone` |
| `history::prepare_undo` | Rebuilds the old **name** in the current folder | Must restore the full original path, then remove folders per `MOV-11` |

| ID | Requirement |
|---|---|
| `MOV-10` | Must create folders one level at a time, each as its own journalled step. `AlreadyExists` counts as success but is recorded as *not created by this run*. |
| `MOV-11` | Must, on undo, remove a folder only if this run created it **and** it is empty, deepest first. A folder that now holds anything else stays and is listed in the result. |
| `MOV-12` | Must recreate a missing original folder on undo as a journalled step. |
| `MOV-13` | Must write `schema_version: 2` in the journal header. A missing field means version 1 (development builds). |

**Tests:** two folders aiming at one target; a cycle across folders; missing metadata under each
policy; a value containing `\` or `..`; a kill between creating the folder and moving the file;
undo with a foreign file in a created folder; a version 1 journal fixture; 20,000 files with a forced kill.

**Still open:** the rule editor and the folder column are not in the Figma file yet; the app is ahead of the design there.

## 7. Explorer menu

| ID | Requirement |
|---|---|
| `EXP-1` | Must add "Đổi tên bằng BS Rename Studio" / "Rename with BS Rename Studio" for files and folders under `HKCU\Software\Classes`. On Windows 11 it appears under *Show more options*; the top-level menu needs a packaged identity and is out of scope. |
| `EXP-2` | Must be an installer task and a switch in Settings. The portable exe registers its current path, and Settings offers a repair if the exe has moved. |
| `EXP-3` | Must open **one** window for a multi-file selection. Explorer starts one process per file: the first creates a named pipe and opens the window, later ones hand their path over through it and exit. Only one process can create the pipe, so it is the lock as well; no mutex is needed. |
| `EXP-4` | Must limit the pipe to the current user and accept only paths, never commands. |
| `EXP-5` | Must add the received files to the window if it is empty, or was opened this way and has not been edited, and otherwise ask before mixing them into the current work. |
| `EXP-6` | Must remove every menu entry on uninstall. |

**Done when:** selecting 100 files opens one window with exactly 100 files, and uninstalling leaves no registry key.

Explorer hides classic menu entries above 15 selected items unless `MultiSelectModel` is `Player`.
CI runs the registered entry on 100 files through the Windows shell.

## 8. Thumbnails on the Metadata screen

| ID | Requirement |
|---|---|
| `THB-1` | Must show a thumbnail for JPEG and PNG; other types keep their icon. |
| `THB-2` | Must decode in the background, for visible rows only, newest request first. Rows scrolled away are dropped from the queue. |
| `THB-3` | Must use the EXIF thumbnail when there is one, and apply the EXIF orientation. |
| `THB-4` | Must bound the work: 256 textures in an LRU cache, no decoding above 100 megapixels. |
| `THB-5` | Must survive damaged images. A failed decode shows the icon and is not retried until the file changes. |
| `THB-6` | Should offer a switch in Settings, on by default. |

**Done when:** scrolling through 20,000 photos stays smooth and memory stops growing after the cache fills.

## 9. Trust

| ID | Requirement |
|---|---|
| `SIG-1` | Must sign the exe and the installer in `release.yml`, with the key in GitHub Secrets or a cloud signing service, never in the repository. |
| `SIG-2` | Must timestamp signatures so they stay valid after the certificate expires. |
| `SIG-3` | Must fail the release if a file is unsigned. |
| `INS-1` | Must offer the installer in Vietnamese. Inno Setup does not ship that translation; `installer/Vietnamese.isl` is the community file from its source repository, checked against the English messages. |
| `FMT-1` | Must document the journal, preset and workspace formats and keep reading them in later versions. See [11-file-formats.md](11-file-formats.md). |

### One-click update

| ID | Requirement |
|---|---|
| `UPD-1` | Must ask GitHub for the latest release when the app starts and on *Check now* in Settings, in the background. The request carries nothing but the program's name. A failed check on start is shown in Settings only. |
| `UPD-2` | Must offer only a version `X.Y.Z` that is newer and whose installer, portable exe and `SHA256SUMS.txt` are all uploaded. |
| `UPD-3` | Must download and install only after the user clicked *Update*, and must ask first when files are open, because the window closes. |
| `UPD-4` | Must build the download addresses itself, use HTTPS only, and discard a file that does not match `SHA256SUMS.txt` before it is written to disk. |
| `UPD-5` | Must not update while a run changes files, in any window or `srs`: the update takes the run lock and keeps it until the app has closed. |
| `UPD-6` | Must update an installed copy with the installer (its choices stay as they are) and a portable copy by exchanging the exe, and open the new version. When something fails, the old version stays in place. |
| `UPD-7` | Must have a switch in Settings that stops the check on start. |
| `UPD-8` | Must publish the installer and the portable exe also as `SmartRenameStudio-X.Y.Z-setup.exe` and `-portable.exe`: v0.1.0 looks for these names. The repository's old address must stay free, because v0.1.0 relies on GitHub forwarding it. |

What it protects against: a damaged or incomplete download. What it does **not** protect against: someone
who can publish releases in this repository, because the sums come from the same place as the files.
Only a signature closes that gap (`SIG`); once releases are signed, the app should also check the signature.

The names of the release files and `AppId` in the installer are part of this contract: changing them
cuts off every installed version from updates. Versions before `UPD` cannot update themselves.

### Switching signing on

Add two secrets to the GitHub repository (*Settings → Secrets and variables → Actions*):
`SIGN_PFX_BASE64`, the certificate with its key as a `.pfx` file in Base64, and `SIGN_PFX_PASSWORD`.
From then on each release signs both programs, the installer and the uninstaller, and fails if one is
not signed. Certificates sold today usually keep the key in the vendor's cloud or on a token
instead of a file; then only the `signtool` call in `scripts/sign.ps1` changes.

### Decisions for the project owner

| Decision | Blocks |
|---|---|
| Buy a certificate or a signing service | Signed programs; the release works without |
| Keep `src_v3.19/` in the public repository | Nothing; it can be moved to a branch at any time |

## 10. Out of scope

Moving between drives, renaming inside archives, cloud drives' own APIs, editing metadata, macOS and
Linux builds for users, updates that install without being asked (`UPD-3`).
