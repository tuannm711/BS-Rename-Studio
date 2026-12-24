# Project rules

BS Rename Studio: a Windows batch file renamer in Rust. `crates/srs-core` is the engine
(no UI), `crates/srs-app` is the egui app. `src_v3.19/` is the old C# source, for reference only.

The app was called Smart Rename Studio up to v0.1.0. What keeps old names on purpose, and must not be
"cleaned up": [docs/10-spec.md §1.1](docs/10-spec.md).

## Workflow (set by the project owner)

1. **Never work on `main`.** Branch off `develop`, merge back into `develop`, check that CI is
   green there, and only then merge `develop` into `main`. **Release only from `main`.**
2. **Talk to the owner in Vietnamese; write documentation in English.** Documents written before
   this rule (`docs/01`–`docs/09`) are in Vietnamese; new sections and new files are in English.
3. **Never make the same mistake twice.** Read [docs/07-lesson-learned.md](docs/07-lesson-learned.md)
   before starting, and record every problem you hit there: problem, cause, fix, lesson.

## Before changing code

- Plan and requirements: [docs/10-spec.md](docs/10-spec.md). Architecture: [docs/03-kien-truc.md](docs/03-kien-truc.md).
- Safety rules that no change may break: never overwrite; journal and fsync before every
  file-system step; conditional undo; interrupted runs are locked until reconciled; never block the UI thread.
- UI text always goes through `tr(vi, en)`.

## Checks

- Windows CI (`.github/workflows/ci.yml`) is the reference: tests, clippy `-D warnings`, a package
  build, and a real run of the app and the installer.
- On Linux, 17 `srs-core` tests fail because they use `C:\…` paths. Do not change or skip them.
  To run the app itself on Linux: `cargo run -p srs-app --features eframe/x11`.

## Releasing

1. On `develop`: set the version in `Cargo.toml`, update `CHANGELOG.md`, wait for green CI.
2. Merge `develop` into `main`, wait for green CI on `main`.
3. Tag that `main` commit `vX.Y.Z`. `release.yml` rebuilds, retests and publishes the release.
   Cloud sessions cannot push tags (L-34), so this step needs the owner.
