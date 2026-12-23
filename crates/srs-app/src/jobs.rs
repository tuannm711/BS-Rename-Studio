//! Background work. The UI thread never touches the disk for anything slow:
//! scanning, metadata, preview (which lists folders), execution, history and
//! spreadsheet loading all run on worker threads and report through one channel.

use eframe::egui;
use rayon::prelude::*;
use crate::i18n::tr;
use srs_core::batch;
use srs_core::exec::{self, ExecReport, Progress};
use srs_core::history::{self, Prepared, RunInfo};
use srs_core::journal::RunKind;
use srs_core::mapping::{self, CsvOptions, MappingConfig, MappingOutput, Table};
use srs_core::metadata::{self, MetaOptions, MetadataRecord};
use srs_core::model::FileEntry;
use srs_core::lock;
use srs_core::plan::{Proposal, RealDisk};
use srs_core::preview::{self, Preview};
use srs_core::rules::Rule;
use srs_core::scan::{self, ScanOptions};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Instant;

pub enum Msg {
    ScanProgress(usize),
    ScanDone { files: Vec<FileEntry>, skipped: Vec<(PathBuf, String)>, truncated: bool },
    Meta(u64, Vec<(u64, MetadataRecord)>),
    MetaDone(u64),
    Preview { gen: u64, preview: Preview, mapping: Option<MappingOutput> },
    Sheets(u64, Result<Vec<String>, String>),
    Table(u64, Result<Table, String>),
    ExecProgress(Progress),
    ExecDone(Box<ExecOutcome>),
    History(Vec<RunInfo>, Vec<(PathBuf, String)>),
    /// Paths another process of ours got from the Explorer menu.
    Incoming(Vec<PathBuf>),
    Update(crate::update::Event),
    Prepared { resume: bool, run_id: String, result: Result<Prepared, (String, String)> },
}

pub struct ExecOutcome {
    pub result: Result<ExecReport, String>,
    pub kind: RunKind,
    /// id → (from, to) for every item handed to the executor.
    pub moves: HashMap<u64, (PathBuf, PathBuf)>,
    /// Items dropped before execution: (name, vi, en).
    pub pre_skipped: Vec<(String, String, String)>,
}

#[derive(Clone)]
pub struct Bus {
    pub tx: Sender<Msg>,
    pub ctx: egui::Context,
}

impl Bus {
    pub fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        self.ctx.request_repaint();
    }
}

pub fn scan(bus: Bus, inputs: Vec<PathBuf>, opts: ScanOptions, ids: Arc<AtomicU64>, cancel: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        let b2 = bus.clone();
        let last = std::sync::Mutex::new(Instant::now());
        let r = scan::scan(&inputs, opts, &ids, &cancel, &move |n| {
            if let Ok(mut l) = last.lock() {
                if l.elapsed().as_millis() > 100 {
                    *l = Instant::now();
                    b2.send(Msg::ScanProgress(n));
                }
            }
        });
        bus.send(Msg::ScanDone { files: r.files, skipped: r.skipped, truncated: r.truncated });
    });
}

pub fn metadata(bus: Bus, gen: u64, files: Vec<FileEntry>, opts: MetaOptions, cancel: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        files.par_chunks(24).for_each(|chunk| {
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            let v: Vec<(u64, MetadataRecord)> = chunk.iter().map(|f| (f.id, metadata::read(f, opts))).collect();
            let _ = bus.tx.send(Msg::Meta(gen, v));
        });
        bus.send(Msg::MetaDone(gen));
    });
}

pub enum SourceJob {
    Rules(Vec<Rule>),
    Mapping(Arc<Table>, MappingConfig),
}

pub struct PreviewJob {
    pub gen: u64,
    pub files: Arc<Vec<FileEntry>>,
    pub excluded: HashSet<u64>,
    pub meta: Arc<HashMap<u64, MetadataRecord>>,
    pub source: SourceJob,
    pub opts: preview::Options,
}

pub fn preview(bus: Bus, job: PreviewJob) {
    std::thread::spawn(move || {
        let disk = RealDisk::new();
        let (p, m) = match &job.source {
            SourceJob::Rules(r) => (preview::compute(&job.files, &job.excluded, &job.meta, preview::Source::Rules(r), job.opts, &disk), None),
            SourceJob::Mapping(t, cfg) => {
                let out = mapping::run(&job.files, t, cfg, &job.meta, job.opts.time_policy);
                let p = preview::compute(&job.files, &job.excluded, &job.meta, preview::Source::Mapping(&out), job.opts, &disk);
                (p, Some(out))
            }
        };
        bus.send(Msg::Preview { gen: job.gen, preview: p, mapping: m });
    });
}

pub fn load_sheets(bus: Bus, gen: u64, path: PathBuf) {
    std::thread::spawn(move || bus.send(Msg::Sheets(gen, mapping::sheet_names(&path))));
}

pub fn load_table(bus: Bus, gen: u64, path: PathBuf, sheet: Option<String>, header_row: usize, csv: CsvOptions) {
    std::thread::spawn(move || {
        let r = if mapping::is_spreadsheet(&path) {
            match sheet {
                Some(s) => mapping::read_sheet(&path, &s, header_row),
                None => Err("Chưa chọn sheet".into()),
            }
        } else {
            mapping::read_csv(&path, csv)
        };
        bus.send(Msg::Table(gen, r));
    });
}

pub struct RenameJob {
    pub proposals: Vec<Proposal>,
    pub snapshot: batch::Snapshot,
    pub labels: batch::RunLabels,
}

/// An error text for a run that could not start.
fn start_error(e: std::io::Error) -> String {
    if lock::is_busy(&e) { tr(lock::BUSY.0, lock::BUSY.1).to_string() } else { e.to_string() }
}

fn send_progress(bus: &Bus, last: &mut Instant, p: &Progress) {
    if last.elapsed().as_millis() > 40 || p.steps_done == p.steps_total {
        *last = Instant::now();
        bus.send(Msg::ExecProgress(p.clone()));
    }
}

pub fn rename(bus: Bus, job: RenameJob, cancel: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        let batch::PreparedBatch { request, skipped } = batch::prepare(job.proposals, &job.snapshot, job.labels, &|| Box::new(RealDisk::new()));
        let moves = request.items.iter().map(|i| (i.id, (i.from.clone(), i.to.clone()))).collect();
        let pre = skipped.into_iter().map(|s| (s.name, s.vi, s.en)).collect();
        let mut last = Instant::now();
        let result = exec::execute(request, &history::journal_dir(), &cancel, &mut |p| send_progress(&bus, &mut last, p)).map_err(start_error);
        bus.send(Msg::ExecDone(Box::new(ExecOutcome { result, kind: RunKind::Rename, moves, pre_skipped: pre })));
    });
}

/// Execute a prepared undo / resume request.
pub fn run_prepared(bus: Bus, prepared: Prepared, cancel: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        let kind = prepared.request.kind;
        let moves = prepared.request.items.iter().map(|i| (i.id, (i.from.clone(), i.to.clone()))).collect();
        let pre = prepared.blocked.iter().map(|b| (b.name.clone(), b.vi.clone(), b.en.clone())).collect();
        let mut last = Instant::now();
        let result = exec::execute(prepared.request, &history::journal_dir(), &cancel, &mut |p| send_progress(&bus, &mut last, p)).map_err(start_error);
        bus.send(Msg::ExecDone(Box::new(ExecOutcome { result, kind, moves, pre_skipped: pre })));
    });
}

pub fn history(bus: Bus) {
    std::thread::spawn(move || {
        let (runs, bad) = history::list_runs(&history::journal_dir());
        bus.send(Msg::History(runs, bad));
    });
}

pub fn prepare(bus: Bus, run: RunInfo, chain: Vec<RunInfo>, resume: bool) {
    std::thread::spawn(move || {
        let result = if resume { history::prepare_resume(&run) } else { history::prepare_undo(&run, &chain) };
        bus.send(Msg::Prepared { resume, run_id: run.header.run_id.clone(), result });
    });
}

pub fn prune(days: u32) {
    std::thread::spawn(move || {
        history::prune(&history::journal_dir(), days);
    });
}
