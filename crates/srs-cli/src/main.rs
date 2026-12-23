//! `srs`: Smart Rename Studio from the command line.
//!
//! A thin front end over `srs-core`: the same settings, presets, preview, safety
//! checks and journals as the app. Results go to stdout, messages to stderr.

mod args;

use args::{Args, Command, Source};
use serde_json::{json, Value};
use srs_core::batch::{self, RunLabels, Snapshot};
use srs_core::exec::{self, ExecReport, ExecRequest};
use srs_core::history::{self, RunInfo};
use srs_core::journal::RunKind;
use srs_core::lang::tr;
use srs_core::lock;
use srs_core::mapping::{self, MappingOutput};
use srs_core::metadata::{self, MetaOptions, MetadataRecord};
use srs_core::model::FileEntry;
use srs_core::plan::RealDisk;
use srs_core::preset::{self, Preset};
use srs_core::preview::{self, Preview, Status};
use srs_core::rules::{Compiled, Rule};
use srs_core::scan::{self, ScanOptions};
use srs_core::settings::{Language, Settings};
use srs_core::workspace::{MappingSource, Mode, WorkspaceFile};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

/// Version of the `--json` output.
const JSON_VERSION: u32 = 1;

const DONE: i32 = 0;
/// Nothing was changed because of an error.
const REFUSED: i32 = 1;
/// The run ended, but some files were skipped or failed.
const PARTIAL: i32 = 2;
/// Another run holds the lock.
const BUSY: i32 = 3;

type Text = (String, String);

fn text(vi: impl Into<String>, en: impl Into<String>) -> Text {
    (vi.into(), en.into())
}

struct Ui {
    en: bool,
    json: bool,
}

impl Ui {
    fn pick(&self, t: &Text) -> String {
        if self.en { t.1.clone() } else { t.0.clone() }
    }
    /// A message for the person, never part of the result.
    fn note(&self, t: Text) {
        let _ = writeln!(std::io::stderr(), "{}", self.pick(&t));
    }
    /// The result. Errors are ignored: a closed pipe (`srs … | more`) must not stop a run.
    fn out(&self, line: &str) {
        let _ = writeln!(std::io::stdout(), "{line}");
    }
    fn print_json(&self, command: &str, code: i32, mut body: Value) {
        body["schema_version"] = json!(JSON_VERSION);
        body["command"] = json!(command);
        body["exit_code"] = json!(code);
        self.out(&serde_json::to_string_pretty(&body).unwrap_or_default());
    }
    /// Report an error that stopped the command.
    fn refuse(&self, command: &str, code: i32, t: Text) -> i32 {
        if self.json {
            self.print_json(command, code, json!({ "error": message(&t) }));
        }
        self.note(t);
        code
    }
}

fn message(t: &Text) -> Value {
    json!({ "vi": t.0, "en": t.1 })
}

const HELP_VI: &str = "\
Smart Rename Studio — dòng lệnh

  srs preview (--workspace FILE | --preset ID|FILE --input PATH…) [--json]
  srs rename  (--workspace FILE | --preset ID|FILE --input PATH…) [--yes] [--skip-errors] [--json]
  srs history [--json]
  srs undo RUN_ID [--yes] [--json]

  --yes          Thực hiện thật. Không có nó, rename và undo chỉ cho xem trước.
  --skip-errors  Vẫn đổi các file hợp lệ khi có file lỗi. Mặc định: có lỗi thì không đổi file nào.
  --json         In kết quả dạng JSON ra stdout; thông báo ra stderr.

Mã thoát: 0 xong · 1 không đổi gì vì có lỗi · 2 xong nhưng có file bị bỏ qua hoặc lỗi · 3 lần chạy khác đang giữ khoá";

const HELP_EN: &str = "\
Smart Rename Studio — command line

  srs preview (--workspace FILE | --preset ID|FILE --input PATH…) [--json]
  srs rename  (--workspace FILE | --preset ID|FILE --input PATH…) [--yes] [--skip-errors] [--json]
  srs history [--json]
  srs undo RUN_ID [--yes] [--json]

  --yes          Really do it. Without it, rename and undo only show what would happen.
  --skip-errors  Rename the valid files even if others have errors. Default: any error stops everything.
  --json         Print the result as JSON to stdout; messages go to stderr.

Exit codes: 0 done · 1 nothing changed because of an error · 2 done, but some files were skipped or failed · 3 another run holds the lock";

fn main() {
    let settings = Settings::load();
    let en = settings.language == Language::En;
    srs_core::lang::set_english(en);
    let code = match args::parse(std::env::args_os().skip(1)) {
        Err(t) => {
            let ui = Ui { en, json: false };
            ui.note(t);
            ui.note(text("Xem cách dùng: srs --help", "Usage: srs --help"));
            REFUSED
        }
        Ok(Args { command, json }) => {
            let ui = Ui { en, json };
            match command {
                Command::Help => {
                    ui.out(if en { HELP_EN } else { HELP_VI });
                    DONE
                }
                Command::Version => {
                    ui.out(concat!("srs ", env!("CARGO_PKG_VERSION")));
                    DONE
                }
                Command::Preview { source } => rename(&ui, &settings, "preview", source, false, false),
                Command::Rename { source, yes, skip_errors } => rename(&ui, &settings, "rename", source, yes, skip_errors),
                Command::History => show_history(&ui),
                Command::Undo { run_id, yes } => undo(&ui, &run_id, yes),
            }
        }
    };
    let _ = std::io::stdout().flush();
    std::process::exit(code);
}

// ------------------------------------------------------------------ rename

/// What to run: files and either rules or a spreadsheet.
struct Job {
    name: String,
    workspace: String,
    inputs: Vec<PathBuf>,
    rules: Vec<Rule>,
    mapping: Option<MappingSource>,
}

fn load_preset(name: &str) -> Result<Preset, Text> {
    let known = || {
        let mut v = preset::builtin();
        v.extend(preset::load_user(&preset::presets_dir()).0);
        v
    };
    if let Some(p) = known().into_iter().find(|p| p.id == name) {
        return Ok(p);
    }
    let path = Path::new(name);
    if !path.is_file() {
        return Err(text(format!("Không có mẫu hay file nào tên “{name}”"), format!("No preset or file named “{name}”")));
    }
    let list = std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|s| preset::import_json(&s)).map_err(|e| text(format!("Không đọc được mẫu: {e}"), format!("Cannot read the preset: {e}")))?;
    let n = list.len();
    match (list.into_iter().next(), n) {
        (Some(p), 1) => Ok(p),
        _ => Err(text(format!("File mẫu phải có đúng một mẫu, file này có {n}"), format!("The preset file must hold exactly one preset, this one holds {n}"))),
    }
}

fn load_job(source: Source) -> Result<Job, Text> {
    match source {
        Source::Workspace(p) => {
            let p = std::path::absolute(&p).unwrap_or(p);
            let w = WorkspaceFile::load(&p).map_err(|e| (e.clone(), e))?;
            let rules = w.active_rules();
            let mapping = if w.mode == Mode::Mapping { w.mapping } else { None };
            if rules.is_empty() && mapping.is_none() {
                return Err(text("Workspace chưa có quy tắc nào", "The workspace has no rules"));
            }
            if w.inputs.is_empty() {
                return Err(text("Workspace chưa có thư mục hay file nào", "The workspace has no folders or files"));
            }
            Ok(Job { name: w.name, workspace: p.display().to_string(), inputs: w.inputs, rules, mapping })
        }
        Source::Preset { preset, inputs } => {
            let p = load_preset(&preset)?;
            Ok(Job { name: p.name.clone(), workspace: p.name, inputs, rules: p.rules, mapping: None })
        }
    }
}

fn load_mapping(m: &MappingSource) -> Result<mapping::Table, String> {
    if !mapping::is_spreadsheet(&m.path) {
        return mapping::read_csv(&m.path, m.csv);
    }
    let sheet = match &m.sheet {
        Some(s) => s.clone(),
        None => mapping::sheet_names(&m.path)?.into_iter().next().ok_or_else(|| tr("Bảng tính không có sheet nào", "The spreadsheet has no sheets"))?,
    };
    mapping::read_sheet(&m.path, &sheet, m.header_row)
}

struct Seen {
    files: Vec<FileEntry>,
    preview: Preview,
    mapping: Option<MappingOutput>,
    /// Paths the scan could not read or did not follow.
    not_scanned: Vec<(PathBuf, String)>,
}

fn look(job: &Job, s: &Settings) -> Result<Seen, Text> {
    for i in &job.inputs {
        if !srs_core::fsops::exists(i) {
            return Err(text(format!("Không tìm thấy {}", i.display()), format!("Not found: {}", i.display())));
        }
    }
    let opts = ScanOptions { recursive: s.recursive, skip_hidden: s.skip_hidden, include_folders: s.include_folders, max_files: s.max_files };
    let found = scan::scan(&job.inputs, opts, &AtomicU64::new(1), &AtomicBool::new(false), &|_| {});
    if found.truncated {
        return Err(text(format!("Có hơn {} mục — vượt giới hạn trong Cài đặt", s.max_files), format!("More than {} items, the limit in Settings", s.max_files)));
    }
    let mut files = found.files;
    // The same file can come from two inputs.
    let mut seen = HashSet::new();
    files.retain(|f| seen.insert(srs_core::names::fold_path(&f.path)));

    let meta_opts = MetaOptions { allow_gps: s.allow_gps };
    let opts = preview::Options { time_policy: s.time_policy, allow_ext_change: s.allow_ext_change };
    let excluded = HashSet::new();
    let disk = RealDisk::new();
    let (preview, mapping) = match &job.mapping {
        Some(m) => {
            let table = load_mapping(m).map_err(|e| (e.clone(), e))?;
            let meta = metadata::read_all(&files, meta_opts);
            let out = mapping::run(&files, &table, &m.config, &meta, s.time_policy);
            (preview::compute(&files, &excluded, &meta, preview::Source::Mapping(&out), opts, &disk), Some(out))
        }
        None => {
            let meta: HashMap<u64, MetadataRecord> = match Compiled::new(&job.rules) {
                Ok(c) if c.needs_metadata() => metadata::read_all(&files, meta_opts),
                _ => HashMap::new(),
            };
            (preview::compute(&files, &excluded, &meta, preview::Source::Rules(&job.rules), opts, &disk), None)
        }
    };
    if let Some(e) = &preview.rule_error {
        return Err(text(format!("Quy tắc {}: {}", e.rule_index + 1, e.vi), format!("Rule {}: {}", e.rule_index + 1, e.en)));
    }
    Ok(Seen { files, preview, mapping, not_scanned: found.skipped })
}

fn target(f: &FileEntry, r: &preview::Row) -> PathBuf {
    r.dest_dir.as_deref().unwrap_or(f.parent()).join(&r.new_name)
}

impl Seen {
    /// Rows of the table that found no file; they are errors without a file.
    fn lost_rows(&self) -> Vec<&mapping::RowResult> {
        self.mapping.iter().flat_map(|m| m.rows.iter()).filter(|r| r.file.is_none() && r.status.is_error()).collect()
    }

    fn errors(&self) -> usize {
        self.preview.counts.error + self.lost_rows().len()
    }

    fn json(&self) -> Value {
        let items: Vec<Value> = self
            .files
            .iter()
            .zip(&self.preview.rows)
            .map(|(f, r)| {
                json!({
                    "from": f.path, "to": target(f, r), "status": r.status.code(), "code": r.code,
                    "message": message(&(r.vi.clone(), r.en.clone())), "via_temp": r.via_temp,
                })
            })
            .collect();
        let c = &self.preview.counts;
        json!({
            "counts": { "total": c.total, "to_change": c.changes(), "moving": c.moving, "warnings": c.warning, "errors": self.errors(), "unchanged": c.unchanged, "skipped": c.skipped },
            "items": items,
            "new_folders": self.preview.new_dirs,
            "table_errors": self.lost_rows().iter().map(|r| json!({ "row": r.row, "key": r.key, "code": r.status.code(), "message": message(&(r.vi.clone(), r.en.clone())) })).collect::<Vec<_>>(),
            "not_scanned": self.not_scanned.iter().map(|(p, e)| json!({ "path": p, "reason": e })).collect::<Vec<_>>(),
        })
    }

    fn print(&self, ui: &Ui) {
        for (f, r) in self.files.iter().zip(&self.preview.rows) {
            let from = f.rel_path();
            let why = ui.pick(&(r.vi.clone(), r.en.clone()));
            match r.status {
                Status::Ok | Status::Warning => {
                    let to = target(f, r);
                    let to = to.strip_prefix(&f.root).unwrap_or(&to).display().to_string();
                    let note = if r.status == Status::Warning { format!("   ({why})") } else { String::new() };
                    ui.out(&format!("  {from}  →  {to}{note}"));
                }
                Status::Error => ui.out(&format!("! {from}  —  {} {why}", r.code)),
                Status::Skipped => ui.out(&format!("- {from}  —  {why}")),
                _ => {}
            }
        }
        for r in self.lost_rows() {
            ui.out(&format!("! {} {} “{}”  —  {}", if ui.en { "row" } else { "dòng" }, r.row, r.key, ui.pick(&(r.vi.clone(), r.en.clone()))));
        }
        let c = &self.preview.counts;
        ui.out(&ui.pick(&text(
            format!("{} mục: {} sẽ đổi, {} lỗi, {} giữ nguyên hoặc bỏ qua", c.total, c.changes(), self.errors(), c.unchanged + c.skipped),
            format!("{} items: {} to rename, {} errors, {} unchanged or skipped", c.total, c.changes(), self.errors(), c.unchanged + c.skipped),
        )));
        if !self.preview.new_dirs.is_empty() {
            let n = self.preview.new_dirs.len();
            ui.out(&ui.pick(&text(format!("Sẽ tạo {n} thư mục"), format!("{n} folders will be created"))));
        }
    }
}

/// `srs preview` and `srs rename`: the same work, up to the point where files change.
fn rename(ui: &Ui, s: &Settings, cmd: &str, source: Source, yes: bool, skip_errors: bool) -> i32 {
    let (job, seen) = match load_job(source).and_then(|j| look(&j, s).map(|seen| (j, seen))) {
        Ok(x) => x,
        Err(t) => return ui.refuse(cmd, REFUSED, t),
    };
    for (p, e) in &seen.not_scanned {
        ui.note(text(format!("Không quét: {} — {e}", p.display()), format!("Not scanned: {} — {e}", p.display())));
    }
    let finish = |code: i32, dry_run: bool, run: Value| {
        if ui.json {
            let mut body = seen.json();
            body["dry_run"] = json!(dry_run);
            body["run"] = run;
            ui.print_json(cmd, code, body);
        }
        code
    };
    if !ui.json {
        seen.print(ui);
    }
    if !yes {
        ui.note(text("Mới chỉ xem trước, chưa đổi file nào. Thêm --yes vào lệnh rename để thực hiện.", "Preview only, nothing was changed. Use rename with --yes to do it."));
        return finish(DONE, true, Value::Null);
    }
    if seen.errors() > 0 && !skip_errors {
        ui.note(text("Có lỗi nên không đổi file nào. Sửa lỗi, hoặc dùng --skip-errors để đổi các file còn lại.", "There are errors, so nothing was changed. Fix them, or use --skip-errors to rename the rest."));
        return finish(REFUSED, false, Value::Null);
    }
    if seen.preview.proposals.is_empty() {
        let code = if seen.errors() > 0 { REFUSED } else { DONE };
        ui.note(text("Không có file nào cần đổi.", "There is nothing to rename."));
        return finish(code, false, Value::Null);
    }
    let snapshot: Snapshot = seen.files.iter().map(|f| (f.id, (f.size, f.modified))).collect();
    let labels = RunLabels {
        label: format!("{} · {}", job.name, if ui.en { "command line" } else { "dòng lệnh" }),
        workspace: job.workspace.clone(),
        rule_summary: match &job.mapping {
            Some(m) => format!("Excel/CSV: {}", m.path.display()),
            None => job.rules.iter().filter(|r| r.enabled).map(|r| r.title()).collect::<Vec<_>>().join(" → "),
        },
    };
    let prepared = batch::prepare(seen.preview.proposals.clone(), &snapshot, labels, &|| Box::new(RealDisk::new()));
    let left_out: Vec<Value> = prepared.skipped.iter().map(|x| json!({ "name": x.name, "code": x.code, "message": message(&(x.vi.clone(), x.en.clone())) })).collect();
    for x in &prepared.skipped {
        ui.note(text(format!("! {} — {}", x.name, x.vi), format!("! {} — {}", x.name, x.en)));
    }
    if prepared.request.items.is_empty() || (!prepared.skipped.is_empty() && !skip_errors) {
        ui.note(text("Không đổi file nào.", "Nothing was changed."));
        return finish(REFUSED, false, json!({ "not_started": left_out }));
    }
    let incomplete = !prepared.skipped.is_empty() || seen.errors() > 0;
    match execute(ui, prepared.request) {
        Err((code, t)) => {
            ui.note(t);
            finish(code, false, Value::Null)
        }
        Ok((rep, mut run)) => {
            run["not_started"] = json!(left_out);
            let code = if clean(&rep) && !incomplete { DONE } else { PARTIAL };
            finish(code, false, run)
        }
    }
}

// ------------------------------------------------------------------ running

fn clean(r: &ExecReport) -> bool {
    r.skipped.is_empty() && r.failed.is_empty() && r.stuck.is_empty() && !r.cancelled && r.aborted.is_none()
}

/// Run a request, with Ctrl+C stopping it between two groups of files, and say how it went.
fn execute(ui: &Ui, req: ExecRequest) -> Result<(ExecReport, Value), (i32, Text)> {
    let cancel = Arc::new(AtomicBool::new(false));
    let c = cancel.clone();
    if let Err(e) = ctrlc::set_handler(move || c.store(true, Ordering::SeqCst)) {
        ui.note(text(format!("Ctrl+C sẽ dừng ngay lập tức ({e})"), format!("Ctrl+C will stop at once ({e})")));
    }
    let names: HashMap<u64, PathBuf> = req.items.iter().map(|i| (i.id, i.from.clone())).collect();
    let rep = exec::execute(req, &history::journal_dir(), &cancel, &mut |_| {}).map_err(|e| {
        if lock::is_busy(&e) {
            (BUSY, text(lock::BUSY.0, lock::BUSY.1))
        } else {
            (REFUSED, text(format!("Không bắt đầu được: {e}"), format!("Could not start: {e}")))
        }
    })?;
    let list = |v: &[(u64, String, String)]| v.iter().map(|(id, vi, en)| json!({ "path": names.get(id), "message": message(&(vi.clone(), en.clone())) })).collect::<Vec<_>>();
    for (id, vi, en) in rep.skipped.iter().chain(&rep.failed) {
        let n = names.get(id).map(|p| p.display().to_string()).unwrap_or_default();
        ui.note(text(format!("! {n} — {vi}"), format!("! {n} — {en}")));
    }
    for d in &rep.kept_dirs {
        ui.note(text(format!("Giữ lại thư mục còn chứa file: {}", d.display()), format!("Kept a folder that is not empty: {}", d.display())));
    }
    if rep.cancelled {
        ui.note(text("Đã dừng theo yêu cầu.", "Stopped as requested."));
    }
    if let Some(e) = &rep.aborted {
        ui.note(text(format!("Đã dừng vì không ghi được nhật ký ({e}). Mở Lịch sử trong ứng dụng để đối chiếu."), format!("Stopped because the journal could not be written ({e}). Open History in the app to check the disk.")));
    }
    if !ui.json {
        ui.out(&ui.pick(&text(
            format!("{}: {} xong, {} bỏ qua, {} lỗi", rep.run_id, rep.done.len(), rep.skipped.len(), rep.failed.len()),
            format!("{}: {} done, {} skipped, {} failed", rep.run_id, rep.done.len(), rep.skipped.len(), rep.failed.len()),
        )));
    }
    let run = json!({
        "run_id": rep.run_id, "journal": rep.journal, "done": rep.done.len(), "skipped": list(&rep.skipped), "failed": list(&rep.failed),
        "stuck": rep.stuck.iter().map(|id| json!(names.get(id))).collect::<Vec<_>>(),
        "stopped": rep.cancelled, "aborted": rep.aborted, "created_folders": rep.created_dirs, "kept_folders": rep.kept_dirs,
    });
    Ok((rep, run))
}

// ------------------------------------------------------------------ history

fn kind(k: RunKind) -> &'static str {
    match k {
        RunKind::Rename => "rename",
        RunKind::Undo => "undo",
        RunKind::Resume => "resume",
    }
}

fn show_history(ui: &Ui) -> i32 {
    let (runs, bad) = history::list_runs(&history::journal_dir());
    let mut rows = Vec::new();
    for r in &runs {
        let (at_new, at_old, unknown) = r.counts_after(&history::follow_ups(r, &runs));
        let st = r.status();
        if ui.json {
            rows.push(json!({
                "run_id": r.header.run_id, "kind": kind(r.header.kind), "created": r.header.created, "label": r.header.label, "status": st.code(), "journal": r.path,
                "items": r.header.items.len(), "at_new_name": at_new, "at_old_name": at_old, "unknown": unknown, "undone_by": r.undone_by, "resumed_by": r.resumed_by,
            }));
        } else {
            let when = r.header.created.get(..16).unwrap_or(&r.header.created).replace('T', " ");
            ui.out(&format!("{}  {when}  {:<7} {:<13} {:>6}  {}", r.header.run_id, kind(r.header.kind), if ui.en { st.label_en() } else { st.label_vi() }, r.header.items.len(), r.header.label));
        }
    }
    for (p, e) in &bad {
        ui.note(text(format!("Không đọc được {}: {e}", p.display()), format!("Cannot read {}: {e}", p.display())));
    }
    if ui.json {
        let bad: Vec<Value> = bad.iter().map(|(p, e)| json!({ "path": p, "reason": e })).collect();
        ui.print_json("history", DONE, json!({ "runs": rows, "unreadable": bad }));
    } else if runs.is_empty() {
        ui.note(text("Chưa có lần chạy nào.", "No runs yet."));
    }
    DONE
}

fn undo(ui: &Ui, run_id: &str, yes: bool) -> i32 {
    let cmd = "undo";
    let (runs, _) = history::list_runs(&history::journal_dir());
    let Some(run) = runs.iter().find(|r| r.header.run_id == run_id) else {
        return ui.refuse(cmd, REFUSED, text(format!("Không có lần chạy {run_id}"), format!("No run {run_id}")));
    };
    if run.status() == history::RunStatus::InProgress {
        return ui.refuse(cmd, BUSY, text(lock::BUSY.0, lock::BUSY.1));
    }
    if run.needs_reconcile() {
        return ui.refuse(
            cmd,
            REFUSED,
            text(
                "Lần chạy bị gián đoạn. Mở Smart Rename Studio → Lịch sử & khôi phục để đối chiếu với ổ đĩa rồi hãy hoàn tác.",
                "This run was interrupted. Open Smart Rename Studio → History & recovery and check the disk before undoing it.",
            ),
        );
    }
    let p = match history::prepare_undo(run, &history::follow_ups(run, &runs)) {
        Ok(p) => p,
        Err(t) => return ui.refuse(cmd, REFUSED, t),
    };
    let body = json!({
        "run_id": run_id,
        "items": p.restorable.iter().map(|(_, a, b)| json!({ "from": a, "to": b })).collect::<Vec<_>>(),
        "kept": p.blocked.iter().map(|b| json!({ "name": b.name, "message": message(&(b.vi.clone(), b.en.clone())) })).collect::<Vec<_>>(),
        "new_folders": p.request.plan.new_folders(),
        "removed_folders": p.request.plan.removed_folders(),
    });
    let finish = |code: i32, dry_run: bool, run: Value| {
        if ui.json {
            let mut body = body.clone();
            body["dry_run"] = json!(dry_run);
            body["run"] = run;
            ui.print_json(cmd, code, body);
        }
        code
    };
    if !ui.json {
        print_undo(ui, run, &p);
    }
    if !yes {
        ui.note(text("Mới chỉ xem trước, chưa đổi file nào. Thêm --yes để hoàn tác.", "Preview only, nothing was changed. Add --yes to undo."));
        return finish(DONE, true, Value::Null);
    }
    if p.restorable.is_empty() {
        ui.note(text("Không có file nào để trả lại.", "There is nothing to put back."));
        return finish(REFUSED, false, Value::Null);
    }
    let incomplete = !p.blocked.is_empty();
    match execute(ui, p.request) {
        Err((code, t)) => {
            ui.note(t);
            finish(code, false, Value::Null)
        }
        Ok((rep, run)) => finish(if clean(&rep) && !incomplete { DONE } else { PARTIAL }, false, run),
    }
}

fn print_undo(ui: &Ui, run: &RunInfo, p: &history::Prepared) {
    for (_, a, b) in &p.restorable {
        ui.out(&format!("  {}  →  {}", a.display(), b.display()));
    }
    for b in &p.blocked {
        ui.out(&format!("! {}  —  {}", b.name, ui.pick(&(b.vi.clone(), b.en.clone()))));
    }
    ui.out(&ui.pick(&text(
        format!("{}: {} file trả lại, {} giữ nguyên", run.header.run_id, p.restorable.len(), p.blocked.len()),
        format!("{}: {} files to put back, {} kept", run.header.run_id, p.restorable.len(), p.blocked.len()),
    )));
}
