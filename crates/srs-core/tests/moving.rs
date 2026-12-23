//! Moving files into folders on a real disk: preview → run → undo, and what
//! happens when the run is interrupted or the disk changes in between.

use srs_core::batch::{self, RunLabels, Snapshot};
use srs_core::exec::{execute, ExecReport};
use srs_core::history::{self, RunInfo, RunStatus};
use srs_core::journal::{Reconciled, RunKind};
use srs_core::model::FileEntry;
use srs_core::plan::{RealDisk, StepKind, UnitKind};
use srs_core::preview::{self, Options, Preview, Status};
use srs_core::rules::{MissingPolicy, MoveBase, Rule, RuleKind, Target};
use srs_core::scan::{scan, ScanOptions};
use srs_core::template::TimePolicy;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64};

struct Box2 {
    _tmp: tempfile::TempDir,
    root: PathBuf,
    journal: PathBuf,
}

/// Each file holds its own path, so a test can see where every file went.
fn sandbox(files: &[&str]) -> Box2 {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    std::fs::create_dir(&root).unwrap();
    for f in files {
        let p = root.join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, f).unwrap();
    }
    Box2 { journal: tmp.path().join("journal"), _tmp: tmp, root }
}

impl Box2 {
    fn files(&self, folders: bool) -> Vec<FileEntry> {
        let o = ScanOptions { include_folders: folders, ..Default::default() };
        scan(std::slice::from_ref(&self.root), o, &AtomicU64::new(1), &AtomicBool::new(false), &|_| {}).files
    }
    fn preview(&self, files: &[FileEntry], rules: &[Rule]) -> Preview {
        let o = Options { time_policy: TimePolicy::AsRecorded, allow_ext_change: true };
        preview::compute(files, &HashSet::new(), &HashMap::new(), preview::Source::Rules(rules), o, &RealDisk::new())
    }
    fn prepare(&self, files: &[FileEntry], rules: &[Rule]) -> batch::PreparedBatch {
        let snap: Snapshot = files.iter().map(|f| (f.id, (f.size, f.modified))).collect();
        batch::prepare(self.preview(files, rules).proposals, &snap, RunLabels::default(), &|| Box::new(RealDisk::new()))
    }
    fn exec(&self, req: srs_core::exec::ExecRequest) -> ExecReport {
        execute(req, &self.journal, &AtomicBool::new(false), &mut |_| {}).unwrap()
    }
    fn run(&self, rules: &[Rule]) -> ExecReport {
        let files = self.files(false);
        let b = self.prepare(&files, rules);
        assert!(b.skipped.is_empty(), "{:?}", b.skipped);
        self.exec(b.request)
    }
    fn runs(&self) -> Vec<RunInfo> {
        history::list_runs(&self.journal).0
    }
    fn original(&self) -> RunInfo {
        self.runs().into_iter().find(|r| r.header.kind == RunKind::Rename).unwrap()
    }
    fn undo(&self) -> (ExecReport, Vec<history::Blocked>) {
        let runs = self.runs();
        let o = self.original();
        let p = history::prepare_undo(&o, &history::follow_ups(&o, &runs)).unwrap();
        (self.exec(p.request), p.blocked)
    }
    /// Relative path → content of every file, plus every folder as `path/`.
    fn tree(&self) -> Vec<String> {
        fn walk(d: &Path, root: &Path, out: &mut Vec<String>) {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                let p = e.path();
                let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                if p.is_dir() {
                    out.push(format!("{rel}/"));
                    walk(&p, root, out);
                } else {
                    out.push(format!("{rel}={}", std::fs::read_to_string(&p).unwrap()));
                }
            }
        }
        let mut v = Vec::new();
        walk(&self.root, &self.root, &mut v);
        v.sort();
        v
    }
}

fn to(folder: &str) -> Rule {
    Rule::new(1, RuleKind::MoveTo { folder: folder.into(), base: MoveBase::ScanRoot, missing: MissingPolicy::Error })
}

fn replace(find: &str, with: &str) -> Rule {
    Rule::new(2, RuleKind::FindReplace { find: find.into(), replace: with.into(), case_sensitive: true, regex: true, first_only: false, target: Target::Full })
}

#[test]
fn move_and_undo_leave_the_disk_as_it_was() {
    let b = sandbox(&["a.jpg", "b.jpg", "in/c.png", "jpg/old.txt"]);
    let before = b.tree();
    let r = b.run(&[to(r"{File.Ext}\sub")]);
    assert_eq!(r.done.len(), 4);
    assert_eq!(b.tree(), ["in/", "jpg/", "jpg/sub/", "jpg/sub/a.jpg=a.jpg", "jpg/sub/b.jpg=b.jpg", "png/", "png/sub/", "png/sub/c.png=in/c.png", "txt/", "txt/sub/", "txt/sub/old.txt=jpg/old.txt"]);
    // "jpg" was there before, so it is not ours to remove
    assert_eq!(r.created_dirs.len(), 5);
    let (u, blocked) = b.undo();
    assert!(blocked.is_empty() && u.kept_dirs.is_empty());
    assert_eq!(b.tree(), before);
}

#[test]
fn preview_shows_targets_and_new_folders() {
    let b = sandbox(&["a.jpg", "jpg/b.jpg"]);
    let files = b.files(false);
    let p = b.preview(&files, &[to("{File.Ext}")]);
    let by = |n: &str| p.rows.iter().zip(&files).find(|(_, f)| f.name() == n).unwrap().0;
    assert_eq!(by("a.jpg").dest_dir, Some(b.root.join("jpg")));
    assert_eq!(by("b.jpg").status, Status::Unchanged, "already in the right folder");
    assert!(p.plan.new_folders().is_empty());
    let p = b.preview(&files, &[to(r"x\y")]);
    assert_eq!(p.plan.new_folders(), [b.root.join("x"), b.root.join("x").join("y")]);
    assert_eq!(p.plan.units[0].kind, UnitKind::Folder);
}

#[test]
fn two_folders_aiming_at_one_name_are_both_refused() {
    let b = sandbox(&["one/a.txt", "two/A.txt", "two/b.txt"]);
    let p = b.preview(&b.files(false), &[to("all")]);
    let codes: Vec<&str> = p.rows.iter().map(|r| r.code).collect();
    assert_eq!(codes, ["DUPLICATE_TARGET", "DUPLICATE_TARGET", ""]);
}

#[test]
fn a_swap_across_folders_goes_through_a_temporary_name() {
    // one/x.txt → two/x.txt while two/x.txt → one/x.txt
    let b = sandbox(&["one/x.txt", "two/x.txt"]);
    let files = b.files(false);
    let props = files
        .iter()
        .map(|f| srs_core::plan::Proposal {
            id: f.id,
            source: f.path.clone(),
            new_name: "x.txt".into(),
            is_dir: false,
            dest_dir: Some(b.root.join(if f.parent().ends_with("one") { "two" } else { "one" })),
        })
        .collect();
    let snap: Snapshot = files.iter().map(|f| (f.id, (f.size, f.modified))).collect();
    let p = batch::prepare(props, &snap, RunLabels::default(), &|| Box::new(RealDisk::new()));
    let steps = &p.request.plan.steps;
    assert_eq!(steps.iter().map(|s| s.kind).collect::<Vec<_>>(), [StepKind::ToTemp, StepKind::Direct, StepKind::FromTemp]);
    assert_eq!(steps[0].from.parent(), steps[0].to.parent(), "the temporary name stays in the source folder");
    let before = b.tree();
    b.exec(p.request);
    assert_eq!(b.tree(), ["one/", "one/x.txt=two/x.txt", "two/", "two/x.txt=one/x.txt"]);
    b.undo();
    assert_eq!(b.tree(), before);
}

#[test]
fn a_chain_across_folders_runs_from_the_free_end() {
    // in/a.txt takes the place of out/a.txt, which moves on to out/b.txt
    let b = sandbox(&["in/a.txt", "out/a.txt"]);
    let r = b.run(&[Rule { condition: srs_core::rules::Condition { name_glob: "a.txt".into(), ..Default::default() }, ..to("out") }, Rule { id: 2, ..replace("nothing", "") }]);
    assert_eq!(r.done.len(), 0);
    let files = b.files(false);
    let id = |sub: &str| files.iter().find(|f| f.parent().ends_with(sub)).unwrap();
    let prop = |f: &FileEntry, n: &str| srs_core::plan::Proposal { id: f.id, source: f.path.clone(), new_name: n.into(), is_dir: false, dest_dir: Some(b.root.join("out")) };
    let props = vec![prop(id("in"), "a.txt"), prop(id("out"), "b.txt")];
    let snap: Snapshot = files.iter().map(|f| (f.id, (f.size, f.modified))).collect();
    let p = batch::prepare(props, &snap, RunLabels::default(), &|| Box::new(RealDisk::new()));
    assert_eq!(p.request.plan.units[0].kind, UnitKind::Chain);
    b.exec(p.request);
    assert_eq!(b.tree(), ["in/", "out/", "out/a.txt=in/a.txt", "out/b.txt=out/a.txt"]);
}

#[test]
fn unsafe_destinations_are_refused() {
    let b = sandbox(&["a.txt", "taken"]);
    let files = b.files(false);
    let code = |rule: Rule| b.preview(&files, &[rule]).rows.iter().find(|r| r.new_name == "a.txt").unwrap().code;
    assert_eq!(code(to("..")), "BAD_FOLDER");
    assert_eq!(code(to(r"x\..\..\y")), "BAD_FOLDER");
    assert_eq!(code(to(r"C:\y")), "BAD_FOLDER");
    assert_eq!(code(to(r"\y")), "BAD_FOLDER");
    assert_eq!(code(to(r"taken\x")), "FOLDER_IS_FILE");
}

#[test]
fn folders_are_not_renamed_in_a_run_that_moves_files() {
    let b = sandbox(&["sub/a.txt"]);
    let files = b.files(true);
    let p = b.preview(&files, &[to("x"), replace("^sub$", "sub2")]);
    let dir = p.rows.iter().zip(&files).find(|(_, f)| f.is_dir).unwrap().0;
    assert_eq!((dir.status, dir.code), (Status::Error, "MOVE_FILES_ONLY"));
    let p = b.preview(&files, &[to("x")]);
    assert_eq!(p.counts.error, 0, "a folder that keeps its name is no problem");
}

#[cfg(unix)]
fn link(target: &Path, at: &Path) {
    std::os::unix::fs::symlink(target, at).unwrap();
}
#[cfg(windows)]
fn link(target: &Path, at: &Path) {
    // Junctions need no special rights, unlike symbolic links.
    let ok = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(at).arg(target).output().unwrap();
    // mklink can fail and still report success
    assert!(ok.status.success() && std::fs::symlink_metadata(at).is_ok(), "{ok:?}");
}

#[test]
fn links_in_the_destination_are_refused_before_and_at_run_time() {
    let b = sandbox(&["a.txt", "b.txt"]);
    let outside = b.journal.with_file_name("outside");
    std::fs::create_dir(&outside).unwrap();
    let files = b.files(false);
    let ready = b.prepare(&files, &[to(r"dest\sub")]);
    // the folder appears as a link after the preview
    link(&outside, &b.root.join("dest"));
    let r = b.exec(ready.request);
    assert!(r.done.is_empty());
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0, "nothing may be written through the link");
    let p = b.preview(&files, &[to(r"dest\sub")]);
    assert!(p.rows.iter().all(|r| r.code == "LINK_IN_PATH"));
}

#[test]
fn undo_keeps_a_created_folder_that_holds_something_else() {
    let b = sandbox(&["a.txt"]);
    b.run(&[to(r"x\y")]);
    std::fs::write(b.root.join("x").join("mine.txt"), "mine").unwrap();
    let (u, _) = b.undo();
    assert_eq!(b.tree(), ["a.txt=a.txt", "x/", "x/mine.txt=mine"]);
    assert_eq!(u.kept_dirs, [b.root.join("x")]);
    assert_eq!(b.runs()[0].kept_dirs(), [b.root.join("x")]);
    assert_eq!(b.runs()[0].status(), RunStatus::Completed);
}

#[test]
fn undo_leaves_a_folder_that_was_replaced() {
    let b = sandbox(&["a.txt"]);
    b.run(&[to("x")]);
    std::fs::rename(b.root.join("x"), b.root.join("x-old")).unwrap();
    std::fs::create_dir(b.root.join("x")).unwrap();
    let runs = b.runs();
    let p = history::prepare_undo(&runs[0], &[]).unwrap();
    assert!(p.request.plan.removed_folders().is_empty());
    assert_eq!(p.blocked.len(), 1);
}

#[test]
fn undo_recreates_an_original_folder_that_is_gone() {
    let b = sandbox(&["old/deep/a.txt"]);
    b.run(&[to("x")]);
    std::fs::remove_dir_all(b.root.join("old")).unwrap();
    let (u, _) = b.undo();
    assert_eq!(b.tree(), ["old/", "old/deep/", "old/deep/a.txt=old/deep/a.txt"]);
    assert_eq!(u.created_dirs.len(), 2);
}

#[test]
fn no_empty_folder_is_left_when_its_files_are_skipped_or_the_run_stops() {
    let b = sandbox(&["a.txt"]);
    let files = b.files(false);
    let ready = b.prepare(&files, &[to(r"x\y")]);
    std::fs::write(b.root.join("a.txt"), "changed since").unwrap();
    let r = b.exec(ready.request);
    assert_eq!((r.skipped.len(), r.created_dirs.len()), (1, 0));
    assert_eq!(b.tree(), ["a.txt=changed since"]);
    assert!(b.original().created_dirs().is_empty());
}

#[test]
fn a_folder_that_cannot_be_created_fails_its_files_only() {
    let b = sandbox(&["a.jpg", "b.txt"]);
    let files = b.files(false);
    let ready = b.prepare(&files, &[to("{File.Ext}")]);
    std::fs::write(b.root.join("jpg"), "a file is in the way").unwrap();
    let r = b.exec(ready.request);
    assert_eq!((r.done.len(), r.failed.len()), (1, 1));
    assert_eq!(b.tree(), ["a.jpg=a.jpg", "jpg=a file is in the way", "txt/", "txt/b.txt=b.txt"]);
}

/// Cut a finished journal after the first record of kind `t` and put the disk
/// back to what it was at that moment, as if the process had been killed there.
fn cut_after(journal: &Path, t: &str) {
    let text = std::fs::read_to_string(journal).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    let at = lines.iter().position(|l| l.contains(&format!("\"t\":\"{t}\""))).unwrap();
    std::fs::write(journal, lines[..=at].join("\n") + "\n").unwrap();
}

#[test]
fn killed_between_creating_the_folder_and_moving_the_file() {
    for (cut, folder_there) in [("Intent", true), ("Intent", false), ("Made", true)] {
        let b = sandbox(&["a.txt"]);
        let r = b.run(&[to("x")]);
        std::fs::rename(b.root.join("x").join("a.txt"), b.root.join("a.txt")).unwrap();
        if !folder_there {
            std::fs::remove_dir(b.root.join("x")).unwrap();
        }
        cut_after(&r.journal, cut);
        let run = b.original();
        assert_eq!(run.status(), RunStatus::Interrupted);
        assert!(history::prepare_undo(&run, &[]).is_err());
        let found = history::inspect(&run);
        if cut == "Intent" {
            assert_eq!(found[0].state, if folder_there { Reconciled::Done } else { Reconciled::NotDone });
        }
        history::reconcile(&run, &found).unwrap();
        // resume, then undo the whole chain
        let p = history::prepare_resume(&b.original()).unwrap();
        b.exec(p.request);
        assert_eq!(b.tree(), ["x/", "x/a.txt=a.txt"], "{cut} {folder_there}");
        b.undo();
        assert_eq!(b.tree(), ["a.txt=a.txt"], "{cut} {folder_there}");
    }
}

#[test]
fn undo_follows_folders_renamed_in_the_same_run() {
    let b = sandbox(&["sub/deep/a.txt", "sub/b.txt"]);
    let before = b.tree();
    let files = b.files(true);
    let ready = b.prepare(&files, &[Rule::new(1, RuleKind::Affix { prefix: "n_".into(), suffix: String::new() })]);
    let r = b.exec(ready.request);
    assert_eq!(r.done.len(), files.len());
    assert!(b.root.join("n_sub").join("n_deep").join("n_a.txt").exists());
    let (u, blocked) = b.undo();
    assert!(blocked.is_empty(), "{blocked:?}");
    assert_eq!(u.done.len(), files.len());
    assert_eq!(b.tree(), before);
}

#[test]
fn a_second_run_is_refused_and_the_first_shows_as_in_progress() {
    let b = sandbox(&["a.txt"]);
    let files = b.files(false);
    let r = b.run(&[replace("a", "b")]);
    cut_after(&r.journal, "Intent");
    let lock = srs_core::lock::RunLock::acquire(&b.journal).unwrap();
    let run = b.original();
    assert_eq!(run.status(), RunStatus::InProgress);
    assert!(history::prepare_undo(&run, &[]).is_err());
    assert!(history::prepare_resume(&run).is_err());
    assert!(srs_core::lock::is_busy(&history::reconcile(&run, &[]).unwrap_err()));
    let ready = b.prepare(&b.files(false), &[replace("b", "c")]);
    let e = execute(ready.request, &b.journal, &AtomicBool::new(false), &mut |_| {}).unwrap_err();
    assert!(srs_core::lock::is_busy(&e));
    assert_eq!(b.runs().len(), 1, "no journal is written for a run that did not start");
    drop(lock);
    assert_eq!(b.original().status(), RunStatus::Interrupted);
    let _ = files;
}

/// `fixtures/journal-v1.jsonl` has the format used before the journal had a version field.
#[test]
fn a_version_1_journal_can_still_be_undone() {
    let b = sandbox(&["Hue_001.jpg", "b.txt", "a.txt"]);
    let sep = std::path::MAIN_SEPARATOR.to_string();
    let base = serde_json::to_string(&(b.root.to_string_lossy() + sep.as_str())).unwrap();
    let text = include_str!("fixtures/journal-v1.jsonl").replace("{ROOT}/", base.trim_matches('"'));
    std::fs::create_dir_all(&b.journal).unwrap();
    std::fs::write(b.journal.join("run-20261201-101500-00aa.jsonl"), text).unwrap();
    let run = b.original();
    assert_eq!((run.header.schema_version, run.status()), (1, RunStatus::Completed));
    b.undo();
    // the run had swapped a.txt and b.txt
    assert_eq!(b.tree(), ["IMG_0412.jpg=Hue_001.jpg", "a.txt=b.txt", "b.txt=a.txt"]);
}
