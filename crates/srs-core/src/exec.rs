//! Executor: runs a [`Plan`] unit by unit with the durable journal.
//!
//! Before a unit runs, every item in it is checked against the identity, size and
//! modification time captured at review time; anything that changed since the
//! preview is skipped. If a step fails, the completed steps of that unit are
//! rolled back in reverse order, so a chain or swap never ends half-done.
//! Cancelling stops between units, never inside one.
//!
//! Folder steps create the folders a move needs. A folder that is still empty at
//! the end of the run (its files were skipped, or the run was stopped) is removed
//! again, so a run never leaves an empty folder behind.

use crate::fsops::{self, FileIdentity};
use crate::journal::{JItem, Journal, Record, RunHeader, RunKind};
use crate::lock::RunLock;
use crate::plan::{self, Level, Plan, StepKind, UnitKind};
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Instant, SystemTime};

#[derive(Debug, Clone)]
pub struct ExecItem {
    pub id: u64,
    pub from: PathBuf,
    pub to: PathBuf,
    pub identity: Option<FileIdentity>,
    pub size: u64,
    pub mtime_ns: Option<i64>,
}

pub fn mtime_ns(t: Option<SystemTime>) -> Option<i64> {
    t.and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map(|d| d.as_nanos() as i64)
}

/// Capture identity/size/mtime of a path now (used at review time).
pub fn snapshot(id: u64, from: &Path, to: &Path) -> io::Result<ExecItem> {
    let md = std::fs::symlink_metadata(fsops::long_path(from))?;
    Ok(ExecItem {
        id,
        from: from.to_path_buf(),
        to: to.to_path_buf(),
        identity: Some(fsops::identity(from)?),
        size: if md.is_dir() { 0 } else { md.len() },
        mtime_ns: if md.is_dir() { None } else { mtime_ns(md.modified().ok()) },
    })
}

pub struct ExecRequest {
    pub kind: RunKind,
    pub label: String,
    pub workspace: String,
    pub rule_summary: String,
    pub source_run: Option<String>,
    pub items: Vec<ExecItem>,
    pub plan: Plan,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    pub steps_done: usize,
    pub steps_total: usize,
    pub items_done: usize,
    pub items_total: usize,
    pub current: String,
    pub via_temp: usize,
    pub failed: usize,
}

#[derive(Debug, Clone, Default)]
pub struct ExecReport {
    pub run_id: String,
    pub journal: PathBuf,
    pub done: Vec<u64>,
    pub skipped: Vec<(u64, String, String)>,
    pub failed: Vec<(u64, String, String)>,
    /// Items whose rollback also failed — need attention in History.
    pub stuck: Vec<u64>,
    pub via_temp: usize,
    pub cancelled: bool,
    pub elapsed_ms: u128,
    /// The run stopped because its journal could not be written; without a journal
    /// nothing may change. It shows as interrupted in History.
    pub aborted: Option<String>,
    /// Folders this run created that still exist at its end.
    pub created_dirs: Vec<PathBuf>,
    /// Folders an undo wanted to remove but kept, because they are not empty.
    pub kept_dirs: Vec<PathBuf>,
}

fn verify(item: &ExecItem) -> Result<(), (String, String)> {
    let md = match std::fs::symlink_metadata(fsops::long_path(&item.from)) {
        Ok(m) => m,
        Err(_) => return Err(("Không còn thấy file nguồn".into(), "Source file no longer exists".into())),
    };
    if let (Some(from), Some(to)) = (item.from.parent(), item.to.parent()) {
        if from != to && plan::new_levels(from, to).iter().any(|l| plan::real_level(l) == Level::Link) {
            return Err(("Thư mục đích đi qua một liên kết — không đi theo".into(), "The destination goes through a link — not followed".into()));
        }
    }
    if let Some(expected) = item.identity {
        match fsops::identity(&item.from) {
            Ok(id) if id == expected => {}
            _ => return Err(("Đã có file khác ở vị trí này sau khi xem trước".into(), "A different file is at this path since preview".into())),
        }
    }
    if !md.is_dir() {
        if md.len() != item.size {
            return Err(("File bị đổi sau khi xem trước (kích thước khác)".into(), "File changed after preview (size)".into()));
        }
        if let (Some(exp), Some(now)) = (item.mtime_ns, mtime_ns(md.modified().ok())) {
            if exp != now {
                return Err(("File bị đổi sau khi xem trước".into(), "File changed after preview".into()));
            }
        }
    }
    Ok(())
}

fn is_empty_dir(p: &Path) -> bool {
    std::fs::read_dir(fsops::long_path(p)).map(|mut r| r.next().is_none()).unwrap_or(false)
}

/// Create or remove the folders of one unit. Returns the folder that could not
/// be created, with the reason.
fn run_folder_unit(j: &mut Journal, plan: &Plan, u: usize, report: &mut ExecReport, made: &mut Vec<usize>) -> io::Result<Option<(PathBuf, String, String)>> {
    let unit = &plan.units[u];
    for gi in unit.first_step..unit.first_step + unit.step_count {
        let s = &plan.steps[gi];
        if s.kind == StepKind::RemoveDir {
            if !fsops::exists(&s.to) {
                continue;
            }
            if !is_empty_dir(&s.to) {
                j.append(&Record::Kept { step: gi }, true)?;
                report.kept_dirs.push(s.to.clone());
                continue;
            }
            j.append(&Record::Intent { step: gi }, true)?;
            // `remove_dir` refuses a folder that is not empty, whatever happened since.
            match std::fs::remove_dir(fsops::long_path(&s.to)) {
                Ok(()) => j.append(&Record::Done { step: gi }, true)?,
                Err(_) => {
                    j.append(&Record::Kept { step: gi }, true)?;
                    report.kept_dirs.push(s.to.clone());
                }
            }
            continue;
        }
        if plan::real_level(&s.to) == Level::Folder {
            j.append(&Record::Existed { step: gi }, false)?;
            continue;
        }
        j.append(&Record::Intent { step: gi }, true)?;
        match std::fs::create_dir(fsops::long_path(&s.to)) {
            Ok(()) => {
                j.append(&Record::Made { step: gi, identity: fsops::identity(&s.to).ok() }, true)?;
                made.push(gi);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && plan::real_level(&s.to) == Level::Folder => j.append(&Record::Existed { step: gi }, true)?,
            Err(e) => {
                let (vi, en) = fsops::explain(&e);
                j.append(&Record::Fail { step: gi, error: vi.clone() }, true)?;
                return Ok(Some((s.to.clone(), format!("Không tạo được thư mục: {vi}"), format!("Could not create the folder: {en}"))));
            }
        }
    }
    Ok(None)
}

/// Run a plan. Fails with a [`crate::lock::is_busy`] error, before touching
/// anything, when another run is in progress.
///
/// An error means that nothing was changed. If the journal fails later on, the run
/// stops there and says so in [`ExecReport::aborted`].
pub fn execute(req: ExecRequest, journal_dir: &Path, cancel: &AtomicBool, on_progress: &mut dyn FnMut(&Progress)) -> io::Result<ExecReport> {
    let started = Instant::now();
    let _lock = RunLock::acquire(journal_dir)?;
    let run_id = crate::journal::new_run_id();
    let header = RunHeader {
        schema_version: crate::journal::SCHEMA_VERSION,
        run_id: run_id.clone(),
        kind: req.kind,
        created: chrono::Local::now().to_rfc3339(),
        label: req.label.clone(),
        workspace: req.workspace.clone(),
        rule_summary: req.rule_summary.clone(),
        source_run: req.source_run.clone(),
        items: req
            .items
            .iter()
            .map(|i| JItem { id: i.id, from: i.from.clone(), to: i.to.clone(), identity: i.identity, size: i.size, mtime_ns: i.mtime_ns })
            .collect(),
        steps: req.plan.steps.clone(),
        units: req.plan.units.clone(),
    };
    let mut j = Journal::create(journal_dir, header)?;
    let mut report = ExecReport { run_id, journal: j.path.clone(), ..Default::default() };
    if let Err(e) = run(&req, &mut j, cancel, on_progress, &mut report) {
        report.aborted = Some(e.to_string());
    }
    report.elapsed_ms = started.elapsed().as_millis();
    Ok(report)
}

fn run(req: &ExecRequest, j: &mut Journal, cancel: &AtomicBool, on_progress: &mut dyn FnMut(&Progress), report: &mut ExecReport) -> io::Result<()> {
    let by_id: HashMap<u64, &ExecItem> = req.items.iter().map(|i| (i.id, i)).collect();
    let steps_total = req.plan.steps.len();
    let items_total = req.items.len();
    let mut prog = Progress { steps_done: 0, steps_total, items_done: 0, items_total, current: String::new(), via_temp: 0, failed: 0 };

    let mut made: Vec<usize> = Vec::new();
    let mut no_folder: Vec<(PathBuf, String, String)> = Vec::new();

    for (u, unit) in req.plan.units.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            report.cancelled = true;
            break;
        }
        if unit.kind == UnitKind::Folder {
            if let Some(f) = run_folder_unit(j, &req.plan, u, report, &mut made)? {
                no_folder.push(f);
            }
            prog.steps_done += unit.step_count;
            on_progress(&prog);
            continue;
        }
        // 0. a folder this unit needs could not be created
        let lost = no_folder.iter().find(|(d, _, _)| unit.items.iter().filter_map(|id| by_id.get(id)).any(|it| it.to.starts_with(d)));
        if let Some((_, vi, en)) = lost {
            j.append(&Record::SkipUnit { unit: u, reason: vi.clone() }, true)?;
            report.failed.extend(unit.items.iter().map(|id| (*id, vi.clone(), en.clone())));
            prog.failed += 1;
            prog.steps_done += unit.step_count;
            on_progress(&prog);
            continue;
        }
        // 1. verify every item of the unit still matches the preview
        let mut problem = None;
        for id in &unit.items {
            if let Some(item) = by_id.get(id) {
                if let Err(reason) = verify(item) {
                    problem = Some((*id, reason));
                    break;
                }
            }
        }
        if let Some((bad, (vi, en))) = problem {
            j.append(&Record::SkipUnit { unit: u, reason: vi.clone() }, true)?;
            for id in &unit.items {
                if *id == bad {
                    report.skipped.push((*id, vi.clone(), en.clone()));
                } else {
                    report.skipped.push((*id, "Bỏ qua cùng nhóm hoán đổi/chuỗi với một file đã thay đổi".into(), "Skipped with its chain/swap group".into()));
                }
            }
            prog.steps_done += unit.step_count;
            on_progress(&prog);
            continue;
        }
        // 2. run the steps
        let steps = req.plan.unit_steps(u);
        let mut completed: Vec<usize> = Vec::new();
        let mut failure: Option<(u64, String, String)> = None;
        for (k, s) in steps.iter().enumerate() {
            let gi = unit.first_step + k;
            prog.current = s.from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            j.append(&Record::Intent { step: gi }, true)?;
            match fsops::rename_no_replace(&s.from, &s.to) {
                Ok(()) => {
                    j.append(&Record::Done { step: gi }, false)?;
                    completed.push(gi);
                }
                Err(e) => {
                    let (vi, en) = fsops::explain(&e);
                    j.append(&Record::Fail { step: gi, error: vi.clone() }, true)?;
                    failure = Some((s.item, vi, en));
                    break;
                }
            }
            prog.steps_done += 1;
            if s.kind == StepKind::ToTemp {
                prog.via_temp += 1;
            }
            on_progress(&prog);
        }
        match failure {
            None => {
                j.sync()?;
                report.done.extend(unit.items.iter().copied());
                if matches!(unit.kind, crate::plan::UnitKind::Cycle | crate::plan::UnitKind::CaseOnly) {
                    report.via_temp += unit.items.len();
                }
                prog.items_done += unit.items.len();
            }
            Some((bad, vi, en)) => {
                // 3. roll back this unit
                let mut stuck = false;
                for gi in completed.iter().rev() {
                    let s = &req.plan.steps[*gi];
                    j.append(&Record::RollbackIntent { step: *gi }, true)?;
                    match fsops::rename_no_replace(&s.to, &s.from) {
                        Ok(()) => j.append(&Record::RollbackDone { step: *gi }, true)?,
                        Err(e) => {
                            stuck = true;
                            j.append(&Record::RollbackFail { step: *gi, error: fsops::explain(&e).0 }, true)?;
                        }
                    }
                }
                for id in &unit.items {
                    if *id == bad {
                        report.failed.push((*id, vi.clone(), en.clone()));
                    } else {
                        report.skipped.push((*id, "Hoàn lại vì một file cùng nhóm bị lỗi".into(), "Rolled back with its group".into()));
                    }
                    if stuck {
                        report.stuck.push(*id);
                    }
                }
                prog.failed += 1;
                prog.steps_done = (unit.first_step + unit.step_count).max(prog.steps_done);
                on_progress(&prog);
            }
        }
    }
    // Folders that ended up empty go away again, deepest first.
    let mut removed: HashSet<usize> = HashSet::new();
    for &gi in made.iter().rev() {
        let dir = &req.plan.steps[gi].to;
        if !is_empty_dir(dir) {
            continue;
        }
        j.append(&Record::RollbackIntent { step: gi }, true)?;
        match std::fs::remove_dir(fsops::long_path(dir)) {
            Ok(()) => {
                j.append(&Record::RollbackDone { step: gi }, true)?;
                removed.insert(gi);
            }
            Err(e) => j.append(&Record::RollbackFail { step: gi, error: fsops::explain(&e).0 }, true)?,
        }
    }
    report.created_dirs = made.iter().filter(|gi| !removed.contains(gi)).map(|&gi| req.plan.steps[gi].to.clone()).collect();
    let status = if report.cancelled {
        "cancelled"
    } else if report.failed.is_empty() && report.skipped.is_empty() {
        "completed"
    } else {
        "partial"
    };
    j.append(&Record::End { status: status.into(), finished: chrono::Local::now().to_rfc3339() }, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{build_plan, validate, Proposal, RealDisk};

    fn setup(names: &[(&str, &str)]) -> (tempfile::TempDir, Vec<Proposal>) {
        let d = tempfile::tempdir().unwrap();
        let mut props = Vec::new();
        for (i, (from, to)) in names.iter().enumerate() {
            let p = d.path().join(from);
            if !p.exists() {
                std::fs::write(&p, from.as_bytes()).unwrap();
            }
            props.push(Proposal { id: i as u64 + 1, source: p, new_name: to.to_string(), is_dir: false, dest_dir: None });
        }
        (d, props)
    }

    fn run(d: &Path, props: &[Proposal]) -> ExecReport {
        let disk = RealDisk::new();
        let checks = validate(props, &disk);
        assert!(checks.iter().all(|c| c.is_ok()), "{checks:?}");
        let plan = build_plan(props, &disk, "x");
        let items = props.iter().map(|p| snapshot(p.id, &p.source, &p.target()).unwrap()).collect();
        let req = ExecRequest { kind: RunKind::Rename, label: "t".into(), workspace: "w".into(), rule_summary: "r".into(), source_run: None, items, plan };
        execute(req, &d.join("journal"), &AtomicBool::new(false), &mut |_| {}).unwrap()
    }

    #[test]
    fn swap_on_real_disk() {
        let (d, props) = setup(&[("a.txt", "b.txt"), ("b.txt", "a.txt")]);
        let r = run(d.path(), &props);
        assert_eq!(r.done.len(), 2);
        assert_eq!(std::fs::read_to_string(d.path().join("a.txt")).unwrap(), "b.txt");
        assert_eq!(std::fs::read_to_string(d.path().join("b.txt")).unwrap(), "a.txt");
        assert_eq!(r.via_temp, 2);
    }

    #[test]
    fn case_only_on_real_disk() {
        let (d, props) = setup(&[("photo.jpg", "Photo.JPG")]);
        let r = run(d.path(), &props);
        assert_eq!(r.done, vec![1]);
        let names: Vec<String> = std::fs::read_dir(d.path()).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        assert!(names.contains(&"Photo.JPG".to_string()), "{names:?}");
    }

    #[test]
    fn changed_after_preview_is_skipped() {
        let (d, props) = setup(&[("a.txt", "x.txt"), ("b.txt", "y.txt")]);
        let disk = RealDisk::new();
        let plan = build_plan(&props, &disk, "x");
        let items: Vec<ExecItem> = props.iter().map(|p| snapshot(p.id, &p.source, &p.target()).unwrap()).collect();
        std::fs::write(d.path().join("b.txt"), "changed content").unwrap();
        let req = ExecRequest { kind: RunKind::Rename, label: "t".into(), workspace: "w".into(), rule_summary: "r".into(), source_run: None, items, plan };
        let r = execute(req, &d.path().join("journal"), &AtomicBool::new(false), &mut |_| {}).unwrap();
        assert_eq!(r.done, vec![1]);
        assert_eq!(r.skipped.len(), 1);
        assert!(d.path().join("b.txt").exists());
    }

    #[test]
    fn failure_rolls_back_unit() {
        // chain: a→b, b→c. Make c appear after planning so the first step fails? Instead
        // lock nothing: create the target of the free end after planning.
        let (d, props) = setup(&[("a.txt", "b.txt"), ("b.txt", "c.txt")]);
        let disk = RealDisk::new();
        let plan = build_plan(&props, &disk, "x");
        let items: Vec<ExecItem> = props.iter().map(|p| snapshot(p.id, &p.source, &p.target()).unwrap()).collect();
        std::fs::write(d.path().join("c.txt"), "intruder").unwrap();
        let req = ExecRequest { kind: RunKind::Rename, label: "t".into(), workspace: "w".into(), rule_summary: "r".into(), source_run: None, items, plan };
        let r = execute(req, &d.path().join("journal"), &AtomicBool::new(false), &mut |_| {}).unwrap();
        assert!(r.done.is_empty());
        assert_eq!(r.failed.len(), 1);
        assert_eq!(std::fs::read_to_string(d.path().join("c.txt")).unwrap(), "intruder");
        assert_eq!(std::fs::read_to_string(d.path().join("a.txt")).unwrap(), "a.txt");
        assert_eq!(std::fs::read_to_string(d.path().join("b.txt")).unwrap(), "b.txt");
    }

    #[cfg(windows)]
    #[test]
    fn swap_failure_mid_unit_rolls_back() {
        use std::os::windows::fs::OpenOptionsExt;
        let (d, props) = setup(&[("a.txt", "b.txt"), ("b.txt", "a.txt")]);
        let disk = RealDisk::new();
        let plan = build_plan(&props, &disk, "x");
        let items: Vec<ExecItem> = props.iter().map(|p| snapshot(p.id, &p.source, &p.target()).unwrap()).collect();
        // a → temp succeeds, then b → a fails because b is locked: a must come back.
        let hold = std::fs::OpenOptions::new().read(true).share_mode(1).open(d.path().join("b.txt")).unwrap();
        let req = ExecRequest { kind: RunKind::Rename, label: "t".into(), workspace: "w".into(), rule_summary: "r".into(), source_run: None, items, plan };
        let r = execute(req, &d.path().join("journal"), &AtomicBool::new(false), &mut |_| {}).unwrap();
        drop(hold);
        assert!(r.done.is_empty());
        assert!(r.stuck.is_empty());
        assert_eq!(std::fs::read_to_string(d.path().join("a.txt")).unwrap(), "a.txt");
        assert_eq!(std::fs::read_to_string(d.path().join("b.txt")).unwrap(), "b.txt");
        let leftovers: Vec<_> = std::fs::read_dir(d.path()).unwrap().filter_map(|e| e.ok()).filter(|e| e.file_name().to_string_lossy().contains("srs-stage")).collect();
        assert!(leftovers.is_empty());
        let (_, recs) = crate::journal::read(&r.journal).unwrap();
        assert!(recs.iter().any(|x| matches!(x, Record::RollbackDone { .. })));
    }

    #[cfg(windows)]
    #[test]
    fn locked_file_fails_without_damage() {
        use std::os::windows::fs::OpenOptionsExt;
        let (d, props) = setup(&[("locked.txt", "renamed.txt"), ("free.txt", "free2.txt")]);
        let disk = RealDisk::new();
        let plan = build_plan(&props, &disk, "x");
        let items: Vec<ExecItem> = props.iter().map(|p| snapshot(p.id, &p.source, &p.target()).unwrap()).collect();
        // open without FILE_SHARE_DELETE → rename is refused by Windows
        let _hold = std::fs::OpenOptions::new().read(true).share_mode(1).open(d.path().join("locked.txt")).unwrap();
        let req = ExecRequest { kind: RunKind::Rename, label: "t".into(), workspace: "w".into(), rule_summary: "r".into(), source_run: None, items, plan };
        let r = execute(req, &d.path().join("journal"), &AtomicBool::new(false), &mut |_| {}).unwrap();
        assert_eq!(r.done, vec![2]);
        assert_eq!(r.failed.len(), 1);
        assert!(r.failed[0].1.contains("khoá"));
        assert!(d.path().join("locked.txt").exists());
    }
}
