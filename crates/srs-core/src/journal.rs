//! Durable run journal: one JSON object per line, flushed to disk (`FlushFileBuffers`)
//! before every file-system step. A truncated last line (power loss) is tolerated.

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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunHeader {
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

/// Read a journal. Lines that fail to parse at the end are ignored (torn write);
/// a broken line in the middle is an error.
pub fn read(path: &Path) -> io::Result<(RunHeader, Vec<Record>)> {
    let f = File::open(path)?;
    let lines: Vec<String> = BufReader::new(f).lines().collect::<Result<_, _>>()?;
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
            Err(e) => return Err(io::Error::new(io::ErrorKind::InvalidData, format!("dòng {} hỏng: {e}", i + 1))),
        }
    }
    let mut it = recs.into_iter();
    match it.next() {
        Some(Record::Run(h)) => Ok((*h, it.collect())),
        _ => Err(io::Error::new(io::ErrorKind::InvalidData, "thiếu phần đầu nhật ký")),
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
}
