//! Metadata engine: read-only, pure Rust, one provider per family.
//!
//! Every provider runs inside `catch_unwind` and returns a record with a status,
//! so a corrupt or hostile file can never crash the application. Values keep
//! their type; dates without a time-zone are flagged instead of guessed.

mod audio;
mod exif_img;
mod office;
mod pdf;
mod video;

use crate::lang::tr;
use crate::model::{FileEntry, FileKind};
use crate::template::trim_float;
use chrono::{DateTime, Local, NaiveDateTime, Utc};
use std::time::SystemTime;

#[derive(Debug, Clone, PartialEq)]
pub enum MetaValue {
    Text(String),
    Int(i64),
    Float(f64),
    DateTime { dt: NaiveDateTime, offset_min: Option<i32> },
    /// Seconds.
    Duration(f64),
    Bool(bool),
}

impl MetaValue {
    /// Human display (Explorer). Uses ':' freely; never used inside file names.
    pub fn display(&self) -> String {
        match self {
            MetaValue::Text(s) => s.clone(),
            MetaValue::Int(n) => n.to_string(),
            MetaValue::Float(x) => trim_float(*x),
            MetaValue::Bool(b) => b.to_string(),
            MetaValue::DateTime { dt, offset_min } => {
                let base = dt.format("%Y-%m-%d %H:%M:%S").to_string();
                match offset_min {
                    Some(o) => {
                        let sign = if *o < 0 { '-' } else { '+' };
                        format!("{base} {sign}{:02}:{:02}", o.abs() / 60, o.abs() % 60)
                    }
                    None => base,
                }
            }
            MetaValue::Duration(s) => {
                let t = s.round() as i64;
                if t >= 3600 {
                    format!("{}:{:02}:{:02}", t / 3600, (t % 3600) / 60, t % 60)
                } else {
                    format!("{}:{:02}", t / 60, t % 60)
                }
            }
        }
    }

    pub fn type_label(&self) -> &'static str {
        match self {
            MetaValue::Text(_) => tr("văn bản", "text"),
            MetaValue::Int(_) => tr("số nguyên", "integer"),
            MetaValue::Float(_) => tr("số thực", "number"),
            MetaValue::Bool(_) => tr("đúng/sai", "yes/no"),
            MetaValue::DateTime { offset_min: None, .. } => tr("ngày giờ · không rõ múi giờ", "date and time · unknown time zone"),
            MetaValue::DateTime { .. } => tr("ngày giờ", "date and time"),
            MetaValue::Duration(_) => tr("thời lượng", "duration"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MetaField {
    /// Canonical key used in templates, e.g. `Exif.DateTaken`.
    pub key: String,
    /// Raw tag / box / property name from the file format.
    pub raw_key: String,
    /// Parser and section, e.g. `EXIF · Exif IFD`.
    pub source: String,
    pub value: MetaValue,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ReadStatus {
    /// Everything the provider understood was read.
    Ok,
    /// Only file-system information: no reader for this type.
    Unsupported,
    /// The format reader failed (corrupt, encrypted, locked…). File-system fields are still present.
    Failed(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct MetadataRecord {
    pub fields: Vec<MetaField>,
    pub status: ReadStatus,
    pub parser: &'static str,
}

impl MetadataRecord {
    pub fn get(&self, key: &str) -> Option<&MetaValue> {
        self.fields.iter().find(|f| f.key == key).map(|f| &f.value)
    }
    pub fn field(&self, key: &str) -> Option<&MetaField> {
        self.fields.iter().find(|f| f.key == key)
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MetaOptions {
    pub allow_gps: bool,
}

/// Collector used by providers.
pub(crate) struct Sink {
    pub fields: Vec<MetaField>,
}

impl Sink {
    pub fn push(&mut self, key: &str, raw: &str, source: &str, value: MetaValue) {
        if let MetaValue::Text(s) = &value {
            let t = s.trim_matches(|c: char| c.is_whitespace() || c == '\0');
            if t.is_empty() {
                return;
            }
            let value = MetaValue::Text(t.to_string());
            self.push_raw(key, raw, source, value);
            return;
        }
        self.push_raw(key, raw, source, value);
    }
    fn push_raw(&mut self, key: &str, raw: &str, source: &str, value: MetaValue) {
        if self.fields.iter().any(|f| f.key == key) {
            return;
        }
        let note = match &value {
            MetaValue::DateTime { offset_min: None, .. } => Some(tr("không rõ múi giờ", "unknown time zone").to_string()),
            _ => None,
        };
        self.fields.push(MetaField { key: key.into(), raw_key: raw.into(), source: source.into(), value, note });
    }
}

fn sys_to_local(t: SystemTime) -> MetaValue {
    let dt: DateTime<Local> = t.into();
    MetaValue::DateTime { dt: dt.naive_local(), offset_min: Some(dt.offset().local_minus_utc() / 60) }
}

fn sys_to_utc(t: SystemTime) -> MetaValue {
    let dt: DateTime<Utc> = t.into();
    MetaValue::DateTime { dt: dt.naive_utc(), offset_min: Some(0) }
}

/// File-system fields; no I/O beyond what the scan already collected.
pub fn file_fields(e: &FileEntry) -> Vec<MetaField> {
    let mut s = Sink { fields: Vec::new() };
    let parts = e.parts();
    let src = tr("Hệ thống file", "File system");
    s.push("File.Name", "Name", src, MetaValue::Text(e.name()));
    s.push("File.BaseName", "BaseName", src, MetaValue::Text(parts.stem.clone()));
    if let Some(x) = &parts.ext {
        s.push("File.Ext", "Extension", src, MetaValue::Text(x.clone()));
    }
    let parent = e.parent().file_name().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    s.push("File.Parent", "Parent", src, MetaValue::Text(parent));
    s.push("File.RelativeDir", "RelativeDir", src, MetaValue::Text(e.rel_dir()));
    if !e.is_dir {
        s.push("File.Size", "Length", src, MetaValue::Int(e.size as i64));
    }
    if let Some(m) = e.modified {
        s.push("File.Modified", "LastWriteTime", "Windows", sys_to_local(m));
        s.push("File.ModifiedUtc", "LastWriteTimeUtc", "Windows", sys_to_utc(m));
    }
    if let Some(c) = e.created {
        s.push("File.Created", "CreationTime", "Windows", sys_to_local(c));
    }
    s.fields
}

/// Read all metadata for one entry. Never panics.
/// Read many files on all cores.
pub fn read_all(files: &[FileEntry], opts: MetaOptions) -> std::collections::HashMap<u64, MetadataRecord> {
    use rayon::prelude::*;
    files.par_iter().map(|f| (f.id, read(f, opts))).collect()
}

pub fn read(e: &FileEntry, opts: MetaOptions) -> MetadataRecord {
    let mut fields = file_fields(e);
    let path = e.path.clone();
    let kind = e.kind;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> (Result<Vec<MetaField>, String>, &'static str) {
        let mut sink = Sink { fields: Vec::new() };
        let r = match kind {
            FileKind::Image => (exif_img::read(&path, &mut sink, opts), "kamadak-exif + imagesize"),
            FileKind::Audio => (audio::read(&path, &mut sink), "lofty"),
            FileKind::Video => (video::read(&path, &mut sink), "srs-video (MP4/MOV/MKV/AVI)"),
            FileKind::Pdf => (pdf::read(&path, &mut sink), "lopdf"),
            FileKind::Office => (office::read(&path, &mut sink), "zip + quick-xml (OOXML)"),
            FileKind::Folder | FileKind::Other => return (Err("__unsupported".into()), tr("hệ thống file", "file system")),
        };
        (r.0.map(|_| sink.fields), r.1)
    }));
    match result {
        Ok((Ok(more), parser)) => {
            fields.extend(more);
            MetadataRecord { fields, status: ReadStatus::Ok, parser }
        }
        Ok((Err(msg), parser)) if msg == "__unsupported" => MetadataRecord { fields, status: ReadStatus::Unsupported, parser },
        Ok((Err(msg), parser)) => MetadataRecord { fields, status: ReadStatus::Failed(msg), parser },
        Err(_) => MetadataRecord { fields, status: ReadStatus::Failed(tr("Bộ đọc gặp lỗi nội bộ với file này", "The reader failed on this file").into()), parser: "?" },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    pub(crate) fn entry(path: std::path::PathBuf) -> FileEntry {
        let md = std::fs::metadata(&path).unwrap();
        FileEntry::new(1, path.clone(), path.parent().unwrap().to_path_buf(), false, md.len(), md.modified().ok(), md.created().ok())
    }

    #[test]
    fn corrupt_files_do_not_crash() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["bad.jpg", "bad.mp3", "bad.mp4", "bad.mkv", "bad.avi", "bad.pdf", "bad.docx", "empty.jpg"] {
            let p = dir.path().join(name);
            let mut f = std::fs::File::create(&p).unwrap();
            if name != "empty.jpg" {
                f.write_all(b"\x00\x01garbage-not-a-real-file\xff\xd8\xff\x00\x00\x00\x08moov").unwrap();
            }
            drop(f);
            let r = read(&entry(p), MetaOptions::default());
            assert!(r.get("File.Name").is_some());
            assert!(matches!(r.status, ReadStatus::Failed(_) | ReadStatus::Ok), "{name}: {:?}", r.status);
        }
    }

    #[test]
    fn unsupported_has_file_fields() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("notes.txt");
        std::fs::write(&p, "hi").unwrap();
        let r = read(&entry(p), MetaOptions::default());
        assert_eq!(r.status, ReadStatus::Unsupported);
        assert_eq!(r.get("File.BaseName"), Some(&MetaValue::Text("notes".into())));
        assert_eq!(r.get("File.Size"), Some(&MetaValue::Int(2)));
    }
}
