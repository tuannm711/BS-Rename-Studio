//! Workspace files (`*.srsw`, JSON). A workspace stores the folders/files the
//! user added and the rules — never file contents. Opening a workspace rescans.

use crate::lang::{tr, trs};
use crate::mapping::{CsvOptions, MappingConfig};
use crate::rules::Rule;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Mode {
    #[default]
    Quick,
    Advanced,
    Mapping,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct MappingSource {
    pub path: PathBuf,
    pub sheet: Option<String>,
    pub header_row: usize,
    pub csv: CsvOptions,
    pub config: MappingConfig,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkspaceFile {
    pub schema_version: u32,
    pub name: String,
    pub inputs: Vec<PathBuf>,
    pub mode: Mode,
    pub quick_rule: Option<Rule>,
    pub quick_numbering: Option<Rule>,
    pub advanced_rules: Vec<Rule>,
    pub mapping: Option<MappingSource>,
}

impl Default for WorkspaceFile {
    fn default() -> Self {
        WorkspaceFile { schema_version: SCHEMA_VERSION, name: tr("Workspace mới", "New workspace").into(), inputs: vec![], mode: Mode::Quick, quick_rule: None, quick_numbering: None, advanced_rules: vec![], mapping: None }
    }
}

impl WorkspaceFile {
    pub fn load(p: &Path) -> Result<WorkspaceFile, String> {
        let text = std::fs::read_to_string(p).map_err(|e| trs(format!("Không đọc được workspace: {e}"), format!("Cannot read the workspace: {e}")))?;
        // The version comes first: a newer file can hold rules this version cannot parse.
        let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| trs(format!("Workspace hỏng: {e}"), format!("Damaged workspace: {e}")))?;
        match v.get("schema_version").and_then(|n| n.as_u64()) {
            Some(n) if n != SCHEMA_VERSION as u64 => return Err(trs(format!("Phiên bản workspace {n} không được hỗ trợ"), format!("Workspace format {n} is not supported; it was made by a newer version"))),
            _ => {}
        }
        serde_json::from_value(v).map_err(|e| trs(format!("Workspace hỏng: {e}"), format!("Damaged workspace: {e}")))
    }

    /// The rules a run of this workspace uses (none for a spreadsheet mapping).
    pub fn active_rules(&self) -> Vec<Rule> {
        match self.mode {
            Mode::Quick => {
                // Numbering on its own is not followed by a second number.
                let number = self.quick_numbering.iter().filter(|_| !matches!(self.quick_rule, Some(Rule { kind: crate::rules::RuleKind::Numbering { .. }, .. })));
                self.quick_rule.iter().chain(number).cloned().collect()
            }
            Mode::Advanced => self.advanced_rules.clone(),
            Mode::Mapping => Vec::new(),
        }
    }

    pub fn save(&self, p: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = p.with_extension("srsw.tmp");
        std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, p).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::RuleKind;

    #[test]
    fn roundtrip() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("w.srsw");
        let w = WorkspaceFile {
            name: "Ảnh Huế".into(),
            inputs: vec![PathBuf::from("D:\\Ảnh")],
            mode: Mode::Advanced,
            advanced_rules: vec![Rule::new(1, RuleKind::default_template())],
            ..Default::default()
        };
        w.save(&p).unwrap();
        assert_eq!(WorkspaceFile::load(&p).unwrap(), w);
        std::fs::write(&p, "{\"schema_version\":7}").unwrap();
        assert!(WorkspaceFile::load(&p).is_err());
    }
}
