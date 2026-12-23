//! Smart Rename Studio — core engine.
//!
//! Everything that decides *what* a file will be called and *how* it is renamed
//! lives here, with no UI dependency. The GUI (`srs-app`) and the tests call the
//! very same functions, so preview and execution can never disagree.
//!
//! Module map:
//! - [`model`]      file entries, kinds and name splitting
//! - [`names`]      Windows naming rules (invalid chars, reserved names, case folding)
//! - [`template`]   `{Namespace.Key[:Format][|Fallback]}` parser + evaluator
//! - [`metadata`]   pure-Rust metadata readers (EXIF, audio, video, PDF, Office, file system)
//! - [`rules`]      rule definitions and the rule pipeline with a per-step trace
//! - [`preview`]    one function that turns files + rules (or a mapping) into proposals
//! - [`plan`]       batch validation and the safe execution plan (chains, cycles, temp names)
//! - [`fsops`]      Windows file identity and no-overwrite rename primitive
//! - [`journal`]    durable JSONL journal (fsync per step)
//! - [`batch`]      last checks between a preview and its execution
//! - [`lock`]       one executing run at a time, across processes
//! - [`exec`]       executor with per-unit rollback
//! - [`history`]    run listing, disk reconciliation, conditional undo and resume
//! - [`mapping`]    Excel/CSV import, exact matching and report export
//! - [`preset`]     preset library (built-in + user JSON)
//! - [`settings`]   persisted settings
//! - [`workspace`]  workspace files
//! - [`scan`]       folder scanning

pub mod batch;
pub mod exec;
pub mod fsops;
pub mod history;
pub mod journal;
pub mod lang;
pub mod lock;
pub mod mapping;
pub mod metadata;
pub mod model;
pub mod names;
pub mod plan;
pub mod preset;
pub mod preview;
pub mod rules;
pub mod scan;
pub mod settings;
pub mod template;
pub mod thumb;
pub mod workspace;

/// Application data folder (`%APPDATA%\SmartRename`), created on demand.
pub fn app_data_dir() -> std::path::PathBuf {
    let base = std::env::var_os("SRS_DATA_DIR")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("APPDATA").map(|p| std::path::PathBuf::from(p).join("SmartRename")))
        .unwrap_or_else(|| std::env::temp_dir().join("SmartRename"));
    let _ = std::fs::create_dir_all(&base);
    base
}
#[doc(hidden)]
pub mod testdata;
