//! Everything the engine says must exist in English. The language is a switch for
//! the whole process, so this lives in a test program of its own.

use srs_core::metadata::{self, MetaOptions, ReadStatus};
use srs_core::model::FileEntry;
use srs_core::{lang, mapping, preset, workspace::WorkspaceFile};

/// Letters that only Vietnamese texts of this program contain.
fn vietnamese(s: &str) -> bool {
    use unicode_normalization::UnicodeNormalization;
    s.nfd().any(|c| unicode_normalization::char::is_combining_mark(c) || matches!(c, 'đ' | 'Đ'))
}

#[test]
fn no_vietnamese_in_english_mode() {
    lang::set_english(true);
    let d = tempfile::tempdir().unwrap();
    let file = |name: &str, body: &str| {
        let p = d.path().join(name);
        std::fs::write(&p, body).unwrap();
        p
    };
    let mut said = vec![WorkspaceFile::default().name];
    for p in preset::builtin() {
        said.extend([p.name, p.description]);
    }
    for body in ["{", r#"{"schema_version":9}"#, r#"{"mode":"Nope"}"#] {
        said.push(WorkspaceFile::load(&file("w.srsw", body)).unwrap_err());
    }
    for body in ["{", "[{}]", r#"{"schema_version":9}"#, r#"{"schema_version":1,"id":"a","name":"","category":"Image","rules":[]}"#] {
        said.push(preset::import_json(body).unwrap_err());
    }
    said.push(mapping::read_csv(&d.path().join("none.csv"), Default::default()).unwrap_err());
    said.push(mapping::sheet_names(&file("a.xlsx", "x")).unwrap_err());
    said.push(srs_core::journal::read(&file("run.jsonl", "")).unwrap_err().to_string());
    for (i, name) in ["a.jpg", "a.mp3", "a.mp4", "a.mkv", "a.avi", "a.pdf", "a.docx", "a.txt"].iter().enumerate() {
        let p = file(name, "this is not what the extension says");
        let m = metadata::read(&FileEntry::new(i as u64, p, d.path().into(), false, 35, Some(std::time::SystemTime::now()), None), MetaOptions { allow_gps: false });
        if let ReadStatus::Failed(e) = &m.status {
            said.push(e.clone());
        }
        said.push(m.parser.to_string());
        for f in &m.fields {
            said.extend([f.source.clone(), f.value.type_label().to_string()]);
            said.extend(f.note.clone());
        }
    }
    assert!(said.len() > 60, "{}", said.len());
    let wrong: Vec<&String> = said.iter().filter(|s| vietnamese(s)).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}
