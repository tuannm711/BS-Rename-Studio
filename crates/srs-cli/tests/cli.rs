//! Runs the real `srs` binary on temporary folders.

use serde_json::Value;
use srs_core::history::{self, RunStatus};
use srs_core::lock::RunLock;
use srs_core::preset::Preset;
use srs_core::rules::{MissingPolicy, MoveBase, Rule, RuleKind};
use srs_core::workspace::{Mode, WorkspaceFile};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct Env {
    tmp: tempfile::TempDir,
    root: PathBuf,
}

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

impl Out {
    fn json(&self) -> Value {
        let v: Value = serde_json::from_str(&self.stdout).unwrap_or_else(|e| panic!("{e}\n{}\n{}", self.stdout, self.stderr));
        assert_eq!(v["schema_version"], 1);
        assert_eq!(v["exit_code"], self.code);
        v
    }
}

fn env(files: &[&str]) -> Env {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("Ảnh Huế");
    for f in files {
        let p = root.join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, f).unwrap();
    }
    Env { tmp, root }
}

impl Env {
    fn journal(&self) -> PathBuf {
        self.tmp.path().join("data").join("journal")
    }
    fn cmd(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_srs"));
        c.args(args).env("SRS_DATA_DIR", self.tmp.path().join("data"));
        c
    }
    fn srs(&self, args: &[&str]) -> Out {
        let o = self.cmd(args).output().unwrap();
        Out { code: o.status.code().unwrap(), stdout: String::from_utf8(o.stdout).unwrap(), stderr: String::from_utf8(o.stderr).unwrap() }
    }
    fn preset(&self, rules: Vec<Rule>) -> String {
        let p = Preset { schema_version: 1, id: "t".into(), name: "Thử".into(), category: Default::default(), description: String::new(), favorite: false, builtin: false, rules };
        let f = self.tmp.path().join("preset.json");
        std::fs::write(&f, serde_json::to_string(&p).unwrap()).unwrap();
        f.display().to_string()
    }
    fn root(&self) -> String {
        self.root.display().to_string()
    }
    fn names(&self) -> Vec<String> {
        fn walk(d: &Path, root: &Path, v: &mut Vec<String>) {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, root, v);
                    if std::fs::read_dir(&p).unwrap().next().is_none() {
                        v.push(p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/") + "/");
                    }
                } else {
                    v.push(p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
                }
            }
        }
        let mut v = Vec::new();
        walk(&self.root, &self.root, &mut v);
        v.sort();
        v
    }
}

fn prefix(p: &str) -> Vec<Rule> {
    vec![Rule::new(1, RuleKind::Affix { prefix: p.into(), suffix: String::new() })]
}

#[test]
fn preview_rename_and_undo() {
    let e = env(&["a.txt", "Đường/b.txt"]);
    let (preset, root) = (e.preset(prefix("x_")), e.root());
    let before = e.names();

    let o = e.srs(&["preview", "--preset", &preset, "--input", &root, "--json"]);
    let v = o.json();
    assert_eq!((o.code, &v["dry_run"], &v["counts"]["to_change"]), (0, &Value::Bool(true), &Value::from(2)));
    assert!(v["items"][1]["to"].as_str().unwrap().ends_with("x_b.txt"));
    assert!(o.stderr.contains("--yes"));
    let o = e.srs(&["rename", "--preset", &preset, "--input", &root]);
    assert_eq!(o.code, 0);
    assert!(o.stdout.contains("x_a.txt"));
    assert_eq!(e.names(), before, "nothing changes without --yes");
    assert!(!e.journal().exists());

    let v = e.srs(&["rename", "--preset", &preset, "--input", &root, "--yes", "--json"]).json();
    assert_eq!((&v["exit_code"], &v["run"]["done"]), (&Value::from(0), &Value::from(2)));
    assert_eq!(e.names(), ["x_a.txt", "Đường/x_b.txt"]);
    let id = v["run"]["run_id"].as_str().unwrap().to_string();

    let h = e.srs(&["history", "--json"]).json();
    assert_eq!((&h["runs"][0]["run_id"], &h["runs"][0]["status"]), (&Value::from(id.clone()), &Value::from("completed")));
    assert!(e.srs(&["history"]).stdout.contains(&id));

    assert_eq!(e.srs(&["undo", &id]).code, 0);
    assert_eq!(e.names().len(), 2);
    assert_ne!(e.names(), before);
    let u = e.srs(&["undo", &id, "--yes", "--json"]).json();
    assert_eq!(u["run"]["done"], 2);
    assert_eq!(e.names(), before);
    assert_eq!(e.srs(&["undo", &id, "--yes"]).code, 1, "already undone");
}

#[test]
fn any_error_stops_everything_unless_told_otherwise() {
    let e = env(&["a.txt", "b.txt", "x_b.txt"]);
    // x_b.txt is taken for b.txt, and stays where it is
    let rules = vec![Rule { condition: srs_core::rules::Condition { name_glob: "?.txt".into(), ..Default::default() }, ..prefix("x_").remove(0) }];
    let (preset, root) = (e.preset(rules), e.root());
    let o = e.srs(&["rename", "--preset", &preset, "--input", &root, "--yes", "--json"]);
    assert_eq!(o.code, 1);
    assert_eq!(o.json()["items"].as_array().unwrap().iter().filter(|i| i["code"] == "TARGET_EXISTS").count(), 1);
    assert_eq!(e.names(), ["a.txt", "b.txt", "x_b.txt"]);
    let o = e.srs(&["rename", "--preset", &preset, "--input", &root, "--yes", "--skip-errors", "--json"]);
    assert_eq!((o.code, &o.json()["run"]["done"]), (2, &Value::from(1)));
    assert_eq!(e.names(), ["b.txt", "x_a.txt", "x_b.txt"]);
    assert_eq!(std::fs::read_to_string(e.root.join("x_b.txt")).unwrap(), "x_b.txt");
}

#[test]
fn workspaces_and_folders() {
    let e = env(&["a.jpg", "b.png"]);
    let file = e.tmp.path().join("w.srsw");
    let rule = Rule::new(1, RuleKind::MoveTo { folder: r"{File.Ext}\in".into(), base: MoveBase::ScanRoot, missing: MissingPolicy::Error });
    let w = WorkspaceFile { inputs: vec![e.root.clone()], mode: Mode::Advanced, advanced_rules: vec![rule], ..Default::default() };
    w.save(&file).unwrap();
    let v = e.srs(&["rename", "--workspace", file.to_str().unwrap(), "--yes", "--json"]).json();
    assert_eq!(v["run"]["created_folders"].as_array().unwrap().len(), 4);
    assert_eq!(e.names(), ["jpg/in/a.jpg", "png/in/b.png"]);
    let id = v["run"]["run_id"].as_str().unwrap();
    assert_eq!(e.srs(&["undo", id, "--yes"]).code, 0);
    assert_eq!(e.names(), ["a.jpg", "b.png"]);
}

#[test]
fn mistakes() {
    let e = env(&["a.txt"]);
    let root = e.root();
    assert_eq!(e.srs(&["rename", "--yes"]).code, 1);
    let o = e.srs(&["rename", "--preset", "no.such", "--input", &root, "--yes", "--json"]);
    assert_eq!(o.code, 1);
    assert!(o.json()["error"]["en"].as_str().unwrap().contains("no.such"));
    assert_eq!(e.srs(&["rename", "--preset", "sys.title-case", "--input", "/no/such/folder", "--yes"]).code, 1);
    assert_eq!(e.srs(&["undo", "run-x", "--yes"]).code, 1);
    assert!(e.srs(&["--version"]).stdout.contains(env!("CARGO_PKG_VERSION")));
    // a newer file is refused by its version
    let f = e.tmp.path().join("new.srsw");
    std::fs::write(&f, r#"{"schema_version":2,"advanced_rules":[{"id":1,"kind":{"type":"Unheard"}}]}"#).unwrap();
    let o = e.srs(&["preview", "--workspace", f.to_str().unwrap()]);
    assert!(o.code == 1 && o.stderr.contains('2'), "{}", o.stderr);
    assert_eq!(e.names(), ["a.txt"]);
}

#[test]
fn the_lock_works_across_processes() {
    let e = env(&["a.txt"]);
    let (preset, root) = (e.preset(prefix("x_")), e.root());
    let lock = RunLock::acquire(&e.journal()).unwrap();
    let o = e.srs(&["rename", "--preset", &preset, "--input", &root, "--yes", "--json"]);
    assert_eq!(o.code, 3, "{}", o.stderr);
    o.json();
    assert_eq!(e.names(), ["a.txt"]);
    drop(lock);
    assert_eq!(e.srs(&["rename", "--preset", &preset, "--input", &root, "--yes"]).code, 0);
}

/// Kill a run half way: the lock goes with the process, the run shows as
/// interrupted, and checking the disk, resuming and undoing bring every file back.
#[test]
fn a_killed_run_can_be_recovered() {
    // SRS_TEST_FILES=20000 for the large run before a release
    let count = std::env::var("SRS_TEST_FILES").ok().and_then(|n| n.parse().ok()).unwrap_or(3000);
    let names: Vec<String> = (0..count).map(|i| format!("{i:04}.txt")).collect();
    let e = env(&names.iter().map(|s| s.as_str()).collect::<Vec<_>>());
    let rules = vec![
        Rule::new(1, RuleKind::MoveTo { folder: r"{File.Ext}\in".into(), base: MoveBase::ScanRoot, missing: MissingPolicy::Error }),
        prefix("x_").remove(0),
    ];
    let (preset, root) = (e.preset(rules), e.root());
    let before = e.names();
    let mut run = e.cmd(&["rename", "--preset", &preset, "--input", &root, "--yes"]).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    let dest = e.root.join("txt").join("in");
    while std::fs::read_dir(&dest).map(|d| d.count()).unwrap_or(0) < 20 {
        assert!(run.try_wait().unwrap().is_none(), "ended before it could be killed");
    }
    let busy = e.srs(&["history", "--json"]).json();
    let status = busy["runs"][0]["status"].clone();
    run.kill().unwrap();
    let ended = run.wait().unwrap();
    assert!(!ended.success(), "the run finished before it could be killed");
    assert_eq!(status, "in_progress");

    let runs = history::list_runs(&e.journal()).0;
    assert_eq!(runs[0].status(), RunStatus::Interrupted);
    let id = runs[0].header.run_id.clone();
    let o = e.srs(&["undo", &id, "--yes", "--json"]);
    assert_eq!(o.code, 1, "an interrupted run is not undone from here");
    assert_eq!(e.names().len(), before.len());

    history::reconcile(&runs[0], &history::inspect(&runs[0])).unwrap();
    let run = history::load_run(&runs[0].path).unwrap();
    let rest = history::prepare_resume(&run).unwrap();
    assert!(rest.blocked.is_empty() && !rest.restorable.is_empty());
    srs_core::exec::execute(rest.request, &e.journal(), &Default::default(), &mut |_| {}).unwrap();
    assert!(e.names().iter().all(|n| n.starts_with("txt/in/x_")));
    assert_eq!(e.srs(&["undo", &id, "--yes"]).code, 0);
    assert_eq!(e.names(), before);
}
