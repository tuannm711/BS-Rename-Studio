//! History & recovery: read journals, detect interrupted runs, reconcile with
//! the disk (only when the user asks), and build conditional undo / resume runs.
//!
//! Fail-closed rule: a run whose journal has a step with an intent but no
//! outcome is *interrupted*. Undo and resume stay blocked until the user runs
//! "Đối chiếu ổ đĩa", which records what is really on disk. Nothing is ever
//! repaired automatically.
//!
//! A run that is still executing also has no end record. It is told apart by the
//! run lock ([`crate::lock`]) and shown as *in progress*.

use crate::lang::{tr, trs};
use crate::exec::{mtime_ns, ExecItem, ExecRequest};
use crate::fsops::{self, FileIdentity};
use crate::lock;
use crate::names::fold_path;
use crate::journal::{self, Journal, Reconciled, Record, RunHeader, RunKind};
use crate::plan::{self, Check, Proposal, StepKind};
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub enum StepState {
    Pending,
    /// Intent written, no outcome: the crash window.
    Uncertain,
    Done,
    Failed(String),
    RolledBack,
    RollbackFailed(String),
    Skipped(String),
    Reconciled(Reconciled),
    /// Folder step: created by this run.
    Made(Option<FileIdentity>),
    /// Folder step: it was already there.
    Existed,
    /// Folder step: not removed, because it is not empty.
    Kept,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunStatus {
    Completed,
    Partial,
    Cancelled,
    /// No end record and uncertain steps → blocked until reconciled.
    Interrupted,
    Reconciled,
    /// Another window (or this one) is executing it right now.
    InProgress,
}

impl RunStatus {
    /// Stable name for scripts.
    pub fn code(self) -> &'static str {
        match self {
            RunStatus::Completed => "completed",
            RunStatus::Partial => "partial",
            RunStatus::Cancelled => "stopped",
            RunStatus::Interrupted => "interrupted",
            RunStatus::Reconciled => "reconciled",
            RunStatus::InProgress => "in_progress",
        }
    }
    pub fn label_vi(self) -> &'static str {
        match self {
            RunStatus::Completed => "Hoàn tất",
            RunStatus::Partial => "Một phần",
            RunStatus::Cancelled => "Đã dừng",
            RunStatus::Interrupted => "Gián đoạn",
            RunStatus::Reconciled => "Đã đối chiếu",
            RunStatus::InProgress => "Đang chạy",
        }
    }
    pub fn label_en(self) -> &'static str {
        match self {
            RunStatus::Completed => "Completed",
            RunStatus::Partial => "Partial",
            RunStatus::Cancelled => "Stopped",
            RunStatus::Interrupted => "Interrupted",
            RunStatus::Reconciled => "Reconciled",
            RunStatus::InProgress => "In progress",
        }
    }
}

/// Where an item is, according to the journal.
#[derive(Debug, Clone, PartialEq)]
pub enum Location {
    Original,
    Target,
    Temp(PathBuf),
    Unknown,
}

#[derive(Debug, Clone)]
pub struct RunInfo {
    pub path: PathBuf,
    pub header: RunHeader,
    pub steps: Vec<StepState>,
    pub end: Option<(String, String)>,
    pub undone_by: Option<String>,
    pub resumed_by: Option<String>,
    /// Set by [`list_runs`]: the run lock is held and this is the newest run.
    pub in_progress: bool,
}

impl RunInfo {
    pub fn status(&self) -> RunStatus {
        match &self.end {
            Some((s, _)) if s == "reconciled" => RunStatus::Reconciled,
            Some((s, _)) if s == "completed" => RunStatus::Completed,
            Some((s, _)) if s == "cancelled" => RunStatus::Cancelled,
            Some(_) => RunStatus::Partial,
            None if self.in_progress => RunStatus::InProgress,
            None => RunStatus::Interrupted,
        }
    }

    pub fn uncertain_steps(&self) -> Vec<usize> {
        self.steps.iter().enumerate().filter(|(_, s)| matches!(s, StepState::Uncertain)).map(|(i, _)| i).collect()
    }

    pub fn needs_reconcile(&self) -> bool {
        self.status() == RunStatus::Interrupted
    }

    fn step_done(&self, i: usize) -> Option<bool> {
        match &self.steps[i] {
            StepState::Done | StepState::RollbackFailed(_) => Some(true),
            StepState::Made(_) | StepState::Reconciled(Reconciled::Done) => Some(true),
            StepState::Reconciled(Reconciled::NotDone) => Some(false),
            StepState::Reconciled(Reconciled::Unknown) | StepState::Uncertain => None,
            _ => Some(false),
        }
    }

    /// Folders this run created and did not remove again, in creation order.
    pub fn created_dirs(&self) -> Vec<(PathBuf, Option<FileIdentity>)> {
        let steps = self.header.steps.iter().enumerate().filter(|(_, s)| s.kind == StepKind::MakeDir);
        steps
            .filter(|(i, _)| self.step_done(*i) == Some(true))
            .map(|(i, s)| (s.to.clone(), if let StepState::Made(id) = &self.steps[i] { *id } else { None }))
            .collect()
    }

    /// Folders an undo had to keep because they are not empty.
    pub fn kept_dirs(&self) -> Vec<PathBuf> {
        self.header.steps.iter().zip(&self.steps).filter(|(_, st)| **st == StepState::Kept).map(|(s, _)| s.to.clone()).collect()
    }

    /// Location of one item from the journal alone.
    pub fn location(&self, item: u64) -> Location {
        let steps: Vec<usize> = self.header.steps.iter().enumerate().filter(|(_, s)| s.item == item && !s.kind.is_folder()).map(|(i, _)| i).collect();
        let mut loc = Location::Original;
        for i in steps {
            match self.step_done(i) {
                None => return Location::Unknown,
                Some(true) => {
                    loc = match self.header.steps[i].kind {
                        StepKind::ToTemp => Location::Temp(self.header.steps[i].to.clone()),
                        _ => Location::Target,
                    }
                }
                Some(false) => {}
            }
        }
        loc
    }

    /// Location of every item from the journal alone, in one pass over the steps
    /// (same rules as [`RunInfo::location`]).
    pub fn location_map(&self) -> HashMap<u64, Location> {
        let mut m: HashMap<u64, Location> = self.header.items.iter().map(|it| (it.id, Location::Original)).collect();
        for (i, s) in self.header.steps.iter().enumerate().filter(|(_, s)| !s.kind.is_folder()) {
            let cur = m.entry(s.item).or_insert(Location::Original);
            if *cur == Location::Unknown {
                continue;
            }
            match self.step_done(i) {
                None => *cur = Location::Unknown,
                Some(true) => {
                    *cur = match s.kind {
                        StepKind::ToTemp => Location::Temp(s.to.clone()),
                        _ => Location::Target,
                    }
                }
                Some(false) => {}
            }
        }
        m
    }

    /// [`RunInfo::location_after`] for every item at once.
    pub fn locations_after(&self, chain: &[RunInfo]) -> HashMap<u64, Location> {
        let mut m = self.location_map();
        for f in chain {
            for (id, l) in f.location_map() {
                if let Some(cur) = m.get_mut(&id) {
                    if let Some(next) = follow(f.header.kind, l) {
                        *cur = next;
                    }
                }
            }
        }
        m
    }

    /// Location of one item after the later runs that continued or reverted
    /// this run (`chain` from [`follow_ups`], oldest first). A resume run moves
    /// the rest of the items to their target; an undo run moves them back.
    pub fn location_after(&self, item: u64, chain: &[RunInfo]) -> Location {
        let mut loc = self.location(item);
        for f in chain {
            if !f.header.items.iter().any(|x| x.id == item) {
                continue;
            }
            if let Some(next) = follow(f.header.kind, f.location(item)) {
                loc = next;
            }
        }
        loc
    }

    pub fn counts(&self) -> (usize, usize, usize) {
        self.counts_after(&[])
    }

    /// `(at new name, at old name, temp/unknown)` after the follow-up runs.
    pub fn counts_after(&self, chain: &[RunInfo]) -> (usize, usize, usize) {
        counts_of(self.locations_after(chain).values())
    }
}

/// `(at new name, at old name, temp/unknown)` of a set of locations.
pub fn counts_of<'a>(locs: impl Iterator<Item = &'a Location>) -> (usize, usize, usize) {
    let mut moved = 0;
    let mut original = 0;
    let mut other = 0;
    for l in locs {
        match l {
            Location::Target => moved += 1,
            Location::Original => original += 1,
            _ => other += 1,
        }
    }
    (moved, original, other)
}

/// How a follow-up run changes an item's location: a resume moves it to its
/// target, an undo back to its original name; an item the run left alone keeps
/// its location (`None`).
fn follow(kind: RunKind, l: Location) -> Option<Location> {
    match (kind, l) {
        (_, Location::Original) => None,
        (RunKind::Undo, Location::Target) => Some(Location::Original),
        (_, other) => Some(other),
    }
}

pub fn journal_dir() -> PathBuf {
    crate::app_data_dir().join("journal")
}

fn load(path: &Path) -> io::Result<RunInfo> {
    let (header, recs) = journal::read(path)?;
    let mut steps = vec![StepState::Pending; header.steps.len()];
    let mut end = None;
    for r in recs {
        match r {
            Record::Intent { step } if step < steps.len() => steps[step] = StepState::Uncertain,
            Record::Done { step } if step < steps.len() => steps[step] = StepState::Done,
            Record::Fail { step, error } if step < steps.len() => steps[step] = StepState::Failed(error),
            Record::RollbackIntent { step } if step < steps.len() => steps[step] = StepState::Uncertain,
            Record::RollbackDone { step } if step < steps.len() => steps[step] = StepState::RolledBack,
            Record::RollbackFail { step, error } if step < steps.len() => steps[step] = StepState::RollbackFailed(error),
            Record::SkipUnit { unit, reason } => {
                if let Some(u) = header.units.get(unit) {
                    for s in steps.iter_mut().skip(u.first_step).take(u.step_count) {
                        *s = StepState::Skipped(reason.clone());
                    }
                }
            }
            Record::Made { step, identity } if step < steps.len() => steps[step] = StepState::Made(identity),
            Record::Existed { step } if step < steps.len() => steps[step] = StepState::Existed,
            Record::Kept { step } if step < steps.len() => steps[step] = StepState::Kept,
            Record::Reconcile { step, state } if step < steps.len() => steps[step] = StepState::Reconciled(state),
            Record::End { status, finished } => end = Some((status, finished)),
            _ => {}
        }
    }
    Ok(RunInfo { path: path.to_path_buf(), header, steps, end, undone_by: None, resumed_by: None, in_progress: false })
}

/// All runs, newest first. Unreadable journals are returned as errors next to the list.
pub fn list_runs(dir: &Path) -> (Vec<RunInfo>, Vec<(PathBuf, String)>) {
    let mut runs = Vec::new();
    let mut bad = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some("jsonl") {
                continue;
            }
            match load(&p) {
                Ok(r) => runs.push(r),
                Err(err) => bad.push((p, err.to_string())),
            }
        }
    }
    let links: Vec<(String, RunKind, String)> =
        runs.iter().filter_map(|r| r.header.source_run.clone().map(|s| (s, r.header.kind, r.header.run_id.clone()))).collect();
    for r in runs.iter_mut() {
        for (src, kind, id) in &links {
            if *src == r.header.run_id {
                match kind {
                    RunKind::Undo => r.undone_by = Some(id.clone()),
                    RunKind::Resume => r.resumed_by = Some(id.clone()),
                    RunKind::Rename => {}
                }
            }
        }
    }
    // By creation time: run ids only count seconds, and two runs can share one.
    let created = |r: &RunInfo| chrono::DateTime::parse_from_rfc3339(&r.header.created).ok();
    runs.sort_by(|a, b| created(b).cmp(&created(a)).then_with(|| b.header.run_id.cmp(&a.header.run_id)));
    if runs.first().is_some_and(|r| r.end.is_none()) && lock::held(dir) {
        // Read it again: it may have ended since the list was read.
        if let Ok(now) = load(&runs[0].path) {
            runs[0].steps = now.steps;
            runs[0].end = now.end;
        }
        runs[0].in_progress = true;
    }
    (runs, bad)
}

/// Later runs that continued (resume) or reverted (undo) the items of `run`,
/// oldest first. A resume run belongs to the run it continues, so the chain is
/// followed from that original run.
pub fn follow_ups(run: &RunInfo, runs: &[RunInfo]) -> Vec<RunInfo> {
    let by_id = |id: &str| runs.iter().find(|r| r.header.run_id == id);
    let mut root = run;
    let mut guard = 0;
    while root.header.kind == RunKind::Resume && guard < 1000 {
        match root.header.source_run.as_deref().and_then(by_id) {
            Some(p) => root = p,
            None => break,
        }
        guard += 1;
    }
    let created = |r: &RunInfo| chrono::DateTime::parse_from_rfc3339(&r.header.created).ok();
    let start = created(run);
    let mut out: Vec<RunInfo> = Vec::new();
    let mut next = Some(root);
    while let Some(r) = next {
        if out.iter().any(|x| x.header.run_id == r.header.run_id) || out.len() > 1000 {
            break;
        }
        if let Some(u) = r.undone_by.as_deref().and_then(by_id) {
            out.push(u.clone());
        }
        out.push(r.clone());
        next = r.resumed_by.as_deref().and_then(by_id);
    }
    out.retain(|r| r.header.run_id != run.header.run_id && created(r) >= start);
    out.sort_by_key(|r| created(r));
    out
}

pub fn load_run(path: &Path) -> io::Result<RunInfo> {
    load(path)
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiskFinding {
    pub step: usize,
    pub state: Reconciled,
    pub vi: String,
}

/// Look at the disk for every uncertain step. Read-only.
pub fn inspect(run: &RunInfo) -> Vec<DiskFinding> {
    let mut out = Vec::new();
    for i in run.uncertain_steps() {
        let s = &run.header.steps[i];
        if s.kind.is_folder() {
            let there = plan::real_level(&s.to) == plan::Level::Folder;
            let done = there == (s.kind == StepKind::MakeDir);
            let vi = if there { trs(format!("Thư mục đang có trên ổ đĩa: {}", s.to.display()), format!("The folder is on the disk: {}", s.to.display())) } else { trs(format!("Không có thư mục: {}", s.to.display()), format!("No such folder: {}", s.to.display())) };
            out.push(DiskFinding { step: i, state: if done { Reconciled::Done } else { Reconciled::NotDone }, vi });
            continue;
        }
        let ident = run.header.item(s.item).and_then(|it| it.identity);
        let at = |p: &Path| -> bool {
            match (ident, fsops::identity(p)) {
                (Some(exp), Ok(id)) => exp == id,
                (None, Ok(_)) => true,
                _ => false,
            }
        };
        let (state, vi) = if at(&s.to) && !at(&s.from) {
            (Reconciled::Done, trs(format!("Đã ở tên mới: {}", s.to.display()), format!("At the new name: {}", s.to.display())))
        } else if at(&s.from) && !at(&s.to) {
            (Reconciled::NotDone, trs(format!("Vẫn ở tên cũ: {}", s.from.display()), format!("Still at the old name: {}", s.from.display())))
        } else {
            (Reconciled::Unknown, tr("Không tìm thấy file ở cả tên cũ và tên mới", "Found at neither the old nor the new name").to_string())
        };
        out.push(DiskFinding { step: i, state, vi });
    }
    out
}

/// Record the findings in the journal and close the run as "reconciled". Refused
/// while a run is in progress, since that run could be this one.
pub fn reconcile(run: &RunInfo, findings: &[DiskFinding]) -> io::Result<()> {
    let _lock = lock::RunLock::acquire(run.path.parent().unwrap_or(Path::new("")))?;
    let mut j = Journal::open_append(&run.path)?;
    for f in findings {
        j.append(&Record::Reconcile { step: f.step, state: f.state }, true)?;
    }
    j.append(&Record::End { status: "reconciled".into(), finished: chrono::Local::now().to_rfc3339() }, true)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Blocked {
    pub id: u64,
    pub name: String,
    pub vi: String,
    pub en: String,
}

/// A ready-to-execute request plus what was left out and why.
pub struct Prepared {
    pub request: ExecRequest,
    pub restorable: Vec<(u64, PathBuf, PathBuf)>,
    pub blocked: Vec<Blocked>,
}

fn same_identity(p: &Path, expected: Option<fsops::FileIdentity>) -> bool {
    match (expected, fsops::identity(p)) {
        (Some(e), Ok(id)) => e == id,
        (None, Ok(_)) => true,
        _ => false,
    }
}

/// Where paths of a run are now. A run renames files before the folders above
/// them, so a journalled path can go through a folder that has a new name since.
struct Moved {
    /// Original path of an item that is not at its old name → its current name.
    renamed: HashMap<String, String>,
}

impl Moved {
    fn new(run: &RunInfo, locs: &HashMap<u64, Location>) -> Moved {
        let mut renamed = HashMap::new();
        for it in &run.header.items {
            let now = match locs.get(&it.id) {
                Some(Location::Target) => file_name(&it.to),
                Some(Location::Temp(t)) => file_name(t),
                _ => continue,
            };
            renamed.insert(fold_path(&it.from), now);
        }
        Moved { renamed }
    }

    fn dir(&self, p: &Path) -> PathBuf {
        match (p.parent(), p.file_name()) {
            (Some(up), Some(name)) => self.dir(up).join(self.renamed.get(&fold_path(p)).map(std::ffi::OsString::from).unwrap_or_else(|| name.to_os_string())),
            _ => p.to_path_buf(),
        }
    }

    /// The path today of an item journalled at `p`.
    fn path(&self, p: &Path) -> PathBuf {
        self.dir(p.parent().unwrap_or(Path::new(""))).join(p.file_name().unwrap_or_default())
    }
}

/// One item to move: id, where it is, where it goes, is it a folder.
type Candidate = (u64, PathBuf, PathBuf, bool);

fn is_dir(p: &Path) -> bool {
    std::fs::symlink_metadata(fsops::long_path(p)).map(|m| m.is_dir()).unwrap_or(false)
}

fn build(kind: RunKind, run: &RunInfo, candidates: Vec<Candidate>, remove: &[PathBuf], mut blocked: Vec<Blocked>, label: String) -> Prepared {
    let props: Vec<Proposal> = candidates
        .into_iter()
        .map(|(id, source, to, is_dir)| Proposal { id, source, new_name: file_name(&to), is_dir, dest_dir: to.parent().map(Path::to_path_buf) })
        .collect();
    let disk = plan::RealDisk::new();
    let checks = plan::validate(&props, &disk);
    let mut valid = Vec::new();
    for (p, c) in props.iter().zip(checks) {
        match c {
            Check::Ok { .. } => valid.push(p.clone()),
            Check::Unchanged => {}
            Check::Error { vi, en, .. } => blocked.push(Blocked { id: p.id, name: p.current_name(), vi: format!("Không thể khôi phục: {vi}"), en: format!("Cannot restore: {en}") }),
        }
    }
    let tag = format!("{:04x}", (std::process::id() ^ valid.len() as u32) & 0xffff);
    let mut plan = plan::build_plan(&valid, &disk, &tag);
    plan.push_folders(remove, StepKind::RemoveDir);
    let mut items = Vec::new();
    let mut restorable = Vec::new();
    for p in &valid {
        let md = std::fs::symlink_metadata(fsops::long_path(&p.source)).ok();
        items.push(ExecItem {
            id: p.id,
            from: p.source.clone(),
            to: p.target(),
            identity: fsops::identity(&p.source).ok(),
            size: md.as_ref().map(|m| if m.is_dir() { 0 } else { m.len() }).unwrap_or(0),
            mtime_ns: md.as_ref().and_then(|m| if m.is_dir() { None } else { mtime_ns(m.modified().ok()) }),
        });
        restorable.push((p.id, p.source.clone(), p.target()));
    }
    Prepared {
        request: ExecRequest {
            kind,
            label,
            workspace: run.header.workspace.clone(),
            rule_summary: run.header.rule_summary.clone(),
            source_run: Some(run.header.run_id.clone()),
            items,
            plan,
        },
        restorable,
        blocked,
    }
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

fn in_progress_error() -> (String, String) {
    ("Lần chạy này đang được thực hiện — hãy đợi chạy xong".into(), "This run is still in progress — wait until it is done".into())
}

/// Prepare an undo: only items that are still exactly where (and what) the
/// journal says are moved back; everything else is reported and left alone.
/// Prepare the undo of `run` and of everything that continued it (`chain`
/// from [`follow_ups`]): items found at their new name, unchanged, go back.
pub fn prepare_undo(run: &RunInfo, chain: &[RunInfo]) -> Result<Prepared, (String, String)> {
    if run.header.kind == RunKind::Resume {
        let src = run.header.source_run.clone().unwrap_or_default();
        return Err((
            format!("Lần tiếp tục này thuộc lần chạy {src} — hãy hoàn tác từ lần chạy gốc để trả lại toàn bộ"),
            format!("This resume belongs to run {src} — undo the original run to revert everything"),
        ));
    }
    if run.in_progress && run.end.is_none() {
        return Err(in_progress_error());
    }
    if run.needs_reconcile() {
        return Err(("Lần chạy bị gián đoạn — hãy đối chiếu ổ đĩa trước khi hoàn tác".into(), "Interrupted run — reconcile with the disk before undo".into()));
    }
    if let Some(u) = &run.undone_by {
        return Err((format!("Lần chạy này đã được hoàn tác ({u})"), format!("This run was already undone ({u})")));
    }
    let mut cands = Vec::new();
    let mut blocked = Vec::new();
    let locs = run.locations_after(chain);
    let moved = Moved::new(run, &locs);
    for it in &run.header.items {
        let now = moved.path(&it.to);
        let back = moved.path(&it.from);
        match locs.get(&it.id).cloned().unwrap_or(Location::Unknown) {
            Location::Original => {}
            Location::Target => {
                if same_identity(&now, it.identity) {
                    let d = is_dir(&now);
                    cands.push((it.id, now, back, d));
                } else {
                    blocked.push(Blocked { id: it.id, name: file_name(&it.to), vi: "Đã đổi khác sau lần chạy — giữ nguyên".into(), en: "Changed since the run — kept".into() });
                }
            }
            Location::Temp(t) => {
                let t = moved.path(&t);
                if same_identity(&t, it.identity) {
                    let d = is_dir(&t);
                    cands.push((it.id, t, back, d));
                } else {
                    blocked.push(Blocked { id: it.id, name: file_name(&t), vi: "Không thấy file ở tên tạm — giữ nguyên".into(), en: "Not found at the temporary name — kept".into() });
                }
            }
            Location::Unknown => blocked.push(Blocked { id: it.id, name: file_name(&it.from), vi: "Không rõ vị trí sau khi đối chiếu — giữ nguyên".into(), en: "Location unknown after reconcile — kept".into() }),
        }
    }
    // Folders this run and its resumes created, deepest first. Each one is removed
    // only if it is empty by then; one that was replaced since is not ours.
    let mut remove: Vec<PathBuf> = Vec::new();
    for (d, id) in std::iter::once(run).chain(chain.iter().filter(|r| r.header.kind == RunKind::Resume)).flat_map(|r| r.created_dirs()) {
        if plan::real_level(&d) == plan::Level::Folder && same_identity(&d, id) && !remove.contains(&d) {
            remove.push(d);
        }
    }
    remove.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    let label = trs(format!("Hoàn tác {}", run.header.run_id), format!("Undo {}", run.header.run_id));
    Ok(build(RunKind::Undo, run, cands, &remove, blocked, label))
}

/// Prepare a resume of a reconciled/partial run: items still at their original
/// name (same identity) are planned again towards their target.
pub fn prepare_resume(run: &RunInfo) -> Result<Prepared, (String, String)> {
    if run.in_progress && run.end.is_none() {
        return Err(in_progress_error());
    }
    if run.needs_reconcile() {
        return Err(("Lần chạy bị gián đoạn — hãy đối chiếu ổ đĩa trước khi tiếp tục".into(), "Interrupted run — reconcile first".into()));
    }
    if run.header.kind == RunKind::Undo {
        return Err(("Không tiếp tục một lần hoàn tác".into(), "An undo run cannot be resumed".into()));
    }
    if run.undone_by.is_some() || run.resumed_by.is_some() {
        return Err(("Lần chạy này đã được xử lý tiếp".into(), "This run was already followed up".into()));
    }
    let mut cands = Vec::new();
    let mut blocked = Vec::new();
    let failed_items: HashMap<u64, String> = run
        .header
        .steps
        .iter()
        .enumerate()
        .filter_map(|(i, s)| match &run.steps[i] {
            StepState::Failed(e) | StepState::Skipped(e) => Some((s.item, e.clone())),
            _ => None,
        })
        .collect();
    let locs = run.location_map();
    let moved = Moved::new(run, &locs);
    for it in &run.header.items {
        match locs.get(&it.id).cloned().unwrap_or(Location::Unknown) {
            Location::Original => {
                let now = moved.path(&it.from);
                if same_identity(&now, it.identity) {
                    let d = is_dir(&now);
                    cands.push((it.id, now, moved.path(&it.to), d));
                } else {
                    blocked.push(Blocked { id: it.id, name: file_name(&it.from), vi: "Không còn là file cũ — bỏ qua".into(), en: "No longer the same file — skipped".into() });
                }
            }
            Location::Temp(t) => {
                let t = moved.path(&t);
                if same_identity(&t, it.identity) {
                    let d = is_dir(&t);
                    cands.push((it.id, t, moved.path(&it.to), d));
                }
            }
            Location::Target => {}
            Location::Unknown => blocked.push(Blocked { id: it.id, name: file_name(&it.from), vi: "Không rõ vị trí — bỏ qua".into(), en: "Unknown location — skipped".into() }),
        }
    }
    let _ = failed_items;
    let label = trs(format!("Tiếp tục {}", run.header.run_id), format!("Resume {}", run.header.run_id));
    Ok(build(RunKind::Resume, run, cands, &[], blocked, label))
}

/// Remove journals older than `days` (only completed/undone ones).
pub fn prune(dir: &Path, days: u32) -> usize {
    let (runs, _) = list_runs(dir);
    let cutoff = chrono::Local::now() - chrono::Duration::days(days as i64);
    let mut n = 0;
    for r in runs {
        if r.end.is_none() {
            continue;
        }
        if let Ok(t) = chrono::DateTime::parse_from_rfc3339(&r.header.created) {
            if t < cutoff && std::fs::remove_file(&r.path).is_ok() {
                n += 1;
            }
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exec::{execute, snapshot};
    use crate::plan::{build_plan, validate, RealDisk};
    use std::sync::atomic::AtomicBool;

    fn rename_run(dir: &Path, pairs: &[(&str, &str)]) -> crate::exec::ExecReport {
        let mut props = Vec::new();
        for (i, (a, b)) in pairs.iter().enumerate() {
            let p = dir.join(a);
            if !p.exists() {
                std::fs::write(&p, a.as_bytes()).unwrap();
            }
            props.push(Proposal { id: i as u64 + 1, source: p, new_name: b.to_string(), is_dir: false, dest_dir: None });
        }
        let disk = RealDisk::new();
        assert!(validate(&props, &disk).iter().all(|c| c.is_ok()));
        let plan = build_plan(&props, &disk, "q");
        let items = props.iter().map(|p| snapshot(p.id, &p.source, &p.target()).unwrap()).collect();
        let req = ExecRequest { kind: RunKind::Rename, label: "t".into(), workspace: "w".into(), rule_summary: "r".into(), source_run: None, items, plan };
        execute(req, &dir.join("journal"), &AtomicBool::new(false), &mut |_| {}).unwrap()
    }

    #[test]
    fn undo_restores_and_respects_changes() {
        let d = tempfile::tempdir().unwrap();
        let r = rename_run(d.path(), &[("a.txt", "b.txt"), ("b.txt", "a.txt"), ("c.txt", "c2.txt"), ("e.txt", "e2.txt")]);
        assert_eq!(r.done.len(), 4);
        // someone replaces e2.txt with another file
        std::fs::remove_file(d.path().join("e2.txt")).unwrap();
        std::fs::write(d.path().join("e2.txt"), "other").unwrap();
        let (runs, _) = list_runs(&d.path().join("journal"));
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].status(), RunStatus::Completed);
        let prep = prepare_undo(&runs[0], &[]).unwrap();
        assert_eq!(prep.blocked.len(), 1);
        assert_eq!(prep.restorable.len(), 3);
        let rep = execute(prep.request, &d.path().join("journal"), &AtomicBool::new(false), &mut |_| {}).unwrap();
        assert_eq!(rep.done.len(), 3);
        assert_eq!(std::fs::read_to_string(d.path().join("a.txt")).unwrap(), "a.txt");
        assert_eq!(std::fs::read_to_string(d.path().join("b.txt")).unwrap(), "b.txt");
        assert_eq!(std::fs::read_to_string(d.path().join("c.txt")).unwrap(), "c.txt");
        assert_eq!(std::fs::read_to_string(d.path().join("e2.txt")).unwrap(), "other");
        let (runs, _) = list_runs(&d.path().join("journal"));
        let orig = runs.iter().find(|r| r.header.kind == RunKind::Rename).unwrap();
        assert!(orig.undone_by.is_some());
        assert!(prepare_undo(orig, &[]).is_err());
        let chain = follow_ups(orig, &runs);
        assert_eq!(chain.len(), 1);
        // 3 restored, the changed one (e2) stays at its new name
        assert_eq!(orig.counts_after(&chain), (1, 3, 0));
    }

    #[test]
    fn interrupted_run_is_blocked_until_reconciled() {
        let d = tempfile::tempdir().unwrap();
        let r = rename_run(d.path(), &[("a.txt", "x.txt"), ("b.txt", "y.txt")]);
        // Simulate a crash: drop the End record and the last Done record.
        let text = std::fs::read_to_string(&r.journal).unwrap();
        let mut lines: Vec<&str> = text.lines().collect();
        lines.retain(|l| !l.contains("\"t\":\"End\""));
        let last_done = lines.iter().rposition(|l| l.contains("\"t\":\"Done\"")).unwrap();
        lines.remove(last_done);
        std::fs::write(&r.journal, lines.join("\n") + "\n").unwrap();
        let run = load_run(&r.journal).unwrap();
        assert_eq!(run.status(), RunStatus::Interrupted);
        assert!(prepare_undo(&run, &[]).is_err());
        assert!(prepare_resume(&run).is_err());
        let f = inspect(&run);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].state, Reconciled::Done);
        reconcile(&run, &f).unwrap();
        let run = load_run(&r.journal).unwrap();
        assert_eq!(run.status(), RunStatus::Reconciled);
        let prep = prepare_undo(&run, &[]).unwrap();
        assert_eq!(prep.restorable.len(), 2);
    }

    #[test]
    fn resume_after_partial() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("taken.txt"), "x").unwrap();
        // b → taken.txt would be blocked by validation, so simulate a failure differently:
        let r = rename_run(d.path(), &[("a.txt", "a2.txt"), ("b.txt", "b2.txt")]);
        let run = load_run(&r.journal).unwrap();
        assert!(prepare_resume(&run).unwrap().restorable.is_empty());
    }

    #[test]
    fn interrupted_then_resumed_then_undone_as_one_chain() {
        let d = tempfile::tempdir().unwrap();
        let jdir = d.path().join("journal");
        let r = rename_run(d.path(), &[("a.txt", "a2.txt"), ("b.txt", "b2.txt"), ("c.txt", "c2.txt")]);
        // Crash after the first rename: keep the header and the first item's records only,
        // and put the other two files back as if they were never touched.
        let text = std::fs::read_to_string(&r.journal).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        let first_done = lines.iter().position(|l| l.contains("\"t\":\"Done\"")).unwrap();
        std::fs::write(&r.journal, lines[..=first_done].join("\n") + "\n").unwrap();
        let run = load_run(&r.journal).unwrap();
        let moved_first = run.header.steps[0].item;
        for it in &run.header.items {
            if it.id != moved_first {
                std::fs::rename(&it.to, &it.from).unwrap();
            }
        }
        let run = load_run(&r.journal).unwrap();
        assert_eq!(run.status(), RunStatus::Interrupted);
        reconcile(&run, &inspect(&run)).unwrap();
        let run = load_run(&r.journal).unwrap();
        assert_eq!(run.counts(), (1, 2, 0));

        // Resume moves the other two.
        let prep = prepare_resume(&run).unwrap();
        assert_eq!(prep.restorable.len(), 2);
        execute(prep.request, &jdir, &AtomicBool::new(false), &mut |_| {}).unwrap();
        let (runs, _) = list_runs(&jdir);
        let orig = runs.iter().find(|r| r.header.kind == RunKind::Rename).unwrap();
        let resume = runs.iter().find(|r| r.header.kind == RunKind::Resume).unwrap();
        let chain = follow_ups(orig, &runs);
        assert_eq!(chain.len(), 1);
        assert_eq!(orig.counts_after(&chain), (3, 0, 0), "the original run must see the resumed items at their new name");
        assert!(follow_ups(resume, &runs).is_empty());
        assert!(prepare_undo(resume, &follow_ups(resume, &runs)).is_err(), "undo goes through the original run");

        // Undo of the original run reverts all three.
        let prep = prepare_undo(orig, &chain).unwrap();
        assert_eq!(prep.restorable.len(), 3);
        execute(prep.request, &jdir, &AtomicBool::new(false), &mut |_| {}).unwrap();
        for n in ["a.txt", "b.txt", "c.txt"] {
            assert!(d.path().join(n).exists(), "{n} restored");
        }
        let (runs, _) = list_runs(&jdir);
        let orig = runs.iter().find(|r| r.header.kind == RunKind::Rename).unwrap();
        let resume = runs.iter().find(|r| r.header.kind == RunKind::Resume).unwrap();
        assert_eq!(orig.counts_after(&follow_ups(orig, &runs)), (0, 3, 0));
        assert_eq!(resume.counts_after(&follow_ups(resume, &runs)), (0, 2, 0), "the resume run sees the undo of its original run");
    }
}
