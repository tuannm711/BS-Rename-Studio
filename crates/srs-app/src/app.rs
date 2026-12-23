//! Application state and frame loop.

use crate::i18n::{is_en, num, set_english, tr, trs};
use crate::jobs::{self, Bus, Msg, SourceJob};
use crate::theme::{self, ic, pal, Tone};
use crate::titlebar;
use eframe::egui::{self, vec2, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Sense, Stroke, Ui};
use egui_extras::{Column, TableBuilder};
use srs_core::exec::ExecReport;
use srs_core::history::{Prepared, RunInfo};
use srs_core::journal::RunKind;
use srs_core::mapping::{CsvOptions, MappingConfig, MappingOutput, Table, TargetBy};
use srs_core::metadata::{MetaOptions, MetadataRecord};
use srs_core::model::{FileEntry, FileKind};
use srs_core::names;
use srs_core::preset::{self, Preset};
use srs_core::preview::{self, Preview, Row, Status};
use srs_core::rules::{Rule, RuleKind};
use srs_core::scan::ScanOptions;
use srs_core::settings::{Settings, Theme};
use srs_core::workspace::{MappingSource, Mode, WorkspaceFile};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Quick,
    Advanced,
    Metadata,
    Mapping,
    Review,
    History,
    Presets,
    Settings,
}

impl Screen {
    pub fn is_workspace(self) -> bool {
        matches!(self, Screen::Quick | Screen::Advanced | Screen::Metadata | Screen::Mapping | Screen::Review)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Filter {
    All,
    Changes,
    Warnings,
    Errors,
    Pending,
}

// ------------------------------------------------------------------ per-screen state

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum QuickTab {
    Replace,
    Affix,
    Number,
    Case,
    Clean,
    Ext,
    Move,
}

pub struct QuickUi {
    pub tab: QuickTab,
    pub replace: RuleKind,
    pub affix: RuleKind,
    pub number: RuleKind,
    pub case: RuleKind,
    pub clean: RuleKind,
    pub ext: RuleKind,
    pub move_to: RuleKind,
    pub add_number: bool,
}

impl Default for QuickUi {
    fn default() -> Self {
        QuickUi {
            tab: QuickTab::Replace,
            replace: RuleKind::default_find_replace(),
            affix: RuleKind::default_affix(),
            number: RuleKind::default_numbering(),
            case: RuleKind::default_case(),
            clean: RuleKind::default_normalize(),
            ext: RuleKind::default_extension(),
            move_to: RuleKind::default_move_to(),
            add_number: false,
        }
    }
}

impl QuickUi {
    pub fn primary(&self) -> &RuleKind {
        match self.tab {
            QuickTab::Replace => &self.replace,
            QuickTab::Affix => &self.affix,
            QuickTab::Number => &self.number,
            QuickTab::Case => &self.case,
            QuickTab::Clean => &self.clean,
            QuickTab::Ext => &self.ext,
            QuickTab::Move => &self.move_to,
        }
    }
    pub fn primary_mut(&mut self) -> &mut RuleKind {
        match self.tab {
            QuickTab::Replace => &mut self.replace,
            QuickTab::Affix => &mut self.affix,
            QuickTab::Number => &mut self.number,
            QuickTab::Case => &mut self.case,
            QuickTab::Clean => &mut self.clean,
            QuickTab::Ext => &mut self.ext,
            QuickTab::Move => &mut self.move_to,
        }
    }
    pub fn rules(&self) -> Vec<Rule> {
        let mut v = vec![Rule::new(1, self.primary().clone())];
        if self.add_number && self.tab != QuickTab::Number {
            v.push(Rule::new(2, self.number.clone()));
        }
        v
    }
    pub fn restore(&mut self, primary: Option<&Rule>, number: Option<&Rule>) {
        *self = QuickUi::default();
        if let Some(r) = primary {
            self.tab = match r.kind {
                RuleKind::FindReplace { .. } => QuickTab::Replace,
                RuleKind::Affix { .. } => QuickTab::Affix,
                RuleKind::Numbering { .. } => QuickTab::Number,
                RuleKind::Case { .. } => QuickTab::Case,
                RuleKind::Normalize { .. } => QuickTab::Clean,
                RuleKind::Extension { .. } => QuickTab::Ext,
                RuleKind::MoveTo { .. } => QuickTab::Move,
                _ => QuickTab::Replace,
            };
            *self.primary_mut() = r.kind.clone();
        }
        if let Some(n) = number {
            self.number = n.kind.clone();
            self.add_number = self.tab != QuickTab::Number;
        }
    }
}

#[derive(Default)]
pub struct AdvUi {
    pub rules: Vec<Rule>,
    pub selected: Option<usize>,
    pub next_id: u32,
}

impl AdvUi {
    pub fn add(&mut self, kind: RuleKind) {
        self.next_id = self.next_id.max(self.rules.iter().map(|r| r.id).max().unwrap_or(0)) + 1;
        self.rules.push(Rule::new(self.next_id, kind));
        self.selected = Some(self.rules.len() - 1);
    }

    /// Copies step `i` (settings, condition, label and on/off state) and puts
    /// the copy right after it, selected.
    pub fn duplicate(&mut self, i: usize) {
        let Some(src) = self.rules.get(i) else { return };
        let mut copy = src.clone();
        self.next_id = self.next_id.max(self.rules.iter().map(|r| r.id).max().unwrap_or(0)) + 1;
        copy.id = self.next_id;
        self.rules.insert(i + 1, copy);
        self.selected = Some(i + 1);
    }
}

#[cfg(test)]
mod adv_tests {
    use super::*;

    #[test]
    fn duplicate_keeps_state_and_goes_right_after_the_original() {
        let mut a = AdvUi::default();
        a.add(RuleKind::Affix { prefix: "p".into(), suffix: String::new() });
        a.add(RuleKind::Affix { prefix: "p".into(), suffix: String::new() });
        a.rules[0].enabled = false;
        a.rules[0].label = "x".into();
        a.duplicate(0);
        assert_eq!(a.rules.len(), 3);
        assert_eq!(a.selected, Some(1));
        assert!(!a.rules[1].enabled);
        assert_eq!(a.rules[1].label, "x");
        let ids: std::collections::HashSet<u32> = a.rules.iter().map(|r| r.id).collect();
        assert_eq!(ids.len(), 3, "ids stay unique");
    }
}

pub struct MetaUi {
    pub template: String,
    pub missing: srs_core::rules::MissingPolicy,
    pub ns: usize,
}

impl Default for MetaUi {
    fn default() -> Self {
        MetaUi { template: "{Exif.DateTaken:yyyyMMdd|File.Modified}_{Counter:000}".into(), missing: Default::default(), ns: 0 }
    }
}

#[derive(Default)]
pub struct MapUi {
    pub step: usize,
    pub path: Option<PathBuf>,
    pub sheets: Vec<String>,
    pub sheet: Option<String>,
    pub header_row: usize,
    pub csv: CsvOptions,
    pub table: Option<Arc<Table>>,
    pub table_gen: u64,
    pub loading: bool,
    pub error: Option<String>,
    pub cfg: MappingConfig,
    pub output: Option<MappingOutput>,
    pub row_filter: Option<srs_core::mapping::RowStatus>,
    pub template_text: String,
}

#[derive(Default)]
pub struct ReviewUi {
    pub confirmed: bool,
}

#[derive(Default)]
pub struct HistUi {
    pub runs: Vec<RunInfo>,
    pub bad: Vec<(PathBuf, String)>,
    pub selected: Option<usize>,
    pub loading: bool,
    pub loaded: Option<Instant>,
    pub findings: Option<(String, Vec<srs_core::history::DiskFinding>)>,
    pub preparing: bool,
    /// Derived data for the selected run, rebuilt only when the selection or the
    /// run list changes (20 000-item runs stay smooth).
    pub view: Option<crate::screens::history::HistView>,
}

#[derive(Default)]
pub struct PresetUi {
    pub user: Vec<Preset>,
    pub errors: Vec<String>,
    pub category: Option<preset::Category>,
    pub search: String,
    pub selected: Option<String>,
    pub only_fav: bool,
}

pub struct ExecState {
    pub progress: Option<srs_core::exec::Progress>,
    pub cancel: Arc<AtomicBool>,
    pub kind: RunKind,
    pub started: Instant,
    pub total: usize,
}

pub struct ResultInfo {
    pub report: Result<ExecReport, String>,
    pub kind: RunKind,
    pub names: HashMap<u64, (String, String)>,
    pub pre_skipped: Vec<(String, String, String)>,
}

pub enum Dialog {
    Result(Box<ResultInfo>),
    Confirm { prepared: Option<Prepared>, resume: bool, run_id: String },
    Message { title: String, body: String },
    ClearAll,
    /// Updating closes the window, and files are open.
    ConfirmUpdate,
    UpdateFailed(String),
    DeletePreset { id: String, name: String },
    SavePreset { name: String, category: preset::Category, description: String },
    Skipped { items: Vec<(PathBuf, String)>, truncated: bool },
    /// Files from the Explorer menu for a window that is already in use.
    Incoming,
}

/// How this process was started.
pub struct Start {
    pub paths: Vec<PathBuf>,
    pub from_menu: bool,
    pub listener: Option<crate::handover::Listener>,
    /// First start of a new version.
    pub updated: bool,
}

/// Files that arrive from the Explorer menu while the window is open.
#[derive(Default)]
pub struct IncomingUi {
    pub paths: Vec<PathBuf>,
    first: Option<Instant>,
    last: Option<Instant>,
    /// The answer (add or not) for the rest of the same selection.
    answer: Option<bool>,
    /// Set while the window holds nothing but files from the menu: the rules it
    /// started with, and those files.
    untouched: Option<(String, HashSet<String>)>,
    sort: bool,
}

/// Explorer starts the processes of one selection within this time of each other.
const SAME_SELECTION: Duration = Duration::from_secs(3);

pub struct Ws {
    pub name: String,
    pub path: Option<PathBuf>,
    pub inputs: Vec<PathBuf>,
    pub files: Arc<Vec<FileEntry>>,
    pub excluded: HashSet<u64>,
    pub meta: Arc<HashMap<u64, MetadataRecord>>,
    pub mode: Mode,
}

impl Default for Ws {
    fn default() -> Self {
        Ws { name: tr("Workspace mới", "New workspace").into(), path: None, inputs: vec![], files: Arc::new(vec![]), excluded: HashSet::new(), meta: Arc::new(HashMap::new()), mode: Mode::Quick }
    }
}

struct ViewCache {
    key: (u64, Filter, String),
    idx: Arc<Vec<usize>>,
}

pub struct App {
    pub s: Settings,
    saved: Settings,
    applied_theme: Option<(bool, usize)>,
    pub screen: Screen,
    rx: Receiver<Msg>,
    pub bus: Bus,
    pub ws: Ws,
    pub quick: QuickUi,
    pub adv: AdvUi,
    pub meta_ui: MetaUi,
    pub map: MapUi,
    pub review: ReviewUi,
    pub hist: HistUi,
    pub presets: PresetUi,
    pub preview: Preview,
    pub preview_ver: u64,
    prev_gen: u64,
    prev_inflight: bool,
    prev_dirty: bool,
    prev_changed: Instant,
    last_sig: String,
    pub ver: u64,
    view: Option<ViewCache>,
    pub filter: Filter,
    pub search: String,
    pub selected_file: Option<u64>,
    pub scanning: Option<(usize, Arc<AtomicBool>)>,
    scan_queue: Vec<PathBuf>,
    ids: Arc<AtomicU64>,
    meta_gen: u64,
    meta_cancel: Arc<AtomicBool>,
    pub meta_total: usize,
    pub meta_done: usize,
    meta_pending: Vec<(u64, MetadataRecord)>,
    meta_merged: Instant,
    pub exec: Option<ExecState>,
    pub dialog: Option<Dialog>,
    pub incoming: IncomingUi,
    /// Created on the first visit to the Metadata screen.
    pub thumbs: Option<crate::thumbs::Thumbs>,
    pub explorer: crate::explorer::State,
    pub update: crate::update::UpdateUi,
    toast: Option<(String, Tone, Instant)>,
    pub last_report: Option<String>,
    pub shots: Option<crate::shot::ShotPlan>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, start: Start) -> App {
        theme::install_fonts(&cc.egui_ctx);
        titlebar::round_corners(cc);
        let s = Settings::load();
        set_english(s.language == srs_core::settings::Language::En);
        let (tx, rx) = channel();
        let bus = Bus { tx, ctx: cc.egui_ctx.clone() };
        let mut app = App {
            saved: s.clone(),
            s,
            applied_theme: None,
            screen: Screen::Quick,
            rx,
            bus,
            ws: Ws::default(),
            quick: QuickUi::default(),
            adv: AdvUi::default(),
            meta_ui: MetaUi::default(),
            map: MapUi { header_row: 1, ..Default::default() },
            review: ReviewUi::default(),
            hist: HistUi::default(),
            presets: PresetUi::default(),
            preview: Preview::default(),
            preview_ver: 0,
            prev_gen: 0,
            prev_inflight: false,
            prev_dirty: false,
            prev_changed: Instant::now(),
            last_sig: String::new(),
            ver: 0,
            view: None,
            filter: Filter::All,
            search: String::new(),
            selected_file: None,
            scanning: None,
            scan_queue: vec![],
            ids: Arc::new(AtomicU64::new(1)),
            meta_gen: 0,
            meta_cancel: Arc::new(AtomicBool::new(false)),
            meta_total: 0,
            meta_done: 0,
            meta_pending: vec![],
            meta_merged: Instant::now(),
            exec: None,
            dialog: None,
            incoming: IncomingUi::default(),
            thumbs: None,
            explorer: crate::explorer::State::Off,
            update: Default::default(),
            toast: None,
            last_report: None,
            shots: crate::shot::ShotPlan::from_env(),
        };
        app.adv.add(RuleKind::Normalize {
            unicode: srs_core::rules::UnicodeForm::Nfc,
            strip_diacritics: false,
            collapse_spaces: true,
            trim: true,
            space_to: String::new(),
            sanitize: true,
            replacement: "_".into(),
        });
        app.adv.add(RuleKind::default_template());
        app.adv.selected = Some(1);
        app.reload_presets();
        // Paths on the command line (double-clicked .srsw, "Open with", shortcuts)
        // win over reopening the last workspace.
        if let Some(l) = start.listener {
            let bus = app.bus.clone();
            l.listen(move |p| bus.send(Msg::Incoming(p)));
        }
        if start.from_menu && !start.paths.is_empty() {
            app.incoming.untouched = Some((app.source_sig(), HashSet::new()));
            app.add_incoming(start.paths);
        } else if !start.paths.is_empty() {
            app.open_paths(start.paths);
        } else if app.s.reopen_last {
            if let Some(p) = app.s.last_workspace.clone() {
                if p.exists() {
                    app.open_workspace(&p);
                }
            }
        }
        jobs::prune(app.s.journal_days);
        if start.updated {
            app.toast(trs(format!("Đã cập nhật lên phiên bản {}", env!("CARGO_PKG_VERSION")), format!("Updated to version {}", env!("CARGO_PKG_VERSION"))), Tone::Ok);
        }
        app.check_for_update_on_start();
        // Developer/test hooks: SRS_OPEN="D:\a;D:\b" adds inputs, SRS_SCREEN picks a screen.
        if let Ok(v) = std::env::var("SRS_OPEN") {
            app.add_inputs(v.split(';').filter(|s| !s.trim().is_empty()).map(PathBuf::from).collect());
        }
        if let Ok(v) = std::env::var("SRS_SCREEN") {
            let s = match v.to_ascii_lowercase().as_str() {
                "advanced" => Screen::Advanced,
                "metadata" => Screen::Metadata,
                "mapping" => Screen::Mapping,
                "review" => Screen::Review,
                "history" => Screen::History,
                "presets" => Screen::Presets,
                "settings" => Screen::Settings,
                _ => Screen::Quick,
            };
            app.go(s);
        }
        app
    }

    // ------------------------------------------------------------------ helpers

    pub fn toast(&mut self, text: impl Into<String>, tone: Tone) {
        self.toast = Some((text.into(), tone, Instant::now()));
    }

    pub fn has_files(&self) -> bool {
        !self.ws.files.is_empty()
    }

    pub fn preview_row(&self, i: usize) -> Option<&Row> {
        let f = self.ws.files.get(i)?;
        self.preview.rows.get(i).filter(|r| r.id == f.id)
    }

    pub fn preview_fresh(&self) -> bool {
        !self.prev_dirty && !self.prev_inflight && self.preview.rows.len() == self.ws.files.len()
    }

    pub fn active_rules(&self) -> Vec<Rule> {
        match self.ws.mode {
            Mode::Quick => self.quick.rules(),
            Mode::Advanced => self.adv.rules.clone(),
            Mode::Mapping => match &self.map.cfg.target {
                TargetBy::Template(t) => vec![Rule::new(1, RuleKind::Template { expr: t.clone(), missing: Default::default(), counter_start: 1, counter_step: 1, reset_per_folder: false })],
                _ => vec![],
            },
        }
    }

    pub fn mode_label(&self) -> &'static str {
        match self.ws.mode {
            Mode::Quick => tr("Đổi tên nhanh", "Quick rename"),
            Mode::Advanced => tr("Quy tắc nâng cao", "Advanced rules"),
            Mode::Mapping => tr("Ghép Excel/CSV", "Excel/CSV mapping"),
        }
    }

    pub fn rule_summary(&self) -> String {
        match self.ws.mode {
            Mode::Mapping => format!("Excel/CSV: {}", self.map.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default()),
            _ => self.active_rules().iter().filter(|r| r.enabled).map(|r| r.title()).collect::<Vec<_>>().join(" → "),
        }
    }

    fn source_sig(&self) -> String {
        let src = match self.ws.mode {
            Mode::Quick => serde_json::to_string(&self.quick.rules()).unwrap_or_default(),
            Mode::Advanced => serde_json::to_string(&self.adv.rules).unwrap_or_default(),
            Mode::Mapping => format!("{}|{}", self.map.table_gen * (self.map.table.is_some() as u64), serde_json::to_string(&self.map.cfg).unwrap_or_default()),
        };
        format!("{:?}|{:?}|{}|{}", self.ws.mode, self.s.time_policy, self.s.allow_ext_change, src)
    }

    pub fn mark_dirty(&mut self) {
        self.prev_dirty = true;
        self.prev_changed = Instant::now() - Duration::from_millis(500);
        self.ver += 1;
    }

    pub fn set_mode(&mut self, m: Mode) {
        if self.ws.mode != m {
            self.ws.mode = m;
        }
    }

    pub fn go(&mut self, s: Screen) {
        self.screen = s;
        match s {
            Screen::Quick => self.set_mode(Mode::Quick),
            Screen::Advanced => self.set_mode(Mode::Advanced),
            Screen::Mapping => self.set_mode(Mode::Mapping),
            Screen::History => self.load_history(),
            Screen::Settings => self.explorer = crate::explorer::state(),
            Screen::Review => self.review.confirmed = false,
            _ => {}
        }
    }

    pub fn load_history(&mut self) {
        self.hist.loading = true;
        jobs::history(self.bus.clone());
    }

    pub fn reload_presets(&mut self) {
        let (u, e) = preset::load_user(&preset::presets_dir());
        self.presets.user = u;
        self.presets.errors = e;
    }

    pub fn all_presets(&self) -> Vec<Preset> {
        let mut v = preset::builtin();
        v.extend(self.presets.user.iter().cloned());
        for p in v.iter_mut() {
            p.favorite = self.s.favorites.contains(&p.id);
        }
        v
    }

    // ------------------------------------------------------------------ files

    /// A Windows file dialog that opens next to what the user is working on
    /// (the folder of the last added input, else the current or last saved
    /// workspace), so "Add folder" does not always start in Documents.
    pub fn file_dialog(&self) -> rfd::FileDialog {
        let near = self
            .ws
            .inputs
            .last()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .or_else(|| self.ws.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)))
            .or_else(|| self.s.last_workspace.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)))
            .filter(|d| d.is_dir());
        match near {
            Some(d) => rfd::FileDialog::new().set_directory(d),
            None => rfd::FileDialog::new(),
        }
    }

    pub fn add_inputs(&mut self, paths: Vec<PathBuf>) {
        let mut new = Vec::new();
        for p in paths {
            if !self.ws.inputs.iter().any(|x| names::fold_path(x) == names::fold_path(&p)) {
                self.ws.inputs.push(p.clone());
            }
            new.push(p);
        }
        if new.is_empty() {
            return;
        }
        if self.scanning.is_some() {
            self.scan_queue.extend(new);
            return;
        }
        self.start_scan(new);
    }

    fn start_scan(&mut self, paths: Vec<PathBuf>) {
        let cancel = Arc::new(AtomicBool::new(false));
        self.scanning = Some((0, cancel.clone()));
        let opts = ScanOptions { recursive: self.s.recursive, skip_hidden: self.s.skip_hidden, include_folders: self.s.include_folders, max_files: self.s.max_files.saturating_sub(self.ws.files.len()).max(1) };
        jobs::scan(self.bus.clone(), paths, opts, self.ids.clone(), cancel);
    }

    pub fn rescan_all(&mut self) {
        self.clear_files(false);
        let inputs = self.ws.inputs.clone();
        if !inputs.is_empty() {
            self.start_scan(inputs);
        }
    }

    pub fn clear_files(&mut self, also_inputs: bool) {
        self.meta_cancel.store(true, Ordering::Relaxed);
        if let Some((_, c)) = &self.scanning {
            c.store(true, Ordering::Relaxed);
        }
        self.scanning = None;
        self.scan_queue.clear();
        self.ws.files = Arc::new(vec![]);
        self.ws.meta = Arc::new(HashMap::new());
        self.ws.excluded.clear();
        self.meta_total = 0;
        self.meta_done = 0;
        self.meta_pending.clear();
        self.selected_file = None;
        if also_inputs {
            self.ws.inputs.clear();
        }
        self.preview = Preview::default();
        self.mark_dirty();
    }

    pub fn remove_file(&mut self, id: u64) {
        Arc::make_mut(&mut self.ws.files).retain(|f| f.id != id);
        self.ws.excluded.remove(&id);
        if self.selected_file == Some(id) {
            self.selected_file = None;
        }
        self.mark_dirty();
    }

    pub fn toggle_excluded(&mut self, id: u64) {
        if !self.ws.excluded.remove(&id) {
            self.ws.excluded.insert(id);
        }
        self.mark_dirty();
    }

    fn start_metadata(&mut self, files: Vec<FileEntry>) {
        if files.is_empty() {
            return;
        }
        if self.meta_done >= self.meta_total {
            self.meta_total = 0;
            self.meta_done = 0;
        }
        self.meta_total += files.len();
        if self.meta_cancel.load(Ordering::Relaxed) {
            self.meta_cancel = Arc::new(AtomicBool::new(false));
        }
        jobs::metadata(self.bus.clone(), self.meta_gen, files, MetaOptions { allow_gps: self.s.allow_gps }, self.meta_cancel.clone());
    }

    /// Re-read metadata for everything (e.g. after the GPS setting changed).
    pub fn reread_metadata(&mut self) {
        self.meta_cancel.store(true, Ordering::Relaxed);
        self.meta_gen += 1;
        self.meta_cancel = Arc::new(AtomicBool::new(false));
        self.ws.meta = Arc::new(HashMap::new());
        self.meta_total = 0;
        self.meta_done = 0;
        self.meta_pending.clear();
        let f = (*self.ws.files).clone();
        self.start_metadata(f);
        self.mark_dirty();
    }

    /// Read one file's metadata now (used when the user selects it).
    pub fn ensure_meta(&mut self, id: u64) {
        if self.ws.meta.contains_key(&id) {
            return;
        }
        if let Some(f) = self.ws.files.iter().find(|f| f.id == id) {
            let r = srs_core::metadata::read(f, MetaOptions { allow_gps: self.s.allow_gps });
            Arc::make_mut(&mut self.ws.meta).insert(id, r);
        }
    }

    /// Update the list after a run: renamed items get their new paths, and
    /// files inside renamed folders follow their folder.
    /// Re-reads size and times of the given files from disk, drops their old
    /// metadata and extracts it again, and refreshes the preview.
    pub fn refresh_entries(&mut self, ids: &[u64]) {
        if ids.is_empty() {
            return;
        }
        let want: HashSet<u64> = ids.iter().copied().collect();
        let mut fresh = Vec::new();
        let files = Arc::make_mut(&mut self.ws.files);
        for f in files.iter_mut().filter(|f| want.contains(&f.id)) {
            if let Ok(md) = std::fs::symlink_metadata(srs_core::fsops::long_path(&f.path)) {
                *f = FileEntry::new(f.id, f.path.clone(), f.root.clone(), md.is_dir(), if md.is_dir() { 0 } else { md.len() }, md.modified().ok(), md.created().ok());
                fresh.push(f.clone());
            }
        }
        let meta = Arc::make_mut(&mut self.ws.meta);
        for f in &fresh {
            meta.remove(&f.id);
        }
        self.start_metadata(fresh);
        self.mark_dirty();
    }

    fn apply_moves(&mut self, done: &[(PathBuf, PathBuf)]) {
        if done.is_empty() {
            return;
        }
        let map: HashMap<String, PathBuf> = done.iter().map(|(a, b)| (names::fold_path(a), b.clone())).collect();
        let files = Arc::make_mut(&mut self.ws.files);
        for f in files.iter_mut() {
            if let Some(to) = map.get(&names::fold_path(&f.path)) {
                *f = FileEntry::new(f.id, to.clone(), f.root.clone(), f.is_dir, f.size, f.modified, f.created);
            }
        }
        let mut dirs: Vec<&(PathBuf, PathBuf)> = done.iter().filter(|(_, b)| std::fs::symlink_metadata(b).map(|m| m.is_dir()).unwrap_or(false)).collect();
        dirs.sort_by_key(|(a, _)| std::cmp::Reverse(a.components().count()));
        for (a, b) in dirs {
            let pre = format!("{}\\", names::fold_path(a).trim_end_matches('\\'));
            for f in files.iter_mut() {
                let fp = names::fold_path(&f.path);
                if fp.starts_with(&pre) {
                    let rest = &f.path.to_string_lossy()[pre.len()..];
                    let np = b.join(rest);
                    *f = FileEntry::new(f.id, np, f.root.clone(), f.is_dir, f.size, f.modified, f.created);
                }
            }
        }
        // Numbering follows the list, so the list must keep the order a scan would
        // give: folders in order, and names in order within each folder.
        if done.iter().any(|(a, b)| a.parent() != b.parent()) {
            sort_like_scan(files);
        }
        let mut i = 0;
        while i < files.len() {
            let parent = files[i].path.parent().map(|p| p.to_path_buf());
            let mut j = i + 1;
            while j < files.len() && files[j].path.parent().map(|p| p.to_path_buf()) == parent {
                j += 1;
            }
            files[i..j].sort_by(|a, b| a.path.file_name().cmp(&b.path.file_name()));
            i = j;
        }
        for inp in self.ws.inputs.iter_mut() {
            if let Some(to) = map.get(&names::fold_path(inp)) {
                *inp = to.clone();
            }
        }
        self.mark_dirty();
    }

    // ------------------------------------------------------------------ workspace files

    pub fn workspace_file(&self) -> WorkspaceFile {
        let q = self.quick.rules();
        WorkspaceFile {
            schema_version: srs_core::workspace::SCHEMA_VERSION,
            name: self.ws.name.clone(),
            inputs: self.ws.inputs.clone(),
            mode: self.ws.mode,
            quick_rule: q.first().cloned(),
            quick_numbering: if self.quick.add_number { Some(Rule::new(2, self.quick.number.clone())) } else { None },
            advanced_rules: self.adv.rules.clone(),
            mapping: self.map.path.clone().map(|p| MappingSource { path: p, sheet: self.map.sheet.clone(), header_row: self.map.header_row, csv: self.map.csv, config: self.map.cfg.clone() }),
        }
    }

    pub fn save_workspace(&mut self, ask: bool) {
        let path = match (&self.ws.path, ask) {
            (Some(p), false) => Some(p.clone()),
            _ => self.file_dialog().add_filter("Smart Rename workspace", &["srsw"]).set_file_name(format!("{}.srsw", self.ws.name)).save_file(),
        };
        let Some(path) = path else { return };
        let mut w = self.workspace_file();
        if self.ws.path.as_ref() != Some(&path) {
            if let Some(stem) = path.file_stem() {
                w.name = stem.to_string_lossy().into_owned();
                self.ws.name = w.name.clone();
            }
        }
        match w.save(&path) {
            Ok(()) => {
                self.ws.path = Some(path.clone());
                self.s.push_recent(&self.ws.name, &path, self.ws.files.len());
                self.toast(tr("Đã lưu workspace", "Workspace saved"), Tone::Ok);
            }
            Err(e) => self.dialog = Some(Dialog::Message { title: tr("Không lưu được", "Could not save").into(), body: e }),
        }
    }

    pub fn open_workspace(&mut self, path: &Path) {
        match WorkspaceFile::load(path) {
            Ok(w) => {
                self.clear_files(true);
                self.ws.name = w.name.clone();
                self.ws.path = Some(path.to_path_buf());
                self.ws.mode = w.mode;
                self.quick.restore(w.quick_rule.as_ref(), w.quick_numbering.as_ref());
                if !w.advanced_rules.is_empty() {
                    self.adv.rules = w.advanced_rules.clone();
                    self.adv.selected = Some(0);
                }
                if let Some(m) = &w.mapping {
                    self.map.cfg = m.config.clone();
                    self.map.sheet = m.sheet.clone();
                    self.map.header_row = m.header_row.max(1);
                    self.map.csv = m.csv;
                    self.map.template_text = match &m.config.target {
                        TargetBy::Template(t) => t.clone(),
                        _ => String::new(),
                    };
                    self.load_mapping_file(m.path.clone(), m.sheet.clone());
                }
                self.screen = match w.mode {
                    Mode::Quick => Screen::Quick,
                    Mode::Advanced => Screen::Advanced,
                    Mode::Mapping => Screen::Mapping,
                };
                let inputs: Vec<PathBuf> = w.inputs.into_iter().filter(|p| p.exists()).collect();
                self.add_inputs(inputs);
                self.s.push_recent(&self.ws.name, path, 0);
            }
            Err(e) => self.dialog = Some(Dialog::Message { title: tr("Không mở được workspace", "Could not open workspace").into(), body: e }),
        }
    }

    pub fn new_workspace(&mut self) {
        self.clear_files(true);
        self.ws = Ws::default();
        self.quick = QuickUi::default();
        self.map = MapUi { header_row: 1, ..Default::default() };
        self.screen = Screen::Quick;
        self.mark_dirty();
    }

    pub fn load_mapping_file(&mut self, path: PathBuf, sheet: Option<String>) {
        self.map.table_gen += 1;
        self.map.path = Some(path.clone());
        self.map.table = None;
        self.map.output = None;
        self.map.error = None;
        self.map.loading = true;
        if srs_core::mapping::is_spreadsheet(&path) {
            self.map.sheet = sheet;
            jobs::load_sheets(self.bus.clone(), self.map.table_gen, path);
        } else {
            self.map.sheets.clear();
            self.map.sheet = None;
            jobs::load_table(self.bus.clone(), self.map.table_gen, path, None, 1, self.map.csv);
        }
    }

    pub fn reload_table(&mut self) {
        if let Some(p) = self.map.path.clone() {
            self.map.table_gen += 1;
            self.map.loading = true;
            self.map.error = None;
            jobs::load_table(self.bus.clone(), self.map.table_gen, p, self.map.sheet.clone(), self.map.header_row, self.map.csv);
        }
    }

    // ------------------------------------------------------------------ execution

    pub fn start_rename(&mut self) {
        self.incoming.untouched = None;
        let snapshot = self.ws.files.iter().map(|f| (f.id, (f.size, f.modified))).collect();
        let job = jobs::RenameJob {
            proposals: self.preview.proposals.clone(),
            snapshot,
            labels: srs_core::batch::RunLabels {
                label: format!("{} · {}", self.ws.name, self.mode_label()),
                workspace: self.ws.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| self.ws.name.clone()),
                rule_summary: self.rule_summary(),
            },
        };
        let cancel = Arc::new(AtomicBool::new(false));
        self.exec = Some(ExecState { progress: None, cancel: cancel.clone(), kind: RunKind::Rename, started: Instant::now(), total: job.proposals.len() });
        jobs::rename(self.bus.clone(), job, cancel);
    }

    pub fn start_prepared(&mut self, p: Prepared) {
        let cancel = Arc::new(AtomicBool::new(false));
        self.exec = Some(ExecState { progress: None, cancel: cancel.clone(), kind: p.request.kind, started: Instant::now(), total: p.request.items.len() });
        jobs::run_prepared(self.bus.clone(), p, cancel);
    }

    pub fn request_undo(&mut self, run: RunInfo, resume: bool) {
        self.hist.preparing = true;
        let chain = srs_core::history::follow_ups(&run, &self.hist.runs);
        jobs::prepare(self.bus.clone(), run, chain, resume);
    }

    // ------------------------------------------------------------------ messages

    fn poll(&mut self) {
        let mut got_meta = false;
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Incoming(p) => {
                    let now = Instant::now();
                    if self.incoming.last.is_none_or(|t| now - t > SAME_SELECTION) && self.incoming.paths.is_empty() {
                        self.incoming.answer = None;
                    }
                    self.incoming.last = Some(now);
                    self.incoming.first.get_or_insert(now);
                    self.incoming.paths.extend(p);
                }
                Msg::Update(e) => self.update_event(e),
                Msg::ScanProgress(n) => {
                    if let Some(s) = &mut self.scanning {
                        s.0 = n;
                    }
                }
                Msg::ScanDone { files, skipped, truncated } => {
                    self.scanning = None;
                    let known: HashSet<String> = self.ws.files.iter().map(|f| names::fold_path(&f.path)).collect();
                    let fresh: Vec<FileEntry> = files.into_iter().filter(|f| !known.contains(&names::fold_path(&f.path))).collect();
                    let n = fresh.len();
                    Arc::make_mut(&mut self.ws.files).extend(fresh.iter().cloned());
                    if let Some(wp) = &self.ws.path {
                        let total = self.ws.files.len();
                        if let Some(r) = self.s.recent.iter_mut().find(|r| &r.path == wp) {
                            r.files = total;
                        }
                    }
                    self.start_metadata(fresh);
                    self.mark_dirty();
                    if !skipped.is_empty() || truncated {
                        self.toast(
                            trs(format!("Đã thêm {} mục · {} mục bị bỏ qua", num(n), num(skipped.len())), format!("Added {} items · {} skipped", num(n), num(skipped.len()))),
                            Tone::Warn,
                        );
                        if truncated || !skipped.is_empty() {
                            self.dialog.get_or_insert(Dialog::Skipped { items: skipped, truncated });
                        }
                    } else {
                        self.toast(trs(format!("Đã thêm {} mục", num(n)), format!("Added {} items", num(n))), Tone::Ok);
                    }
                    if !self.scan_queue.is_empty() {
                        let q = std::mem::take(&mut self.scan_queue);
                        self.start_scan(q);
                    } else if std::mem::take(&mut self.incoming.sort) {
                        // The processes of a selection arrive in any order.
                        sort_like_scan(Arc::make_mut(&mut self.ws.files).as_mut_slice());
                        self.mark_dirty();
                    }
                }
                Msg::Meta(gen, v) => {
                    if gen == self.meta_gen {
                        self.meta_done += v.len();
                        self.meta_pending.extend(v);
                        got_meta = true;
                    }
                }
                Msg::MetaDone(gen) => {
                    if gen == self.meta_gen {
                        self.meta_merged = Instant::now() - Duration::from_secs(5);
                        got_meta = true;
                    }
                }
                Msg::Preview { gen, preview, mapping } => {
                    if gen == self.prev_gen {
                        self.prev_inflight = false;
                        self.preview = preview;
                        if mapping.is_some() || self.ws.mode != Mode::Mapping {
                            self.map.output = mapping;
                        }
                        self.preview_ver += 1;
                        self.ver += 1;
                    }
                }
                Msg::Sheets(gen, r) => {
                    if gen == self.map.table_gen {
                        match r {
                            Ok(s) => {
                                if self.map.sheet.as_ref().map(|x| !s.contains(x)).unwrap_or(true) {
                                    self.map.sheet = s.first().cloned();
                                }
                                self.map.sheets = s;
                                self.reload_table();
                            }
                            Err(e) => {
                                self.map.loading = false;
                                self.map.error = Some(e);
                            }
                        }
                    }
                }
                Msg::Table(gen, r) => {
                    if gen == self.map.table_gen {
                        self.map.loading = false;
                        match r {
                            Ok(t) => {
                                let n = t.headers.len();
                                if self.map.cfg.key_column >= n {
                                    self.map.cfg.key_column = 0;
                                }
                                if let TargetBy::Column(c) = self.map.cfg.target {
                                    if c >= n {
                                        self.map.cfg.target = TargetBy::Column(n.saturating_sub(1).min(1));
                                    }
                                }
                                self.map.table = Some(Arc::new(t));
                                self.map.error = None;
                                if self.map.step == 0 {
                                    self.map.step = 1;
                                }
                            }
                            Err(e) => {
                                self.map.table = None;
                                self.map.error = Some(e);
                            }
                        }
                        self.mark_dirty();
                    }
                }
                Msg::ExecProgress(p) => {
                    if let Some(e) = &mut self.exec {
                        e.progress = Some(p);
                    }
                }
                Msg::ExecDone(out) => {
                    self.exec = None;
                    let out = *out;
                    let mut names_map = HashMap::new();
                    for (id, (a, b)) in &out.moves {
                        names_map.insert(*id, (file_name(a), file_name(b)));
                    }
                    if let Ok(rep) = &out.result {
                        let done: Vec<(PathBuf, PathBuf)> = rep.done.iter().filter_map(|id| out.moves.get(id).cloned()).collect();
                        self.apply_moves(&done);
                        // Files that were skipped or failed (changed after preview,
                        // locked, …) get re-read from disk so the next review shows
                        // them as they are now instead of failing the same way again.
                        let again: Vec<u64> = rep.skipped.iter().map(|x| x.0).chain(rep.failed.iter().map(|x| x.0)).collect();
                        self.refresh_entries(&again);
                        self.last_report = Some(rep.run_id.clone());
                    }
                    self.review.confirmed = false;
                    self.dialog = Some(Dialog::Result(Box::new(ResultInfo { report: out.result, kind: out.kind, names: names_map, pre_skipped: out.pre_skipped })));
                    if self.screen == Screen::History {
                        self.load_history();
                    }
                }
                Msg::History(runs, bad) => {
                    let sel_id = self.hist.selected.and_then(|i| self.hist.runs.get(i)).map(|r| r.header.run_id.clone());
                    self.hist.runs = runs;
                    self.hist.view = None;
                    self.hist.bad = bad;
                    self.hist.loading = false;
                    self.hist.loaded = Some(Instant::now());
                    self.hist.selected = sel_id.and_then(|id| self.hist.runs.iter().position(|r| r.header.run_id == id)).or(if self.hist.runs.is_empty() { None } else { Some(0) });
                }
                Msg::Prepared { resume, run_id, result } => {
                    self.hist.preparing = false;
                    match result {
                        Ok(p) => self.dialog = Some(Dialog::Confirm { prepared: Some(p), resume, run_id }),
                        Err((vi, en)) => self.dialog = Some(Dialog::Message { title: tr("Không thể thực hiện", "Not possible").into(), body: trs(vi, en) }),
                    }
                }
            }
        }
        if got_meta || !self.meta_pending.is_empty() {
            let done = self.meta_done >= self.meta_total;
            if !self.meta_pending.is_empty() && (self.meta_merged.elapsed() > Duration::from_millis(300) || done) {
                let pending = std::mem::take(&mut self.meta_pending);
                Arc::make_mut(&mut self.ws.meta).extend(pending);
                self.meta_merged = Instant::now();
                if self.preview.counts.pending > 0 || self.ws.mode == Mode::Mapping {
                    self.mark_dirty();
                }
                self.ver += 1;
            }
        }
    }

    fn schedule_preview(&mut self, ctx: &egui::Context) {
        let sig = self.source_sig();
        if sig != self.last_sig {
            self.last_sig = sig;
            self.prev_dirty = true;
            self.prev_changed = Instant::now();
        }
        if !self.prev_dirty || self.prev_inflight {
            return;
        }
        let wait = Duration::from_millis(120);
        let el = self.prev_changed.elapsed();
        if el < wait {
            ctx.request_repaint_after(wait - el);
            return;
        }
        let source = match self.ws.mode {
            Mode::Mapping => match &self.map.table {
                Some(t) => SourceJob::Mapping(t.clone(), self.map.cfg.clone()),
                None => SourceJob::Rules(vec![]),
            },
            _ => SourceJob::Rules(self.active_rules()),
        };
        self.prev_gen += 1;
        self.prev_inflight = true;
        self.prev_dirty = false;
        jobs::preview(
            self.bus.clone(),
            jobs::PreviewJob {
                gen: self.prev_gen,
                files: self.ws.files.clone(),
                excluded: self.ws.excluded.clone(),
                meta: self.ws.meta.clone(),
                source,
                opts: preview::Options { time_policy: self.s.time_policy, allow_ext_change: self.s.allow_ext_change },
            },
        );
    }

    fn sync_settings(&mut self, ctx: &egui::Context) {
        let dark = match self.s.theme {
            Theme::Light => false,
            Theme::Dark => true,
            Theme::System => ctx.system_theme() == Some(egui::Theme::Dark),
        };
        if self.applied_theme != Some((dark, self.s.accent)) {
            theme::apply(ctx, dark, self.s.accent);
            self.applied_theme = Some((dark, self.s.accent));
        }
        set_english(self.s.language == srs_core::settings::Language::En);
        if self.s != self.saved {
            // Field notes and read errors are texts too.
            if self.s.allow_gps != self.saved.allow_gps || self.s.language != self.saved.language {
                self.reread_metadata();
            }
            if self.s.language != self.saved.language && crate::explorer::state() == crate::explorer::State::On {
                let _ = crate::explorer::register(is_en());
            }
            if let Err(e) = self.s.save() {
                self.toast(format!("{}: {e}", tr("Không lưu được cài đặt", "Could not save settings")), Tone::Err);
            }
            self.saved = self.s.clone();
        }
    }

    fn handle_drops(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if dropped.is_empty() {
            return;
        }
        if self.exec.is_some() {
            return;
        }
        if self.screen == Screen::Mapping && dropped.len() == 1 {
            let e = dropped[0].extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default();
            if matches!(e.as_str(), "xlsx" | "xlsm" | "xls" | "xlsb" | "ods" | "csv" | "txt" | "tsv") {
                self.load_mapping_file(dropped[0].clone(), None);
                return;
            }
        }
        if !self.screen.is_workspace() && !single_workspace(&dropped) {
            self.go(Screen::Quick);
        }
        self.open_paths(dropped);
    }

    /// Files sent over by other processes of the same Explorer selection.
    fn handle_incoming(&mut self, ctx: &egui::Context) {
        let (Some(first), Some(last)) = (self.incoming.first, self.incoming.last) else { return };
        if self.exec.is_some() || self.dialog.is_some() {
            return;
        }
        // They come one by one: take them in larger portions.
        let wait = Duration::from_millis(200);
        if last.elapsed() < wait && first.elapsed() < Duration::from_secs(1) {
            ctx.request_repaint_after(wait);
            return;
        }
        let empty = self.ws.files.is_empty() && self.scanning.is_none();
        let answer = if empty || self.is_untouched() { Some(true) } else { self.incoming.answer };
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        match answer {
            Some(add) => self.answer_incoming(add),
            None => self.dialog = Some(Dialog::Incoming),
        }
    }

    pub fn answer_incoming(&mut self, add: bool) {
        self.incoming.answer = Some(add);
        self.incoming.first = None;
        let paths = std::mem::take(&mut self.incoming.paths);
        if add && !paths.is_empty() {
            self.add_incoming(paths);
        }
    }

    fn add_incoming(&mut self, paths: Vec<PathBuf>) {
        if let Some((_, known)) = &mut self.incoming.untouched {
            known.extend(paths.iter().map(|p| names::fold_path(p)));
        }
        if !self.screen.is_workspace() {
            self.go(Screen::Quick);
        }
        self.incoming.sort = true;
        self.add_inputs(paths);
    }

    /// Opened from the Explorer menu, and nothing was done in it since.
    fn is_untouched(&self) -> bool {
        self.incoming.untouched.as_ref().is_some_and(|(sig, known)| *sig == self.source_sig() && self.ws.path.is_none() && self.ws.excluded.is_empty() && self.ws.inputs.iter().all(|p| known.contains(&names::fold_path(p))))
    }

    /// Open a single `.srsw` as a workspace; add anything else to the file list.
    fn open_paths(&mut self, paths: Vec<PathBuf>) {
        if single_workspace(&paths) {
            self.open_workspace(&paths[0]);
        } else {
            self.add_inputs(paths);
        }
    }

    // ------------------------------------------------------------------ view cache

    pub fn visible(&mut self) -> Arc<Vec<usize>> {
        let key = (self.ver, self.filter, self.search.clone());
        if let Some(v) = &self.view {
            if v.key == key {
                return v.idx.clone();
            }
        }
        let q = names::fold(self.search.trim());
        let mut idx = Vec::new();
        for (i, f) in self.ws.files.iter().enumerate() {
            let r = self.preview_row(i);
            let st = r.map(|r| r.status);
            let ok = match self.filter {
                Filter::All => true,
                Filter::Changes => matches!(st, Some(Status::Ok | Status::Warning)),
                Filter::Warnings => matches!(st, Some(Status::Warning)),
                Filter::Errors => matches!(st, Some(Status::Error)),
                Filter::Pending => matches!(st, Some(Status::Pending | Status::Skipped)),
            };
            if !ok {
                continue;
            }
            if !q.is_empty() {
                let hit = names::fold(&f.rel_path()).contains(&q) || r.map(|r| names::fold(&r.new_name).contains(&q) || r.dest_dir.as_ref().is_some_and(|d| names::fold(&dest_label(f, d)).contains(&q))).unwrap_or(false);
                if !hit {
                    continue;
                }
            }
            idx.push(i);
        }
        let idx = Arc::new(idx);
        self.view = Some(ViewCache { key, idx: idx.clone() });
        idx
    }
}

/// Order of a scan: each added folder in turn, the files of a folder before its
/// subfolders, everything by name.
fn sort_like_scan(files: &mut [FileEntry]) {
    let mut roots: HashMap<PathBuf, usize> = HashMap::new();
    for f in files.iter() {
        let n = roots.len();
        roots.entry(f.root.clone()).or_insert(n);
    }
    files.sort_by_cached_key(|f| {
        let dirs: Vec<std::ffi::OsString> = f.parent().strip_prefix(&f.root).unwrap_or(f.parent()).components().map(|c| c.as_os_str().to_os_string()).collect();
        (roots[&f.root], dirs, f.path.file_name().map(|n| n.to_os_string()))
    });
}

/// `to` as shown next to `from`: only the name when the folder is the same, with
/// the folders that differ in front of it when the file moved.
pub fn target_label(from: &Path, to: &Path) -> String {
    let (Some(a), Some(b)) = (from.parent(), to.parent()) else { return file_name(to) };
    if a == b {
        return file_name(to);
    }
    let common = b.ancestors().find(|x| a.starts_with(x)).unwrap_or(Path::new(""));
    match to.strip_prefix(common) {
        // Moved up: say so, the name alone would look like a rename.
        Ok(rel) if rel.components().count() == 1 => format!("..{}{}", std::path::MAIN_SEPARATOR, file_name(to)),
        Ok(rel) => rel.display().to_string(),
        Err(_) => to.display().to_string(),
    }
}

/// A folder relative to the added folder that holds it.
pub fn folder_label(inputs: &[PathBuf], d: &Path) -> String {
    inputs.iter().find_map(|i| d.strip_prefix(i).ok()).filter(|r| !r.as_os_str().is_empty()).unwrap_or(d).display().to_string()
}

/// A destination folder relative to the folder the user added.
pub fn dest_label(f: &FileEntry, dest: &Path) -> String {
    match dest.strip_prefix(&f.root) {
        Ok(r) if r.as_os_str().is_empty() => ".".into(),
        Ok(r) => r.display().to_string(),
        Err(_) => dest.display().to_string(),
    }
}

fn single_workspace(paths: &[PathBuf]) -> bool {
    matches!(paths, [p] if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("srsw")))
}

/// Command-line arguments as absolute paths. Relative ones are resolved now,
/// because a workspace or journal must never depend on the current directory.
pub fn paths_from_args(args: impl Iterator<Item = std::ffi::OsString>) -> Vec<PathBuf> {
    args.filter(|a| !a.is_empty()).map(|a| std::path::absolute(&a).unwrap_or_else(|_| PathBuf::from(a))).collect()
}

pub fn file_name(p: &Path) -> String {
    p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string())
}

pub fn kind_icon(k: FileKind) -> char {
    match k {
        FileKind::Folder => ic::FOLDER,
        FileKind::Image => ic::PHOTO,
        FileKind::Audio => ic::MUSIC,
        FileKind::Video => ic::VIDEO,
        FileKind::Pdf | FileKind::Office => ic::DOC,
        FileKind::Other => ic::DOC,
    }
}

pub fn status_badge(st: Status) -> (Tone, &'static str) {
    match st {
        Status::Ok => (Tone::Ok, tr("Hợp lệ", "Ready")),
        Status::Warning => (Tone::Warn, tr("Cảnh báo", "Warning")),
        Status::Error => (Tone::Err, tr("Lỗi", "Error")),
        Status::Pending => (Tone::Neutral, tr("Chờ metadata", "Waiting")),
        Status::Skipped => (Tone::Neutral, tr("Bỏ qua", "Skipped")),
        Status::Unchanged => (Tone::Neutral, tr("Giữ nguyên", "Unchanged")),
        Status::Excluded => (Tone::Neutral, tr("Đã loại", "Excluded")),
    }
}

pub fn reveal(path: &Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(format!("/select,{}", path.display())).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = path;
    }
}

/// Open a folder in Explorer, or an address in the browser.
pub fn open_folder(path: &Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(path).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = path;
    }
}

// ------------------------------------------------------------------ frame

enum TableAction {
    Toggle(u64),
    Select(u64),
    Remove(u64),
    Reveal(PathBuf),
}

impl App {
    /// The shared virtualised file table (only visible rows are laid out).
    pub fn file_table(&mut self, ui: &mut Ui, salt: &str, show_status: bool) {
        let idx = self.visible();
        let p = pal();
        let mut actions = Vec::new();
        let files = self.ws.files.clone();
        let fresh = self.preview_fresh();
        if idx.is_empty() {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(theme::icon(ic::FILTER, 22.0, p.text3));
                ui.label(theme::muted(tr("Không có mục nào khớp bộ lọc", "Nothing matches the filter")));
            });
            return;
        }
        ui.push_id(salt, |ui| {
            // Without a folder column, the new name shows where a file moves to.
            let narrow = is_narrow(ui);
            let tb = file_columns(ui, narrow, show_status);
            tb.header(30.0, |mut h| {
                h.col(|_| {});
                h.col(|ui| theme::caption(ui, tr("Tên hiện tại", "Current name")));
                if !narrow {
                    h.col(|_| {});
                }
                h.col(|ui| theme::caption(ui, tr("Tên mới", "New name")));
                if !narrow {
                    h.col(|ui| theme::caption(ui, tr("Thư mục", "Folder")));
                }
                if show_status {
                    h.col(|ui| theme::caption(ui, tr("Trạng thái", "Status")));
                }
            })
            .body(|body| {
                body.rows(34.0, idx.len(), |mut row| {
                    let i = idx[row.index()];
                    let f = &files[i];
                    let r = self.preview_row(i);
                    row.set_selected(self.selected_file == Some(f.id));
                    row.col(|ui| {
                        let mut inc = !self.ws.excluded.contains(&f.id);
                        if ui.add(theme::Check::new(&mut inc, "")).on_hover_text(tr("Bỏ chọn để loại khỏi lần chạy", "Untick to leave out of the run")).changed() {
                            actions.push(TableAction::Toggle(f.id));
                        }
                    });
                    row.col(|ui| {
                        ui.label(theme::icon(kind_icon(f.kind), 13.0, p.text3));
                        ui.add(egui::Label::new(RichText::new(f.name()).color(p.text)).truncate()).on_hover_text(f.path.display().to_string());
                    });
                    if !narrow {
                        row.col(|ui| {
                            ui.label(theme::icon(ic::RIGHT, 9.0, p.text3));
                        });
                    }
                    row.col(|ui| match r {
                        Some(r) => {
                            let (mut txt, color) = match r.status {
                                Status::Ok | Status::Warning => (r.new_name.clone(), p.accent_dark),
                                Status::Error => (r.new_name.clone(), Tone::Err.colors().1),
                                Status::Pending => (tr("Đang đọc metadata…", "Reading metadata…").to_string(), p.text3),
                                Status::Excluded => ("—".to_string(), p.text3),
                                _ => (r.new_name.clone(), p.text3),
                            };
                            if let Some(dest) = r.dest_dir.as_ref().filter(|_| narrow) {
                                txt = format!("{}\\{txt}", dest_label(f, dest));
                            }
                            let rt = if matches!(r.status, Status::Ok | Status::Warning) { theme::semi(txt).color(color) } else { RichText::new(txt).color(color) };
                            let resp = ui.add(egui::Label::new(rt).truncate());
                            if !r.vi.is_empty() {
                                resp.on_hover_text(trs(r.vi.clone(), r.en.clone()));
                            }
                        }
                        None => {
                            ui.label(RichText::new(if fresh { "" } else { "…" }).color(p.text3));
                        }
                    });
                    if !narrow {
                        row.col(|ui| {
                            let d = f.rel_dir();
                            if let Some(dest) = r.and_then(|r| r.dest_dir.as_ref()) {
                                ui.label(theme::icon(ic::RIGHT, 9.0, p.accent));
                                ui.add(egui::Label::new(theme::semi(dest_label(f, dest)).color(p.accent_dark).size(13.0)).truncate())
                                    .on_hover_text(trs(format!("Từ: {}\nĐến: {}", f.parent().display(), dest.display()), format!("From: {}\nTo: {}", f.parent().display(), dest.display())));
                                return;
                            }
                            ui.add(egui::Label::new(RichText::new(if d.is_empty() { ".".to_string() } else { d }).color(p.text3).size(13.0)).truncate());
                        });
                    }
                    if show_status {
                        row.col(|ui| {
                            if let Some(r) = r {
                                let (tone, label) = status_badge(r.status);
                                let resp = theme::badge(ui, label, tone);
                                let reason = trs(r.vi.clone(), r.en.clone());
                                if !reason.is_empty() {
                                    resp.on_hover_text(format!("{} {}", r.code, reason));
                                }
                                if r.via_temp {
                                    ui.label(theme::icon(ic::REFRESH, 11.0, Tone::Temp.colors().1)).on_hover_text(tr("Đổi qua tên tạm (đổi chéo/vòng/hoa-thường)", "Renamed via a temporary name (swap/cycle/case)"));
                                }
                            }
                        });
                    }
                    let resp = row.response();
                    if resp.clicked() {
                        actions.push(TableAction::Select(f.id));
                    }
                    resp.context_menu(|ui| {
                        if ui.button(tr("Mở thư mục chứa", "Show in folder")).clicked() {
                            actions.push(TableAction::Reveal(f.path.clone()));
                            ui.close_menu();
                        }
                        let lbl = if self.ws.excluded.contains(&f.id) { tr("Đưa lại vào lần chạy", "Include in the run") } else { tr("Loại khỏi lần chạy", "Leave out of the run") };
                        if ui.button(lbl).clicked() {
                            actions.push(TableAction::Toggle(f.id));
                            ui.close_menu();
                        }
                        if ui.button(tr("Xoá khỏi danh sách", "Remove from list")).clicked() {
                            actions.push(TableAction::Remove(f.id));
                            ui.close_menu();
                        }
                    });
                });
            });
        });
        for a in actions {
            match a {
                TableAction::Toggle(id) => self.toggle_excluded(id),
                TableAction::Select(id) => self.selected_file = Some(id),
                TableAction::Remove(id) => self.remove_file(id),
                TableAction::Reveal(p) => reveal(&p),
            }
        }
    }

    fn nav(&mut self, ctx: &egui::Context) {
        let p = pal();
        egui::SidePanel::left("nav")
            .exact_width(250.0)
            .resizable(false)
            .frame(Frame::new().fill(p.nav_bg).inner_margin(Margin { left: 14, right: 14, top: 18, bottom: 14 }))
            .show(ctx, |ui| {
                let logo = egui::Rect::from_min_size(ui.max_rect().min, vec2(ui.available_width(), 38.0));
                titlebar::drag_area(ctx, &ui.interact(logo, ui.id().with("logo"), Sense::click_and_drag()));
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::hover());
                    ui.painter().rect_filled(r, CornerRadius::same(11), p.accent);
                    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "SR", egui::FontId::new(15.0, theme::bold()), Color32::WHITE);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(RichText::new("Smart Rename").family(theme::bold()).size(16.0).color(p.text));
                        ui.label(RichText::new(concat!("Studio · ", env!("CARGO_PKG_VERSION"))).size(12.0).color(p.text3));
                    });
                });
                ui.add_space(18.0);
                theme::caption(ui, tr("Làm việc", "Work"));
                ui.add_space(2.0);
                let changes = self.preview.counts.changes();
                let errs = self.preview.counts.error;
                let interrupted = self.hist.runs.iter().filter(|r| r.needs_reconcile()).count();
                let items: [(Screen, char, usize, &str, &str); 8] = [
                    (Screen::Quick, ic::BOLT, 0, "Đổi tên nhanh", "Quick rename"),
                    (Screen::Advanced, ic::LIST, 1, "Quy tắc nâng cao", "Advanced rules"),
                    (Screen::Metadata, ic::TAG, 2, "Metadata & mẫu tên", "Metadata & templates"),
                    (Screen::Mapping, ic::GRID, 3, "Ghép Excel / CSV", "Excel / CSV mapping"),
                    (Screen::Review, ic::CHECKLIST, 4, "Kiểm tra & thực hiện", "Review & run"),
                    (Screen::History, ic::HISTORY, 5, "Lịch sử & khôi phục", "History & recovery"),
                    (Screen::Presets, ic::LIBRARY, 6, "Bộ mẫu", "Presets"),
                    (Screen::Settings, ic::SETTINGS, 7, "Cài đặt", "Settings"),
                ];
                for (k, (scr, g, t, vi, en)) in items.iter().enumerate() {
                    if k == 5 {
                        ui.add_space(14.0);
                        theme::caption(ui, tr("Quản lý", "Manage"));
                        ui.add_space(2.0);
                    }
                    let badge = match scr {
                        Screen::Review if errs > 0 => Some((crate::i18n::short(errs), Tone::Err)),
                        Screen::Review if changes > 0 => Some((crate::i18n::short(changes), Tone::Accent)),
                        Screen::History if interrupted > 0 => Some((interrupted.to_string(), Tone::Err)),
                        _ => None,
                    };
                    if theme::nav_item(ui, *g, *t, tr(vi, en), self.screen == *scr, badge).clicked() {
                        self.go(*scr);
                    }
                }
                // The smallest window has room for one of the two cards.
                let both = ui.available_height() > 220.0;
                egui::TopBottomPanel::bottom("nav-notes").frame(Frame::NONE).show_separator_line(false).show_inside(ui, |ui| {
                    self.update_card(ui);
                    if self.update.available.is_some() && !both {
                        return;
                    }
                    let (_, fg) = theme::tile(1);
                    theme::soft_card(if p.dark { p.subtle } else { Color32::from_rgb(0xF5, 0xF2, 0xFF) }).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(theme::icon(ic::SHIELD, 15.0, fg));
                            ui.label(theme::semi(tr("An toàn trước hết", "Safety first")).size(13.0).color(p.text));
                        });
                        ui.label(
                            RichText::new(tr(
                                "Không ghi đè file. Mọi lần chạy đều có nhật ký và có thể hoàn tác.",
                                "Never overwrites. Every run is journaled and can be undone.",
                            ))
                            .size(12.0)
                            .color(p.text2),
                        );
                    });
                });
            });
    }

    /// Above the note at the bottom of the sidebar, while there is a newer version.
    fn update_card(&mut self, ui: &mut Ui) {
        let Some(v) = self.update.available else { return };
        let p = pal();
        let (bg, fg) = Tone::Accent.colors();
        theme::soft_card(bg).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(theme::icon(ic::DOWNLOAD, 15.0, fg));
                ui.label(theme::semi(trs(format!("Có phiên bản {v}"), format!("Version {v} is available"))).size(13.0).color(p.text));
            });
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                if ui.add(theme::primary(tr("Cập nhật", "Update"))).clicked() {
                    self.request_update();
                }
                if ui.add(theme::secondary(tr("Có gì mới", "What’s new"))).clicked() {
                    open_folder(Path::new(&v.page()));
                }
            });
        });
        ui.add_space(4.0);
    }

    /// One click, unless closing the window would lose something.
    pub fn request_update(&mut self) {
        if self.has_files() {
            self.dialog = Some(Dialog::ConfirmUpdate);
        } else {
            self.start_update();
        }
    }

    fn topbar(&mut self, ctx: &egui::Context) {
        let p = pal();
        egui::TopBottomPanel::top("top")
            .exact_height(54.0)
            .frame(Frame::new().fill(p.surface).inner_margin(Margin { left: 20, right: 20, top: 4, bottom: 12 }))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.menu_button(theme::icon(ic::SAVE, 14.0, p.text2), |ui| {
                            if ui.button(tr("Workspace mới", "New workspace")).clicked() {
                                self.new_workspace();
                                ui.close_menu();
                            }
                            if ui.button(tr("Mở workspace…", "Open workspace…")).clicked() {
                                ui.close_menu();
                                if let Some(f) = self.file_dialog().add_filter("Smart Rename workspace", &["srsw"]).pick_file() {
                                    self.open_workspace(&f);
                                }
                            }
                            if ui.button(tr("Lưu workspace (Ctrl+S)", "Save workspace (Ctrl+S)")).clicked() {
                                ui.close_menu();
                                self.save_workspace(false);
                            }
                            if ui.button(tr("Lưu thành…", "Save as…")).clicked() {
                                ui.close_menu();
                                self.save_workspace(true);
                            }
                            ui.separator();
                            if ui.add_enabled(!self.ws.inputs.is_empty(), egui::Button::new(tr("Quét lại thư mục", "Rescan folders"))).clicked() {
                                ui.close_menu();
                                self.rescan_all();
                            }
                            if ui.add_enabled(self.has_files(), egui::Button::new(tr("Xoá danh sách…", "Clear list…"))).clicked() {
                                ui.close_menu();
                                self.dialog = Some(Dialog::ClearAll);
                            }
                        })
                        .response
                        .on_hover_text(tr("Workspace", "Workspace"));
                        if ui.add(theme::icon_text(ic::DOC, tr("Thêm file", "Add files"))).clicked() {
                            if let Some(v) = self.file_dialog().pick_files() {
                                self.add_inputs(v);
                            }
                        }
                        if ui.add(theme::primary_icon(ic::FOLDER, tr("Thêm thư mục", "Add folder"))).clicked() {
                            if let Some(v) = self.file_dialog().pick_folders() {
                                self.add_inputs(v);
                            }
                        }
                        let sub = match self.ws.inputs.as_slice() {
                            [] => tr("Chưa có thư mục", "No folder yet").to_string(),
                            [one] => one.display().to_string(),
                            [first, rest @ ..] => format!("{} +{}", first.display(), rest.len()),
                        };
                        let mode = format!("{} · {}", tr("Nguồn tên", "Naming"), self.mode_label());
                        let search = self.has_files().then_some(&mut self.search);
                        title_and_search(ui, &self.ws.name, &sub, &mode, search);
                    });
                });
            });
    }

    fn statusbar(&mut self, ctx: &egui::Context) {
        let p = pal();
        egui::TopBottomPanel::bottom("status")
            .exact_height(58.0)
            .frame(Frame::new().fill(p.surface).inner_margin(Margin::symmetric(20, 10)))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let c = self.preview.counts.clone();
                    ui.label(theme::semi(trs(format!("{} mục", num(self.ws.files.len())), format!("{} items", num(self.ws.files.len())))).color(p.text));
                    ui.label(RichText::new("·").color(p.text3));
                    theme::badge(ui, &format!("{} {}", num(c.changes()), tr("sẽ đổi", "to rename")), Tone::Ok);
                    if c.warning > 0 {
                        theme::badge(ui, &format!("{} {}", num(c.warning), tr("cảnh báo", "warnings")), Tone::Warn);
                    }
                    if c.error > 0 {
                        theme::badge(ui, &format!("{} {}", num(c.error), tr("lỗi", "errors")), Tone::Err);
                    }
                    if c.via_temp > 0 {
                        theme::badge(ui, &format!("{} {}", num(c.via_temp), tr("qua tên tạm", "via temp name")), Tone::Temp);
                    }
                    if c.pending > 0 {
                        theme::badge(ui, &format!("{} {}", num(c.pending), tr("chờ metadata", "waiting")), Tone::Neutral);
                    }
                    if let Some((n, _)) = &self.scanning {
                        ui.add(egui::Spinner::new().size(14.0));
                        ui.label(theme::muted(trs(format!("Đang quét… {}", num(*n)), format!("Scanning… {}", num(*n)))));
                    } else if self.meta_total > 0 && self.meta_done < self.meta_total {
                        ui.add(egui::Spinner::new().size(14.0));
                        ui.label(theme::muted(trs(format!("Metadata {}/{}", num(self.meta_done), num(self.meta_total)), format!("Metadata {}/{}", num(self.meta_done), num(self.meta_total)))));
                    } else if self.prev_inflight || self.prev_dirty {
                        ui.add(egui::Spinner::new().size(14.0));
                        ui.label(theme::muted(tr("Đang cập nhật xem trước…", "Updating preview…")));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.screen != Screen::Review {
                            let en = c.changes() > 0;
                            if ui.add_enabled(en, theme::primary_icon(ic::CHECKLIST, tr("Kiểm tra & đổi tên", "Review & rename"))).clicked() {
                                self.go(Screen::Review);
                            }
                        }
                        // from right to left
                        let filters = [
                            (Filter::Pending, tr("Chờ/bỏ qua", "Waiting")),
                            (Filter::Errors, tr("Lỗi", "Errors")),
                            (Filter::Warnings, tr("Cảnh báo", "Warnings")),
                            (Filter::Changes, tr("Sẽ đổi", "Changes")),
                            (Filter::All, tr("Tất cả", "All")),
                        ];
                        if self.screen != Screen::Review {
                            ui.add_space(10.0);
                        }
                        if let Some(f) = theme::choice_row(ui, true, &filters, |f| f == self.filter) {
                            self.filter = f;
                        }
                    });
                });
            });
    }

    fn toast_ui(&mut self, ctx: &egui::Context) {
        let Some((t, tone, at)) = &self.toast else { return };
        if at.elapsed() > Duration::from_secs(4) {
            self.toast = None;
            return;
        }
        let (bg, fg) = tone.colors();
        let p = pal();
        toast_area(ctx).show(ctx, |ui| {
            Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(14, 10))
                .shadow(egui::Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(30) })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let g = match tone {
                            Tone::Ok => ic::CHECK,
                            Tone::Err | Tone::Warn => ic::WARN,
                            _ => ic::INFO,
                        };
                        theme::icon_tile(ui, bg, fg, g, 26.0);
                        ui.label(RichText::new(t.as_str()).color(p.text));
                    });
                });
        });
        ctx.request_repaint_after(Duration::from_millis(500));
    }

    fn drop_overlay(&self, ctx: &egui::Context) {
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if !hovering {
            return;
        }
        let p = pal();
        let rect = ctx.screen_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("drop")));
        painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 40));
        let inner = rect.shrink(40.0);
        painter.rect_stroke(inner, CornerRadius::same(24), Stroke::new(2.0_f32, p.accent), egui::StrokeKind::Inside);
        painter.text(
            inner.center(),
            egui::Align2::CENTER_CENTER,
            tr("Thả để thêm vào workspace", "Drop to add to the workspace"),
            egui::FontId::new(22.0, theme::bold()),
            p.accent_dark,
        );
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
            self.save_workspace(false);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::O)) {
            if let Some(v) = self.file_dialog().pick_folders() {
                self.add_inputs(v);
            }
        }
    }
}

impl eframe::App for App {
    /// Seen for a moment while the window grows.
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        pal().canvas.to_normalized_gamma_f32()
    }

    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.shot_raw_input(raw_input);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.sync_settings(ctx);
        self.poll();
        self.handle_drops(ctx);
        self.handle_incoming(ctx);
        if self.dialog.is_none() && self.exec.is_none() && self.update.job.is_none() {
            self.shortcuts(ctx);
        }
        self.schedule_preview(ctx);
        if self.scanning.is_some() || self.exec.is_some() || (self.meta_total > 0 && self.meta_done < self.meta_total) || self.prev_inflight {
            ctx.request_repaint_after(Duration::from_millis(150));
        }

        self.nav(ctx);
        let ws = self.screen.is_workspace();
        titlebar::strip(ctx, if ws { pal().surface } else { pal().canvas });
        if ws {
            self.topbar(ctx);
            if self.has_files() {
                self.statusbar(ctx);
            }
        }
        match self.screen {
            Screen::Quick => self.ui_quick(ctx),
            Screen::Advanced => self.ui_advanced(ctx),
            Screen::Metadata => self.ui_metadata(ctx),
            Screen::Mapping => self.ui_mapping(ctx),
            Screen::Review => self.ui_review(ctx),
            Screen::History => self.ui_history(ctx),
            Screen::Presets => self.ui_presets(ctx),
            Screen::Settings => self.ui_settings(ctx),
        }
        self.dialogs(ctx);
        self.toast_ui(ctx);
        self.drop_overlay(ctx);
        titlebar::controls(ctx);
        titlebar::resize_edges(ctx);
        self.drive_shots(ctx);
        let _ = is_en();
    }
}

/// Standard central panel frame.
pub fn central_frame() -> Frame {
    Frame::new().fill(pal().canvas).inner_margin(Margin::same(20))
}

/// Frame of the panels at the side; `theme::side_scroll` leaves the rest of the
/// right margin free. No stroke: egui adds its width to the panel, which left a
/// dark gap next to it. The panel draws its own separator line.
pub fn side_frame() -> Frame {
    Frame::new().fill(pal().surface).inner_margin(Margin { left: 18, right: 18 - theme::SCROLL_STRIP, top: 18, bottom: 18 })
}

/// The part of the top bar next to its buttons, from right to left: search box,
/// naming mode, workspace name and path. The search box takes the room it needs
/// to show its placeholder; a long path is shortened instead.
/// Returns the rectangle of the search box.
fn title_and_search(ui: &mut Ui, name: &str, sub: &str, mode: &str, search: Option<&mut String>) -> Option<egui::Rect> {
    const TITLE: f32 = 150.0;
    const SEARCH: f32 = 250.0;
    let p = pal();
    let gap = ui.spacing().item_spacing.x;
    let badge = theme::badge_width(ui, mode);
    let field = search.map(|text| {
        let hint = tr("Tìm theo tên hoặc thư mục…", "Search name or folder…");
        let need = theme::input_width(ui, hint);
        ui.add_space(6.0);
        let icon = 13.0 + 6.0;
        let room = ui.available_width() - TITLE - badge - icon - 4.0 * gap;
        let r = ui.add(theme::input_sized(text, hint, room.clamp(need, SEARCH.max(need))));
        ui.label(theme::icon(ic::SEARCH, 13.0, p.text3));
        ui.add_space(6.0);
        theme::input_rect(&r)
    });
    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
        let width = (ui.available_width() - badge - 2.0 * gap).max(0.0);
        ui.vertical(|ui| {
            ui.set_max_width(width);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add(egui::Label::new(theme::semi(name).size(15.0).color(p.text)).truncate());
            ui.add(egui::Label::new(RichText::new(sub).size(12.0).color(p.text3)).truncate());
        });
        theme::badge(ui, mode, Tone::Accent);
    });
    field
}

/// Too narrow for the folder column of the file table: with it, the columns need
/// 654 px. The smallest window leaves about 410 px next to the side panel.
fn is_narrow(ui: &Ui) -> bool {
    ui.available_width() < 660.0
}

fn file_columns(ui: &mut Ui, narrow: bool, show_status: bool) -> TableBuilder<'_> {
    let resized = theme::width_changed(ui);
    let name = || Column::remainder().at_least(if narrow { 80.0 } else { 150.0 }).clip(true);
    let mut tb = TableBuilder::new(ui).striped(false).resizable(true).sense(Sense::click()).cell_layout(Layout::left_to_right(Align::Center)).column(Column::exact(30.0)).column(name());
    if !narrow {
        tb = tb.column(Column::exact(20.0));
    }
    tb = tb.column(name());
    if !narrow {
        tb = tb.column(Column::initial(140.0).at_least(60.0).clip(true));
    }
    if show_status {
        tb = tb.column(Column::exact(if narrow { 110.0 } else { 124.0 }));
    }
    if resized {
        tb.reset();
    }
    tb
}

/// Messages appear at the bottom of the list, not on top of the settings beside it.
fn toast_area(ctx: &egui::Context) -> egui::Area {
    egui::Area::new(egui::Id::new("toast")).constrain_to(ctx.available_rect()).anchor(egui::Align2::RIGHT_BOTTOM, vec2(-20.0, -20.0)).order(egui::Order::Foreground)
}

#[cfg(test)]
mod open_tests {
    use super::*;

    #[test]
    fn arguments_become_absolute_paths() {
        let got = paths_from_args(["Ảnh Huế/a b.jpg", "", "x.srsw"].into_iter().map(Into::into));
        let cwd = std::env::current_dir().unwrap();
        assert_eq!(got, [cwd.join("Ảnh Huế").join("a b.jpg"), cwd.join("x.srsw")]);
    }

    #[test]
    fn only_one_srsw_opens_as_a_workspace() {
        let p = |v: &[&str]| v.iter().map(PathBuf::from).collect::<Vec<_>>();
        assert!(single_workspace(&p(&["lo.SRSW"])));
        assert!(!single_workspace(&p(&["lo.srsw", "a.jpg"])));
        assert!(!single_workspace(&p(&["a.jpg"])));
        assert!(!single_workspace(&[]));
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    fn frame(width: f32, mut add: impl FnMut(&egui::Context)) {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, false, 0);
        for _ in 0..3 {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 700.0));
            let _ = ctx.run(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, &mut add);
        }
    }

    #[test]
    fn a_long_path_does_not_squeeze_the_search_box() {
        let path = r"C:\Users\someone\AppData\Local\Temp\a very long folder name\another one\Ảnh Huế";
        // The top bar in the smallest window (1100) and in the default one (1440).
        for width in [810.0, 1150.0] {
            let mut seen = None;
            frame(width, |ctx| {
                egui::CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                    assert_eq!(ui.available_width(), width);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add(egui::Button::new(theme::icon(ic::SAVE, 14.0, Color32::BLACK)));
                        ui.add(theme::icon_text(ic::DOC, "Thêm file"));
                        let last = ui.add(theme::primary_icon(ic::FOLDER, "Thêm thư mục")).rect;
                        let need = theme::input_width(ui, tr("Tìm theo tên hoặc thư mục…", "Search name or folder…"));
                        let field = title_and_search(ui, "Workspace mới", path, "Nguồn tên · Quy tắc nâng cao", Some(&mut String::new())).unwrap();
                        seen = Some((need, field, last, ui.min_rect()));
                    });
                });
            });
            let (need, field, last, all) = seen.unwrap();
            assert!(field.width() >= need - 0.5, "{width}: the box is {} wide and needs {need}", field.width());
            assert!(field.right() <= last.left(), "{width}: {field:?} covers {last:?}");
            assert!(all.left() >= -0.5, "{width}: the bar runs out of the window: {all:?}");
            assert_eq!(field.height(), theme::CONTROL_H);
        }
    }

    #[test]
    fn the_file_table_fits_also_after_the_window_got_smaller() {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, false, 0);
        // from large to small, with the same columns (reset needed) and with fewer
        for width in [2100.0, 2100.0, 670.0, 670.0, 650.0, 650.0, 408.0, 408.0, 790.0, 790.0] {
            let mut last = 0.0;
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 700.0));
            let _ = ctx.run(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ctx| {
                egui::CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                    let narrow = is_narrow(ui);
                    let columns = if narrow { 4 } else { 6 };
                    let table = file_columns(ui, narrow, true).header(30.0, |mut h| {
                        for _ in 0..columns {
                            h.col(|ui| last = ui.max_rect().right());
                        }
                    });
                    table.body(|_| {}); // stores the widths
                });
            });
            assert!((last - width).abs() < 1.0, "in {width} px the last column ends at {last}");
        }
    }

    #[test]
    fn a_message_stays_off_the_side_panel() {
        let mut seen = None;
        frame(1100.0, |ctx| {
            egui::TopBottomPanel::bottom("status").exact_height(58.0).show(ctx, |_| {});
            let side = egui::SidePanel::right("side").exact_width(360.0).show(ctx, |_| {}).response.rect;
            egui::CentralPanel::default().show(ctx, |_| {});
            let toast = toast_area(ctx).show(ctx, |ui| ui.allocate_exact_size(vec2(200.0, 40.0), Sense::hover())).response.rect;
            seen = Some((toast, side));
        });
        let (toast, side) = seen.unwrap();
        assert!(toast.right() <= side.left() && toast.bottom() <= 700.0 - 58.0, "{toast:?} vs {side:?}");
        assert!(toast.width() >= 200.0, "{toast:?}");
    }
}
