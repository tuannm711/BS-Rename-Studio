//! Persisted settings (`%APPDATA%\SmartRename\settings.json`). Nothing here sends
//! data anywhere; unknown or missing fields fall back to defaults.

use crate::rules::UnicodeForm;
use crate::template::TimePolicy;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Language {
    #[default]
    Vi,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Theme {
    #[default]
    Light,
    Dark,
    System,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecentWorkspace {
    pub name: String,
    pub path: PathBuf,
    pub files: usize,
    pub opened: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: Language,
    pub theme: Theme,
    /// Index into the accent palette (0 violet, 1 blue, 2 teal, 3 rose, 4 orange).
    pub accent: usize,
    pub reopen_last: bool,
    pub recursive: bool,
    pub skip_hidden: bool,
    pub include_folders: bool,
    pub max_files: usize,
    pub time_policy: TimePolicy,
    pub unicode_form: UnicodeForm,
    pub invalid_replacement: String,
    pub allow_gps: bool,
    pub thumbnails: bool,
    pub allow_ext_change: bool,
    pub journal_days: u32,
    /// Ask GitHub for a newer version when the app starts.
    pub check_updates: bool,
    pub last_workspace: Option<PathBuf>,
    pub recent: Vec<RecentWorkspace>,
    pub favorites: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: Language::Vi,
            theme: Theme::Light,
            accent: 0,
            reopen_last: true,
            recursive: true,
            skip_hidden: true,
            include_folders: false,
            max_files: 200_000,
            time_policy: TimePolicy::AsRecorded,
            unicode_form: UnicodeForm::Nfc,
            invalid_replacement: "_".into(),
            allow_gps: false,
            thumbnails: true,
            allow_ext_change: false,
            journal_days: 90,
            check_updates: true,
            last_workspace: None,
            recent: Vec::new(),
            favorites: Vec::new(),
        }
    }
}

impl Settings {
    pub fn path() -> PathBuf {
        crate::app_data_dir().join("settings.json")
    }

    pub fn load_from(p: &Path) -> Settings {
        std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn load() -> Settings {
        Self::load_from(&Self::path())
    }

    /// Atomic save: write a temp file, then replace.
    pub fn save_to(&self, p: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = p.with_extension("json.tmp");
        std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, p).map_err(|e| e.to_string())
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(&Self::path())
    }

    pub fn push_recent(&mut self, name: &str, path: &Path, files: usize) {
        self.recent.retain(|r| r.path != path);
        self.recent.insert(0, RecentWorkspace { name: name.into(), path: path.to_path_buf(), files, opened: chrono::Local::now().format("%d/%m/%Y %H:%M").to_string() });
        self.recent.truncate(8);
        self.last_workspace = Some(path.to_path_buf());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_defaults() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("settings.json");
        assert_eq!(Settings::load_from(&p), Settings::default());
        let mut s = Settings { language: Language::En, accent: 2, ..Default::default() };
        s.push_recent("A", Path::new("C:\\a.srsw"), 3);
        s.save_to(&p).unwrap();
        assert_eq!(Settings::load_from(&p), s);
        std::fs::write(&p, "{\"accent\":4}").unwrap();
        let s2 = Settings::load_from(&p);
        assert_eq!(s2.accent, 4);
        assert_eq!(s2.journal_days, 90);
    }
}
