//! Batch validation and safe execution planning.
//!
//! Validation looks at the whole batch at once: invalid names, two files aiming
//! at the same target (case-insensitively), targets occupied by files that are
//! not moving away, missing sources.
//!
//! Planning turns valid proposals into ordered steps that never need to
//! overwrite anything:
//! - a *chain* (A→B while B→C) is executed from the free end;
//! - a *cycle* (A↔B, or longer) and a *case-only* rename go through a temporary
//!   name in the same folder;
//! - folders are processed deepest first, so renaming a parent never invalidates
//!   a child path that is still waiting.
//!
//! Files can also move to another folder of the same volume. Chains and cycles
//! are therefore found over the whole batch, by full path. Folders that do not
//! exist yet are created one level at a time in a [`UnitKind::Folder`] unit
//! placed just before the first unit that needs them.
//!
//! Each chain or cycle is one *unit*: if any step fails the executor rolls the
//! whole unit back.

use crate::fsops;
use crate::names::{self, fold, fold_path};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct Proposal {
    pub id: u64,
    pub source: PathBuf,
    pub new_name: String,
    pub is_dir: bool,
    /// Destination folder; `None` keeps the file in its folder.
    pub dest_dir: Option<PathBuf>,
}

impl Proposal {
    pub fn parent(&self) -> &Path {
        self.source.parent().unwrap_or_else(|| Path::new(""))
    }
    /// The destination folder, only when it really is another folder.
    pub fn moves_to(&self) -> Option<&Path> {
        self.dest_dir.as_deref().filter(|d| fold_path(d) != fold_path(self.parent()))
    }
    pub fn target(&self) -> PathBuf {
        self.moves_to().unwrap_or_else(|| self.parent()).join(&self.new_name)
    }
    pub fn current_name(&self) -> String {
        self.source.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Check {
    Unchanged,
    Ok { case_only: bool, chain: bool },
    Error { code: &'static str, vi: String, en: String },
}

impl Check {
    pub fn is_ok(&self) -> bool {
        matches!(self, Check::Ok { .. })
    }
}

/// What the validator needs from the disk. Abstracted for tests.
pub trait DiskView {
    fn exists(&self, path: &Path) -> bool;
    /// What is at `path`, seen as a folder level of a destination.
    fn level(&self, path: &Path) -> Level;
    /// Volume of an existing path; `None` when unknown.
    fn volume(&self, path: &Path) -> Option<u64>;
}

/// One level of a destination folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Missing,
    Folder,
    /// Symbolic link or junction.
    Link,
    /// A file is in the way.
    File,
}

/// Look at one folder level on the real disk, without following links.
/// Cloud placeholders (OneDrive) are ordinary folders here, not links.
pub fn real_level(path: &Path) -> Level {
    match std::fs::symlink_metadata(fsops::long_path(path)) {
        Err(_) => Level::Missing,
        Ok(m) if m.file_type().is_symlink() => Level::Link,
        Ok(m) if m.is_dir() => Level::Folder,
        Ok(_) => Level::File,
    }
}

/// Folder levels of `dest` that are not already above `from` (the folder the
/// file is in now), shallowest first. Those are the only levels a move adds, so
/// they are the only ones that can lead somewhere unexpected.
pub fn new_levels(from: &Path, dest: &Path) -> Vec<PathBuf> {
    let above: HashSet<String> = from.ancestors().map(fold_path).collect();
    let mut v: Vec<PathBuf> = dest.ancestors().take_while(|a| !above.contains(&fold_path(a))).filter(|a| !a.as_os_str().is_empty()).map(Path::to_path_buf).collect();
    v.reverse();
    v
}

/// Real disk with a per-folder listing cache (one `read_dir` per folder).
#[derive(Default)]
pub struct RealDisk {
    cache: RefCell<HashMap<String, Option<HashSet<String>>>>,
    levels: RefCell<HashMap<String, Level>>,
    volumes: RefCell<HashMap<String, Option<u64>>>,
}

impl RealDisk {
    pub fn new() -> Self {
        Self::default()
    }
}

impl DiskView for RealDisk {
    fn exists(&self, path: &Path) -> bool {
        let Some(parent) = path.parent() else { return fsops::exists(path) };
        let Some(name) = path.file_name() else { return fsops::exists(path) };
        let key = fold_path(parent);
        let mut cache = self.cache.borrow_mut();
        let set = cache.entry(key).or_insert_with(|| {
            std::fs::read_dir(fsops::long_path(parent))
                .ok()
                .map(|rd| rd.filter_map(|e| e.ok()).map(|e| fold(&e.file_name().to_string_lossy())).collect())
        });
        match set {
            Some(s) => s.contains(&fold(&name.to_string_lossy())),
            None => fsops::exists(path),
        }
    }

    fn level(&self, path: &Path) -> Level {
        *self.levels.borrow_mut().entry(fold_path(path)).or_insert_with(|| real_level(path))
    }

    fn volume(&self, path: &Path) -> Option<u64> {
        *self.volumes.borrow_mut().entry(fold_path(path)).or_insert_with(|| fsops::identity(path).ok().map(|i| i.volume))
    }
}

/// In-memory disk for tests and dry runs.
pub struct FakeDisk(pub HashSet<String>);

impl FakeDisk {
    pub fn new<I: IntoIterator<Item = PathBuf>>(paths: I) -> Self {
        FakeDisk(paths.into_iter().map(|p| fold_path(&p)).collect())
    }
}

impl DiskView for FakeDisk {
    fn exists(&self, path: &Path) -> bool {
        self.0.contains(&fold_path(path))
    }
    fn level(&self, path: &Path) -> Level {
        let f = fold_path(path);
        if self.0.contains(&f) {
            return Level::File;
        }
        let inside = |p: &String| p.strip_prefix(&f).is_some_and(|r| r.starts_with(['\\', '/']));
        if self.0.iter().any(inside) { Level::Folder } else { Level::Missing }
    }
    fn volume(&self, _path: &Path) -> Option<u64> {
        None
    }
}

const MAX_PATH_UTF16: usize = 32_000;

fn err(code: &'static str, vi: impl Into<String>, en: impl Into<String>) -> Check {
    Check::Error { code, vi: vi.into(), en: en.into() }
}

/// Check the destination folder of one move (`None` = fine).
fn check_folder(p: &Proposal, dest: &Path, disk: &dyn DiskView) -> Option<Check> {
    if p.is_dir {
        return Some(err("MOVE_FILES_ONLY", "Chỉ chuyển được file, không chuyển thư mục", "Only files can be moved, not folders"));
    }
    let mut deepest = dest.ancestors().find(|a| p.parent().ancestors().any(|b| fold_path(a) == fold_path(b))).map(Path::to_path_buf);
    for l in new_levels(p.parent(), dest) {
        let name = l.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match disk.level(&l) {
            Level::Missing => {
                if let Err(issue) = names::validate_component(&name) {
                    return Some(err("BAD_FOLDER", format!("Tên thư mục “{name}”: {}", issue.message_vi()), format!("Folder name “{name}”: {}", issue.message_en())));
                }
            }
            Level::Folder => deepest = Some(l),
            Level::Link => return Some(err("LINK_IN_PATH", format!("Thư mục đích đi qua liên kết “{name}” — không đi theo"), format!("The destination goes through the link “{name}” — not followed"))),
            Level::File => return Some(err("FOLDER_IS_FILE", format!("“{name}” đang là một file, không tạo được thư mục cùng tên"), format!("“{name}” is a file, so a folder with that name cannot be created"))),
        }
    }
    let same = match deepest {
        Some(d) => match (disk.volume(&d), disk.volume(p.parent())) {
            (Some(a), Some(b)) => a == b,
            _ => true,
        },
        // Nothing in common, not even the drive.
        None => false,
    };
    if !same {
        return Some(err("OTHER_VOLUME", "Thư mục đích nằm trên ổ đĩa khác", "The destination folder is on another drive"));
    }
    None
}

/// Validate a batch. Returns one [`Check`] per proposal, same order.
pub fn validate(props: &[Proposal], disk: &dyn DiskView) -> Vec<Check> {
    let mut checks: Vec<Check> = props
        .iter()
        .map(|p| {
            if p.new_name == p.current_name() && p.moves_to().is_none() {
                return Check::Unchanged;
            }
            if let Err(issue) = names::validate_component(&p.new_name) {
                return Check::Error { code: issue.code(), vi: issue.message_vi(), en: issue.message_en() };
            }
            let t = p.target();
            if t.as_os_str().encode_wide_len() > MAX_PATH_UTF16 {
                return err("PATH_TOO_LONG", "Đường dẫn đích vượt giới hạn của Windows", "Target path exceeds the Windows limit");
            }
            if !disk.exists(&p.source) {
                return err("SOURCE_MISSING", "Không còn thấy file nguồn trên ổ đĩa", "Source file is no longer on disk");
            }
            if let Some(bad) = p.moves_to().and_then(|d| check_folder(p, d, disk)) {
                return bad;
            }
            Check::Ok { case_only: false, chain: false }
        })
        .collect();

    // A folder to be created cannot share its path with a file of the batch.
    let made: HashSet<String> = props
        .iter()
        .enumerate()
        .filter(|(i, _)| checks[*i].is_ok())
        .filter_map(|(_, p)| p.moves_to().map(|d| new_levels(p.parent(), d)))
        .flatten()
        .map(|l| fold_path(&l))
        .collect();
    if !made.is_empty() {
        for (i, p) in props.iter().enumerate() {
            if checks[i].is_ok() && made.contains(&fold_path(&p.target())) {
                checks[i] = err("FOLDER_IS_FILE", "Trùng tên với một thư mục mà lô này cần", "Same name as a folder this batch needs");
            }
        }
    }

    // Duplicate targets inside the batch.
    let mut by_target: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, p) in props.iter().enumerate() {
        if checks[i].is_ok() {
            by_target.entry(fold_path(&p.target())).or_default().push(i);
        }
    }
    for idxs in by_target.values() {
        if idxs.len() > 1 {
            for &i in idxs {
                let others = idxs.len() - 1;
                checks[i] = err(
                    "DUPLICATE_TARGET",
                    format!("Trùng tên đích với {others} file khác trong lô"),
                    format!("Same target as {others} other file(s) in this batch"),
                );
            }
        }
    }

    // Occupied targets: free only if the occupant is itself moving away.
    // Iterate because an error can stop an occupant from moving.
    loop {
        let moving: HashSet<String> = props.iter().enumerate().filter(|(i, _)| checks[*i].is_ok()).map(|(_, p)| fold_path(&p.source)).collect();
        let mut changed = false;
        for (i, p) in props.iter().enumerate() {
            if !checks[i].is_ok() {
                continue;
            }
            let t = p.target();
            let tf = fold_path(&t);
            let sf = fold_path(&p.source);
            let new = if tf == sf {
                Check::Ok { case_only: true, chain: false }
            } else if moving.contains(&tf) {
                Check::Ok { case_only: false, chain: true }
            } else if disk.exists(&t) {
                err("TARGET_EXISTS", "Đích đã tồn tại trên ổ đĩa — không ghi đè", "Target already exists on disk — no overwrite")
            } else {
                Check::Ok { case_only: false, chain: false }
            };
            if new != checks[i] {
                if !new.is_ok() {
                    changed = true;
                }
                checks[i] = new;
            }
        }
        if !changed {
            break;
        }
    }
    checks
}

trait WideLen {
    fn encode_wide_len(&self) -> usize;
}
impl WideLen for std::ffi::OsStr {
    fn encode_wide_len(&self) -> usize {
        self.to_string_lossy().encode_utf16().count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StepKind {
    Direct,
    ToTemp,
    FromTemp,
    /// Create one folder level (`from` and `to` are both the folder).
    MakeDir,
    /// Remove a folder created by an earlier run, only if it is empty.
    RemoveDir,
}

impl StepKind {
    pub fn is_folder(self) -> bool {
        matches!(self, StepKind::MakeDir | StepKind::RemoveDir)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub item: u64,
    pub from: PathBuf,
    pub to: PathBuf,
    pub kind: StepKind,
    pub unit: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnitKind {
    Single,
    Chain,
    Cycle,
    CaseOnly,
    /// Folder steps only; it has no items.
    Folder,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Unit {
    pub kind: UnitKind,
    pub items: Vec<u64>,
    pub first_step: usize,
    pub step_count: usize,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Plan {
    pub steps: Vec<Step>,
    pub units: Vec<Unit>,
}

impl Plan {
    pub fn unit_steps(&self, u: usize) -> &[Step] {
        let unit = &self.units[u];
        &self.steps[unit.first_step..unit.first_step + unit.step_count]
    }
    pub fn temp_items(&self) -> HashSet<u64> {
        self.units
            .iter()
            .filter(|u| matches!(u.kind, UnitKind::Cycle | UnitKind::CaseOnly))
            .flat_map(|u| u.items.iter().copied())
            .collect()
    }
    /// Folders the plan creates, in order.
    pub fn new_folders(&self) -> Vec<PathBuf> {
        self.steps.iter().filter(|s| s.kind == StepKind::MakeDir).map(|s| s.to.clone()).collect()
    }
    /// Folders the plan removes if they are empty, in order.
    pub fn removed_folders(&self) -> Vec<PathBuf> {
        self.steps.iter().filter(|s| s.kind == StepKind::RemoveDir).map(|s| s.to.clone()).collect()
    }
    /// Add a unit of folder steps.
    pub fn push_folders(&mut self, dirs: &[PathBuf], kind: StepKind) {
        if dirs.is_empty() {
            return;
        }
        let unit = self.units.len();
        self.units.push(Unit { kind: UnitKind::Folder, items: Vec::new(), first_step: self.steps.len(), step_count: dirs.len() });
        self.steps.extend(dirs.iter().map(|d| Step { item: 0, from: d.clone(), to: d.clone(), kind, unit }));
    }
}

/// Collects the folders each unit needs, creating every level once.
struct FolderPlanner<'a> {
    disk: &'a dyn DiskView,
    planned: HashSet<String>,
}

impl FolderPlanner<'_> {
    fn before_unit<'p>(&mut self, plan: &mut Plan, members: impl Iterator<Item = &'p Proposal>) {
        let mut need = Vec::new();
        for p in members {
            let dest = p.moves_to().unwrap_or_else(|| p.parent());
            if self.planned.contains(&fold_path(dest)) {
                continue;
            }
            for l in new_levels(p.parent(), dest) {
                if self.planned.insert(fold_path(&l)) && self.disk.level(&l) == Level::Missing {
                    need.push(l);
                }
            }
        }
        plan.push_folders(&need, StepKind::MakeDir);
    }
}

fn depth(p: &Path) -> usize {
    p.components().count()
}

/// Build the execution plan from proposals already validated as `Ok`.
/// `tag` makes temporary names unique per run (e.g. 4 hex chars).
pub fn build_plan(valid: &[Proposal], disk: &dyn DiskView, tag: &str) -> Plan {
    // Group by parent folder; deepest folders first; stable within a folder.
    let mut groups: Vec<(String, usize, Vec<usize>)> = Vec::new();
    let mut gi: HashMap<String, usize> = HashMap::new();
    for (i, p) in valid.iter().enumerate() {
        let parent = p.source.parent().unwrap_or_else(|| Path::new(""));
        let key = fold_path(parent);
        let idx = *gi.entry(key.clone()).or_insert_with(|| {
            groups.push((key, depth(parent), Vec::new()));
            groups.len() - 1
        });
        groups[idx].2.push(i);
    }
    groups.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut plan = Plan::default();
    let mut used_temps: HashSet<String> = HashSet::new();
    let targets: HashSet<String> = valid.iter().map(|p| fold_path(&p.target())).collect();
    let mut temp_n = 0usize;
    let mut new_temp = |p: &Proposal| -> PathBuf {
        let parent = p.source.parent().unwrap_or_else(|| Path::new("")).to_path_buf();
        loop {
            temp_n += 1;
            let cand = parent.join(format!(".srs-stage-{tag}-{temp_n}"));
            let f = fold_path(&cand);
            if !used_temps.contains(&f) && !targets.contains(&f) && !disk.exists(&cand) {
                used_temps.insert(f);
                return cand;
            }
        }
    };

    // Who waits for whom, over the whole batch: waits[i] = j means that i's target
    // is j's current path, so j must move first. waits[i] = i is a case-only rename.
    // Targets are unique, so every file is waited for by at most one other.
    let src_of: HashMap<String, usize> = valid.iter().enumerate().map(|(i, p)| (fold_path(&p.source), i)).collect();
    let waits: HashMap<usize, usize> = valid.iter().enumerate().filter_map(|(i, p)| src_of.get(&fold_path(&p.target())).map(|&j| (i, j))).collect();
    let waited_by: HashSet<usize> = waits.iter().filter(|(i, j)| i != j).map(|(_, &j)| j).collect();
    // A chain starts at a file nobody waits for. What no chain reaches is a cycle.
    let mut chain_of: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut in_chain: HashSet<usize> = HashSet::new();
    for head in 0..valid.len() {
        if waited_by.contains(&head) || waits.get(&head) == Some(&head) {
            continue;
        }
        let mut chain = vec![head];
        let mut cur = head;
        while let Some(&nx) = waits.get(&cur) {
            if chain.len() > valid.len() {
                break; // only possible with proposals that were never validated
            }
            chain.push(nx);
            cur = nx;
        }
        in_chain.extend(&chain);
        chain_of.insert(head, chain);
    }
    let mut folders = FolderPlanner { disk, planned: HashSet::new() };
    let mut visited: HashSet<usize> = HashSet::new();

    for (_, _, members) in &groups {
        for head in members {
            let Some(chain) = chain_of.get(head) else { continue };
            folders.before_unit(&mut plan, chain.iter().map(|&i| &valid[i]));
            let first = plan.steps.len();
            let unit = plan.units.len();
            for &i in chain.iter().rev() {
                let p = &valid[i];
                plan.steps.push(Step { item: p.id, from: p.source.clone(), to: p.target(), kind: StepKind::Direct, unit });
            }
            plan.units.push(Unit {
                kind: if chain.len() > 1 { UnitKind::Chain } else { UnitKind::Single },
                items: chain.iter().map(|&i| valid[i].id).collect(),
                first_step: first,
                step_count: chain.len(),
            });
        }
        // Remaining: cycles and case-only self loops.
        for &start in members {
            if in_chain.contains(&start) || !visited.insert(start) {
                continue;
            }
            let mut cycle = vec![start];
            let mut cur = start;
            while let Some(&nx) = waits.get(&cur) {
                if nx == start {
                    break;
                }
                cycle.push(nx);
                visited.insert(nx);
                cur = nx;
            }
            folders.before_unit(&mut plan, cycle.iter().map(|&i| &valid[i]));
            let first = plan.steps.len();
            let unit = plan.units.len();
            let c1 = &valid[cycle[0]];
            let tmp = new_temp(c1);
            plan.steps.push(Step { item: c1.id, from: c1.source.clone(), to: tmp.clone(), kind: StepKind::ToTemp, unit });
            for &i in cycle[1..].iter().rev() {
                let p = &valid[i];
                plan.steps.push(Step { item: p.id, from: p.source.clone(), to: p.target(), kind: StepKind::Direct, unit });
            }
            plan.steps.push(Step { item: c1.id, from: tmp, to: c1.target(), kind: StepKind::FromTemp, unit });
            plan.units.push(Unit {
                kind: if cycle.len() == 1 { UnitKind::CaseOnly } else { UnitKind::Cycle },
                items: cycle.iter().map(|&i| valid[i].id).collect(),
                first_step: first,
                step_count: plan.steps.len() - first,
            });
        }
    }
    plan
}

/// Simulate a plan on a set of paths; used by tests to prove plans are safe.
pub fn simulate(plan: &Plan, existing: &mut HashMap<String, u64>) -> Result<(), String> {
    for s in plan.steps.iter().filter(|s| !s.kind.is_folder()) {
        let fk = fold_path(&s.from);
        let tk = fold_path(&s.to);
        let Some(id) = existing.remove(&fk) else { return Err(format!("missing source {:?}", s.from)) };
        if existing.contains_key(&tk) {
            return Err(format!("would overwrite {:?}", s.to));
        }
        existing.insert(tk, id);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(id: u64, from: &str, to: &str) -> Proposal {
        Proposal { id, source: PathBuf::from(format!("C:\\d\\{from}")), new_name: to.into(), is_dir: false, dest_dir: None }
    }

    fn disk(names: &[&str]) -> FakeDisk {
        FakeDisk::new(names.iter().map(|n| PathBuf::from(format!("C:\\d\\{n}"))))
    }

    fn check_safe(props: &[Proposal], d: &FakeDisk) -> Plan {
        let checks = validate(props, d);
        let valid: Vec<Proposal> = props.iter().zip(&checks).filter(|(_, c)| c.is_ok()).map(|(p, _)| p.clone()).collect();
        let plan = build_plan(&valid, d, "t");
        let mut world: HashMap<String, u64> = d.0.iter().enumerate().map(|(i, k)| (k.clone(), 1000 + i as u64)).collect();
        for pr in &valid {
            world.insert(fold_path(&pr.source), pr.id);
        }
        simulate(&plan, &mut world).unwrap();
        for pr in &valid {
            assert_eq!(world.get(&fold_path(&pr.target())), Some(&pr.id), "item {} not at target", pr.id);
        }
        plan
    }

    #[test]
    fn duplicate_targets_blocked() {
        let d = disk(&["a.jpg", "b.jpg"]);
        let c = validate(&[p(1, "a.jpg", "x.jpg"), p(2, "b.jpg", "X.JPG")], &d);
        assert!(matches!(c[0], Check::Error { code: "DUPLICATE_TARGET", .. }));
        assert!(matches!(c[1], Check::Error { code: "DUPLICATE_TARGET", .. }));
    }

    #[test]
    fn existing_target_blocked() {
        let d = disk(&["a.jpg", "x.jpg"]);
        let c = validate(&[p(1, "a.jpg", "x.jpg")], &d);
        assert!(matches!(c[0], Check::Error { code: "TARGET_EXISTS", .. }));
    }

    #[test]
    fn error_propagates_through_chain() {
        // b cannot move (invalid name) so a → b must fail too.
        let d = disk(&["a.jpg", "b.jpg"]);
        let c = validate(&[p(1, "a.jpg", "b.jpg"), p(2, "b.jpg", "bad?.jpg")], &d);
        assert!(matches!(c[1], Check::Error { code: "NAME_INVALID_CHAR", .. }));
        assert!(matches!(c[0], Check::Error { code: "TARGET_EXISTS", .. }));
    }

    #[test]
    fn swap_uses_temp() {
        let d = disk(&["a.jpg", "b.jpg"]);
        let plan = check_safe(&[p(1, "a.jpg", "b.jpg"), p(2, "b.jpg", "a.jpg")], &d);
        assert_eq!(plan.units.len(), 1);
        assert_eq!(plan.units[0].kind, UnitKind::Cycle);
        assert_eq!(plan.steps.len(), 3);
        assert_eq!(plan.steps[0].kind, StepKind::ToTemp);
    }

    #[test]
    fn three_cycle_and_chain() {
        let d = disk(&["a", "b", "c", "x", "y"]);
        let plan = check_safe(&[p(1, "a", "b"), p(2, "b", "c"), p(3, "c", "a"), p(4, "x", "y"), p(5, "y", "z")], &d);
        let kinds: Vec<UnitKind> = plan.units.iter().map(|u| u.kind).collect();
        assert!(kinds.contains(&UnitKind::Chain));
        assert!(kinds.contains(&UnitKind::Cycle));
        // chain must move y before x
        let pos = |id: u64| plan.steps.iter().position(|s| s.item == id).unwrap();
        assert!(pos(5) < pos(4));
    }

    #[test]
    fn case_only() {
        let d = disk(&["photo.jpg"]);
        let c = validate(&[p(1, "photo.jpg", "Photo.JPG")], &d);
        assert_eq!(c[0], Check::Ok { case_only: true, chain: false });
        let plan = check_safe(&[p(1, "photo.jpg", "Photo.JPG")], &d);
        assert_eq!(plan.units[0].kind, UnitKind::CaseOnly);
        assert_eq!(plan.steps.len(), 2);
    }

    #[test]
    fn rotation_by_numbering() {
        // 001→002, 002→003, 003→004 (004 free): a pure chain, no temp needed.
        let d = disk(&["001", "002", "003"]);
        let plan = check_safe(&[p(1, "001", "002"), p(2, "002", "003"), p(3, "003", "004")], &d);
        assert_eq!(plan.units.len(), 1);
        assert_eq!(plan.steps.iter().map(|s| s.item).collect::<Vec<_>>(), vec![3, 2, 1]);
    }

    #[test]
    fn folders_deepest_first() {
        let props = vec![
            Proposal { id: 1, source: PathBuf::from("C:\\d\\top"), new_name: "TOP2".into(), is_dir: true, dest_dir: None },
            Proposal { id: 2, source: PathBuf::from("C:\\d\\top\\inner\\f.txt"), new_name: "g.txt".into(), is_dir: false, dest_dir: None },
        ];
        let d = FakeDisk::new(vec![PathBuf::from("C:\\d\\top"), PathBuf::from("C:\\d\\top\\inner\\f.txt")]);
        let c = validate(&props, &d);
        assert!(c.iter().all(|c| c.is_ok()));
        let plan = build_plan(&props, &d, "t");
        assert_eq!(plan.steps[0].item, 2);
        assert_eq!(plan.steps[1].item, 1);
    }

    #[test]
    fn temp_names_avoid_existing() {
        let d = disk(&["a", "b", ".srs-stage-t-1"]);
        let plan = check_safe(&[p(1, "a", "b"), p(2, "b", "a")], &d);
        assert!(plan.steps[0].to.ends_with(".srs-stage-t-2"));
    }

    #[test]
    fn many_random_permutations_are_safe() {
        // deterministic pseudo-random permutations over 30 names
        let mut seed = 12345u64;
        for _ in 0..200 {
            let n = 30;
            let mut perm: Vec<usize> = (0..n).collect();
            for i in (1..n).rev() {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let j = (seed >> 33) as usize % (i + 1);
                perm.swap(i, j);
            }
            let names: Vec<String> = (0..n).map(|i| format!("f{i}")).collect();
            let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
            let d = disk(&refs);
            let props: Vec<Proposal> = (0..n).filter(|i| perm[*i] != *i).map(|i| p(i as u64, &names[i], &names[perm[i]])).collect();
            check_safe(&props, &d);
        }
    }
}
