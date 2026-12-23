//! Durable run journal: one JSON object per line, flushed to disk (`FlushFileBuffers`)
//! before every file-system step. A truncated last line (power loss) is tolerated.

use crate::lang::{tr, trs};
use crate::fsops::FileIdentity;
use crate::plan::{Plan, Step, Unit};
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunKind {
    Rename,
    Undo,
    Resume,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JItem {
    pub id: u64,
    pub from: PathBuf,
    pub to: PathBuf,
    pub identity: Option<FileIdentity>,
    pub size: u64,
    /// Modification time in nanoseconds since the Unix epoch, when known.
    pub mtime_ns: Option<i64>,
}

/// Journal format. Version 1 is the format of the development builds, which had no
/// version field. Version 2 adds the folder steps and their records.
pub const SCHEMA_VERSION: u32 = 2;

fn first_version() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunHeader {
    #[serde(default = "first_version")]
    pub schema_version: u32,
    pub run_id: String,
    pub kind: RunKind,
    pub created: String,
    pub label: String,
    pub workspace: String,
    pub rule_summary: String,
    pub source_run: Option<String>,
    pub items: Vec<JItem>,
    pub steps: Vec<Step>,
    pub units: Vec<Unit>,
}

impl RunHeader {
    pub fn plan(&self) -> Plan {
        Plan { steps: self.steps.clone(), units: self.units.clone() }
    }
    pub fn item(&self, id: u64) -> Option<&JItem> {
        self.items.iter().find(|i| i.id == id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reconciled {
    Done,
    NotDone,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t")]
pub enum Record {
    Run(Box<RunHeader>),
    Intent { step: usize },
    Done { step: usize },
    Fail { step: usize, error: String },
    RollbackIntent { step: usize },
    RollbackDone { step: usize },
    RollbackFail { step: usize, error: String },
    SkipUnit { unit: usize, reason: String },
    /// The folder was created by this run.
    Made { step: usize, identity: Option<FileIdentity> },
    /// The folder was already there, so this run did not create it.
    Existed { step: usize },
    /// A folder that should have been removed holds something and stays.
    Kept { step: usize },
    Reconcile { step: usize, state: Reconciled },
    End { status: String, finished: String },
}

pub struct Journal {
    file: File,
    pub path: PathBuf,
}

impl Journal {
    pub fn create(dir: &Path, header: RunHeader) -> io::Result<Journal> {
        std::fs::create_dir_all(dir)?;
        let path = dir.join(format!("{}.jsonl", header.run_id));
        let file = OpenOptions::new().create_new(true).write(true).open(&path)?;
        let mut j = Journal { file, path };
        j.append(&Record::Run(Box::new(header)), true)?;
        Ok(j)
    }

    pub fn open_append(path: &Path) -> io::Result<Journal> {
        let file = OpenOptions::new().append(true).open(path)?;
        Ok(Journal { file, path: path.to_path_buf() })
    }

    pub fn append(&mut self, rec: &Record, sync: bool) -> io::Result<()> {
        let mut line = serde_json::to_string(rec).map_err(io::Error::other)?;
        line.push('\n');
        self.file.write_all(line.as_bytes())?;
        if sync {
            self.file.sync_data()?;
        }
        Ok(())
    }

    pub fn sync(&mut self) -> io::Result<()> {
        self.file.sync_data()
    }
}

/// Refuse a journal written by a newer version before trying to understand it.
fn check_version(first_line: &str) -> io::Result<()> {
    let v = serde_json::from_str::<serde_json::Value>(first_line).ok().and_then(|v| v.get("schema_version").and_then(|v| v.as_u64()));
    match v {
        Some(v) if v > SCHEMA_VERSION as u64 => Err(io::Error::new(
            io::ErrorKind::Unsupported,
            trs(format!("Nhật ký do phiên bản mới hơn ghi (định dạng {v}) — hãy cập nhật ứng dụng"), format!("Written by a newer version (format {v}) — update the app")),
        )),
        _ => Ok(()),
    }
}

/// Read a journal. Lines that fail to parse at the end are ignored (torn write);
/// a broken line in the middle is an error.
pub fn read(path: &Path) -> io::Result<(RunHeader, Vec<Record>)> {
    let f = File::open(path)?;
    let lines: Vec<String> = BufReader::new(f).lines().collect::<Result<_, _>>()?;
    if let Some(first) = lines.first() {
        check_version(first)?;
    }
    let mut recs = Vec::new();
    let n = lines.len();
    for (i, l) in lines.iter().enumerate() {
        if l.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<Record>(l) {
            Ok(r) => recs.push(r),
            Err(e) if i + 1 == n => {
                let _ = e; // torn last line
            }
            Err(e) => return Err(io::Error::new(io::ErrorKind::InvalidData, trs(format!("dòng {} hỏng: {e}", i + 1), format!("line {} is damaged: {e}", i + 1)))),
        }
    }
    let mut it = recs.into_iter();
    match it.next() {
        Some(Record::Run(h)) => Ok((*h, it.collect())),
        _ => Err(io::Error::new(io::ErrorKind::InvalidData, tr("thiếu phần đầu nhật ký", "the journal header is missing"))),
    }
}

pub fn new_run_id() -> String {
    let now = chrono::Local::now();
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
    format!("run-{}-{:04x}", now.format("%Y%m%d-%H%M%S"), (nanos ^ std::process::id()) & 0xffff)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_torn_line() {
        let d = tempfile::tempdir().unwrap();
        let h = RunHeader {
            schema_version: SCHEMA_VERSION,
            run_id: "run-test".into(),
            kind: RunKind::Rename,
            created: "now".into(),
            label: "x".into(),
            workspace: "w".into(),
            rule_summary: "r".into(),
            source_run: None,
            items: vec![],
            steps: vec![],
            units: vec![],
        };
        let mut j = Journal::create(d.path(), h.clone()).unwrap();
        j.append(&Record::Intent { step: 0 }, true).unwrap();
        j.append(&Record::Done { step: 0 }, true).unwrap();
        drop(j);
        let p = d.path().join("run-test.jsonl");
        let mut f = OpenOptions::new().append(true).open(&p).unwrap();
        f.write_all(b"{\"t\":\"Inte").unwrap();
        drop(f);
        let (h2, recs) = read(&p).unwrap();
        assert_eq!(h2, h);
        assert_eq!(recs, vec![Record::Intent { step: 0 }, Record::Done { step: 0 }]);
    }

    #[test]
    fn versions() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x.jsonl");
        let head = |v: &str| format!("{{\"t\":\"Run\",{v}\"run_id\":\"r\",\"kind\":\"Rename\",\"created\":\"\",\"label\":\"\",\"workspace\":\"\",\"rule_summary\":\"\",\"source_run\":null,\"items\":[],\"steps\":[],\"units\":[]}}\n");
        std::fs::write(&p, head("")).unwrap();
        assert_eq!(read(&p).unwrap().0.schema_version, 1);
        std::fs::write(&p, head("\"schema_version\":2,")).unwrap();
        assert_eq!(read(&p).unwrap().0.schema_version, 2);
        std::fs::write(&p, head("\"schema_version\":3,\"new_field\":1,")).unwrap();
        assert_eq!(read(&p).unwrap_err().kind(), io::ErrorKind::Unsupported);
    }
}
