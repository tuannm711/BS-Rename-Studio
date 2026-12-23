//! The one pipeline shared by preview and execution.
//!
//! `compute` evaluates names (rules or mapping), checks extension changes,
//! validates the whole batch against the disk and builds the plan. The review
//! screen executes exactly `Preview::proposals` with `Preview::plan` rebuilt on
//! fresh disk state — there is no second implementation of naming.

use crate::mapping::MappingOutput;
use crate::metadata::MetadataRecord;
use crate::model::{FileEntry, NameParts};
use crate::plan::{self, Check, DiskView, Plan, Proposal};
use crate::rules::{Compiled, FileCtx, Outcome, Rule, RuleError, StepTrace};
use crate::template::TimePolicy;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    Unchanged,
    Ok,
    Warning,
    Error,
    Pending,
    Skipped,
    Excluded,
}

impl Status {
    /// Stable name for scripts.
    pub fn code(self) -> &'static str {
        match self {
            Status::Unchanged => "unchanged",
            Status::Ok => "ok",
            Status::Warning => "warning",
            Status::Error => "error",
            Status::Pending => "pending",
            Status::Skipped => "skipped",
            Status::Excluded => "excluded",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: u64,
    pub new_name: String,
    pub status: Status,
    pub code: &'static str,
    pub vi: String,
    pub en: String,
    pub chain: bool,
    pub via_temp: bool,
    pub case_only: bool,
    pub steps: Vec<StepTrace>,
    pub source_row: Option<usize>,
    /// Folder the file moves to; `None` when it stays where it is.
    pub dest_dir: Option<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Counts {
    pub total: usize,
    pub ok: usize,
    pub warning: usize,
    pub error: usize,
    pub pending: usize,
    pub skipped: usize,
    pub unchanged: usize,
    pub excluded: usize,
    pub via_temp: usize,
    /// Files that change folder.
    pub moving: usize,
}

impl Counts {
    /// Files that will actually be renamed or moved.
    pub fn changes(&self) -> usize {
        self.ok + self.warning
    }
}

pub enum Source<'a> {
    Rules(&'a [Rule]),
    Mapping(&'a MappingOutput),
}

#[derive(Debug, Clone, Copy)]
pub struct Options {
    pub time_policy: TimePolicy,
    pub allow_ext_change: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Preview {
    pub rows: Vec<Row>,
    pub proposals: Vec<Proposal>,
    pub plan: Plan,
    pub counts: Counts,
    /// Folders the run will create.
    pub new_dirs: Vec<PathBuf>,
    pub rule_error: Option<RuleError>,
}

impl Preview {
    pub fn row(&self, id: u64) -> Option<&Row> {
        self.rows.iter().find(|r| r.id == id)
    }
}

fn row(id: u64, name: String, status: Status) -> Row {
    Row { id, new_name: name, status, code: "", vi: String::new(), en: String::new(), chain: false, via_temp: false, case_only: false, steps: vec![], source_row: None, dest_dir: None }
}

pub fn compute(files: &[FileEntry], excluded: &HashSet<u64>, meta: &HashMap<u64, MetadataRecord>, source: Source, opts: Options, disk: &dyn DiskView) -> Preview {
    let mut out = Preview::default();
    let mut moves_files = false;
    // 1. evaluate names
    let mut rows: Vec<Row> = match source {
        Source::Rules(rules) => {
            let compiled = match Compiled::new(rules) {
                Ok(c) => c,
                Err(e) => {
                    out.rule_error = Some(e);
                    out.rows = files.iter().map(|f| row(f.id, f.name(), if excluded.contains(&f.id) { Status::Excluded } else { Status::Unchanged })).collect();
                    out.counts = count(&out.rows);
                    return out;
                }
            };
            let active: Vec<&FileEntry> = files.iter().filter(|f| !excluded.contains(&f.id)).collect();
            let ctxs: Vec<FileCtx> = active.iter().map(|f| FileCtx { entry: f, meta: meta.get(&f.id), table: None }).collect();
            moves_files = compiled.moves_files();
            let results = compiled.eval_all(&ctxs, opts.time_policy);
            let mut by_id: HashMap<u64, crate::rules::EvalResult> = active.iter().map(|f| f.id).zip(results).collect();
            files
                .iter()
                .map(|f| {
                    if excluded.contains(&f.id) {
                        return row(f.id, f.name(), Status::Excluded);
                    }
                    let r = by_id.remove(&f.id).expect("evaluated");
                    let mut x = match r.outcome {
                        Outcome::Name(n) => {
                            let mut x = row(f.id, n, Status::Ok);
                            x.dest_dir = r.dest.filter(|d| crate::names::fold_path(d) != crate::names::fold_path(f.parent()));
                            if let Some((vi, en)) = r.warnings.first() {
                                x.status = Status::Warning;
                                x.code = "RULE_WARNING";
                                x.vi = vi.clone();
                                x.en = en.clone();
                            }
                            x
                        }
                        Outcome::Pending => {
                            let mut x = row(f.id, f.name(), Status::Pending);
                            x.vi = "Đang đọc metadata…".into();
                            x.en = "Reading metadata…".into();
                            x
                        }
                        Outcome::Skip { vi, en } => Row { vi, en, code: "SKIPPED", ..row(f.id, f.name(), Status::Skipped) },
                        Outcome::Error { code, vi, en } => Row { vi, en, code, ..row(f.id, f.name(), Status::Error) },
                    };
                    x.steps = r.steps;
                    x
                })
                .collect()
        }
        Source::Mapping(m) => files
            .iter()
            .map(|f| {
                if excluded.contains(&f.id) {
                    return row(f.id, f.name(), Status::Excluded);
                }
                if let Some((code, vi, en)) = m.file_errors.get(&f.id) {
                    return Row { code, vi: vi.clone(), en: en.clone(), ..row(f.id, f.name(), Status::Error) };
                }
                match m.targets.get(&f.id) {
                    Some((n, src)) => Row { source_row: Some(*src), ..row(f.id, n.clone(), Status::Ok) },
                    None => Row { vi: "Không có trong bảng".into(), en: "Not in the table".into(), ..row(f.id, f.name(), Status::Unchanged) },
                }
            })
            .collect(),
    };

    // A pipeline with a move step works on files only: the paths of the files inside a
    // folder would change under it if the folder were renamed in the same run.
    if moves_files {
        for (r, f) in rows.iter_mut().zip(files).filter(|(r, f)| f.is_dir && matches!(r.status, Status::Ok | Status::Warning) && r.new_name != f.name()) {
            *r = Row {
                code: "MOVE_FILES_ONLY",
                vi: "Không đổi tên thư mục trong cùng lần chạy có bước “Chuyển vào thư mục”".into(),
                en: "Folders cannot be renamed in a run that moves files into folders".into(),
                ..row(f.id, r.new_name.clone(), Status::Error)
            };
        }
    }

    // 2. unchanged + extension policy
    let pos: HashMap<u64, usize> = files.iter().enumerate().map(|(i, f)| (f.id, i)).collect();
    for r in rows.iter_mut() {
        if !matches!(r.status, Status::Ok | Status::Warning) {
            continue;
        }
        let f = &files[pos[&r.id]];
        if r.new_name == f.name() && r.dest_dir.is_none() {
            if r.status == Status::Ok {
                r.status = Status::Unchanged;
            }
            continue;
        }
        if !f.is_dir {
            let old_ext = f.parts().ext.unwrap_or_default().to_lowercase();
            let new_ext = NameParts::split(&r.new_name, false).ext.unwrap_or_default().to_lowercase();
            if old_ext != new_ext {
                if !opts.allow_ext_change {
                    r.status = Status::Error;
                    r.code = "EXT_CHANGE_BLOCKED";
                    r.vi = format!("Đổi phần mở rộng .{old_ext} → .{new_ext} đang bị tắt trong Cài đặt");
                    r.en = format!("Changing .{old_ext} → .{new_ext} is disabled in Settings");
                } else {
                    r.status = Status::Warning;
                    r.code = "EXT_CHANGED";
                    r.vi = format!("Đổi phần mở rộng .{old_ext} → .{new_ext} — file có thể không mở được");
                    r.en = format!("Extension .{old_ext} → .{new_ext} — the file may not open");
                }
            }
        }
    }

    // 3. batch validation (only rows that would change)
    let idx: Vec<usize> = rows.iter().enumerate().filter(|(_, r)| matches!(r.status, Status::Ok | Status::Warning)).map(|(i, _)| i).collect();
    let props: Vec<Proposal> = idx
        .iter()
        .map(|&i| {
            let f = &files[pos[&rows[i].id]];
            Proposal { id: f.id, source: f.path.clone(), new_name: rows[i].new_name.clone(), is_dir: f.is_dir, dest_dir: rows[i].dest_dir.clone() }
        })
        .collect();
    let checks = plan::validate(&props, disk);
    let mut valid = Vec::new();
    for ((&i, p), c) in idx.iter().zip(&props).zip(checks) {
        let r = &mut rows[i];
        match c {
            Check::Unchanged => r.status = Status::Unchanged,
            Check::Error { code, vi, en } => {
                r.status = Status::Error;
                r.code = code;
                r.vi = vi;
                r.en = en;
            }
            Check::Ok { case_only, chain } => {
                r.case_only = case_only;
                r.chain = chain;
                if case_only && r.status == Status::Ok {
                    r.status = Status::Warning;
                    r.code = "CASE_ONLY";
                    r.vi = "Chỉ khác hoa/thường — đổi qua tên tạm".into();
                    r.en = "Case-only change — done via a temporary name".into();
                }
                valid.push(p.clone());
            }
        }
    }
    // 4. plan (to know which rows go through a temporary name)
    out.plan = plan::build_plan(&valid, disk, "prev");
    out.new_dirs = out.plan.new_folders();
    let temps = out.plan.temp_items();
    for r in rows.iter_mut() {
        if temps.contains(&r.id) {
            r.via_temp = true;
        }
    }
    out.proposals = valid;
    out.counts = count(&rows);
    out.rows = rows;
    out
}

fn count(rows: &[Row]) -> Counts {
    let mut c = Counts { total: rows.len(), ..Default::default() };
    for r in rows {
        match r.status {
            Status::Ok => c.ok += 1,
            Status::Warning => c.warning += 1,
            Status::Error => c.error += 1,
            Status::Pending => c.pending += 1,
            Status::Skipped => c.skipped += 1,
            Status::Unchanged => c.unchanged += 1,
            Status::Excluded => c.excluded += 1,
        }
        if r.via_temp {
            c.via_temp += 1;
        }
        if r.dest_dir.is_some() && matches!(r.status, Status::Ok | Status::Warning) {
            c.moving += 1;
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::FakeDisk;
    use crate::rules::{RuleKind, Target};
    use std::path::PathBuf;

    fn fe(id: u64, name: &str) -> FileEntry {
        FileEntry::new(id, PathBuf::from(format!("C:\\r\\{name}")), PathBuf::from("C:\\r"), false, 1, None, None)
    }

    #[test]
    fn pipeline_statuses() {
        let files = vec![fe(1, "a.JPG"), fe(2, "b.jpg"), fe(3, "c.png"), fe(4, "keep.txt"), fe(5, "x.jpg")];
        let disk = FakeDisk::new(files.iter().map(|f| f.path.clone()).chain([PathBuf::from("C:\\r\\B.jpg")]));
        let rules = vec![crate::rules::Rule::new(1, RuleKind::FindReplace { find: "png".into(), replace: "jpg".into(), case_sensitive: false, regex: false, first_only: false, target: Target::Ext }),
            crate::rules::Rule::new(2, RuleKind::Case { mode: crate::rules::CaseMode::Upper, target: Target::Stem })];
        let mut excl = HashSet::new();
        excl.insert(5);
        let opts = Options { time_policy: TimePolicy::AsRecorded, allow_ext_change: false };
        let p = compute(&files, &excl, &HashMap::new(), Source::Rules(&rules), opts, &disk);
        let st = |id| p.row(id).unwrap().status;
        assert_eq!(st(1), Status::Warning);
        assert_eq!(p.row(2).unwrap().code, "CASE_ONLY");
        assert_eq!(st(3), Status::Error);
        assert_eq!(p.row(3).unwrap().code, "EXT_CHANGE_BLOCKED");
        assert_eq!(st(5), Status::Excluded);
        let opts = Options { allow_ext_change: true, ..opts };
        let p = compute(&files, &excl, &HashMap::new(), Source::Rules(&rules), opts, &disk);
        assert_eq!(p.row(3).unwrap().status, Status::Warning);
        assert!(p.row(2).unwrap().via_temp);
    }
}
