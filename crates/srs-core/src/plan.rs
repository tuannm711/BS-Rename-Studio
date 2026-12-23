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
}

impl Proposal {
    pub fn target(&self) -> PathBuf {
        self.source.parent().unwrap_or_else(|| Path::new("")).join(&self.new_name)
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
}

/// Real disk with a per-folder listing cache (one `read_dir` per folder).
#[derive(Default)]
pub struct RealDisk {
    cache: RefCell<HashMap<String, Option<HashSet<String>>>>,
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
}

const MAX_PATH_UTF16: usize = 32_000;

fn err(code: &'static str, vi: impl Into<String>, en: impl Into<String>) -> Check {
    Check::Error { code, vi: vi.into(), en: en.into() }
}

/// Validate a batch. Returns one [`Check`] per proposal, same order.
pub fn validate(props: &[Proposal], disk: &dyn DiskView) -> Vec<Check> {
    let mut checks: Vec<Check> = props
        .iter()
        .map(|p| {
            if p.new_name == p.current_name() {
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
            Check::Ok { case_only: false, chain: false }
        })
        .collect();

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

    for (_, _, members) in &groups {
        // source -> member index
        let src_of: HashMap<String, usize> = members.iter().map(|&i| (fold_path(&valid[i].source), i)).collect();
        // waits[i] = j: i's target is j's current source (j must move first). Self allowed (case-only).
        let mut waits: HashMap<usize, usize> = HashMap::new();
        let mut waited_by: HashSet<usize> = HashSet::new();
        for &i in members {
            if let Some(&j) = src_of.get(&fold_path(&valid[i].target())) {
                waits.insert(i, j);
                if j != i {
                    waited_by.insert(j);
                }
            }
        }
        let mut visited: HashSet<usize> = HashSet::new();
        // Chains: start from members nobody waits for.
        for &head in members {
            if visited.contains(&head) || waited_by.contains(&head) {
                continue;
            }
            if waits.get(&head) == Some(&head) {
                continue; // case-only self loop, handled below
            }
            let mut chain = vec![head];
            visited.insert(head);
            let mut cur = head;
            while let Some(&nx) = waits.get(&cur) {
                if nx == cur || visited.contains(&nx) {
                    break;
                }
                chain.push(nx);
                visited.insert(nx);
                cur = nx;
            }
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
            if visited.contains(&start) {
                continue;
            }
            let mut cycle = vec![start];
            visited.insert(start);
            let mut cur = start;
            while let Some(&nx) = waits.get(&cur) {
                if nx == start || visited.contains(&nx) {
                    break;
                }
                cycle.push(nx);
                visited.insert(nx);
                cur = nx;
            }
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
    for s in &plan.steps {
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
        Proposal { id, source: PathBuf::from(format!("C:\\d\\{from}")), new_name: to.into(), is_dir: false }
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
            Proposal { id: 1, source: PathBuf::from("C:\\d\\top"), new_name: "TOP2".into(), is_dir: true },
            Proposal { id: 2, source: PathBuf::from("C:\\d\\top\\inner\\f.txt"), new_name: "g.txt".into(), is_dir: false },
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
