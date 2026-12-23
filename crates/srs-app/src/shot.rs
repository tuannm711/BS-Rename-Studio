//! Scripted UI walkthrough used for visual checks and smoke tests.
//!
//! `SRS_SHOTS="quick,advanced,run,undo,confirm"` together with `SRS_SHOT_DIR`
//! drives the real app through each step, waits until all background work is
//! idle, saves a PNG of the window, then moves on and finally closes the app.
//! Nothing here runs unless those variables are set.

use crate::app::{App, Dialog, QuickTab, Screen};
use eframe::egui;
use srs_core::rules::RuleKind;
use std::path::{Path, PathBuf};

pub struct ShotPlan {
    /// Raw input events to feed to egui, one batch per frame (see `input_steps`).
    pub inject: std::collections::VecDeque<Vec<egui::Event>>,
    pub dir: PathBuf,
    pub steps: Vec<String>,
    pub idx: usize,
    pub frames: u32,
    pub applied: bool,
    pub requested: bool,
}

impl ShotPlan {
    pub fn from_env() -> Option<ShotPlan> {
        let steps = std::env::var("SRS_SHOTS").ok()?;
        let dir = PathBuf::from(std::env::var("SRS_SHOT_DIR").ok()?);
        let _ = std::fs::create_dir_all(&dir);
        Some(ShotPlan { inject: Default::default(), dir, steps: steps.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(), idx: 0, frames: 0, applied: false, requested: false })
    }
}

// ------------------------------------------------------------------ PNG (stored deflate)

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    let mut c = kind.to_vec();
    c.extend_from_slice(data);
    out.extend_from_slice(&c);
    out.extend(crc32(&c).to_be_bytes());
}

pub fn write_png(path: &Path, w: usize, h: usize, rgba: &[u8]) -> std::io::Result<()> {
    let mut raw = Vec::with_capacity((w * 4 + 1) * h);
    for y in 0..h {
        raw.push(0);
        raw.extend_from_slice(&rgba[y * w * 4..(y + 1) * w * 4]);
    }
    let mut z = vec![0x78, 0x01];
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &x in &raw {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    let mut chunks = raw.chunks(65535).peekable();
    while let Some(c) = chunks.next() {
        z.push(if chunks.peek().is_none() { 1 } else { 0 });
        let n = c.len() as u16;
        z.extend(n.to_le_bytes());
        z.extend((!n).to_le_bytes());
        z.extend_from_slice(c);
    }
    z.extend(((b << 16) | a).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend((w as u32).to_be_bytes());
    ihdr.extend((h as u32).to_be_bytes());
    ihdr.extend([8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    std::fs::write(path, out)
}

fn shot_dir() -> PathBuf {
    PathBuf::from(std::env::var("SRS_SHOT_DIR").unwrap_or_default())
}

impl App {
    fn busy(&self, step: &str) -> bool {
        // `files=100` waits for that many files
        let waiting = step.strip_prefix("files=").and_then(|n| n.parse().ok()).is_some_and(|n: usize| self.ws.files.len() < n);
        waiting || self.scanning.is_some() || self.exec.is_some() || (self.meta_total > 0 && self.meta_done < self.meta_total) || !self.preview_fresh() || self.hist.loading || self.hist.preparing || self.map.loading || self.update.checking || self.update.job.is_some()
    }

    /// `click@x:y`, `rclick@x:y` (logical points inside the window) and
    /// `key@ctrl+s` / `key@escape` feed real pointer/keyboard events through
    /// egui, so the click goes through the same hit-testing as a mouse click.
    fn input_step(step: &str) -> Option<Vec<Vec<egui::Event>>> {
        let (kind, arg) = step.split_once('@')?;
        let mods = egui::Modifiers::default();
        match kind {
            "click" | "rclick" => {
                let (x, y) = arg.split_once(':')?;
                let pos = egui::pos2(x.parse().ok()?, y.parse().ok()?);
                let button = if kind == "rclick" { egui::PointerButton::Secondary } else { egui::PointerButton::Primary };
                Some(vec![
                    vec![egui::Event::PointerMoved(pos)],
                    vec![egui::Event::PointerButton { pos, button, pressed: true, modifiers: mods }],
                    vec![egui::Event::PointerButton { pos, button, pressed: false, modifiers: mods }],
                    vec![],
                ])
            }
            "key" => {
                let (m, k) = match arg.rsplit_once('+') {
                    Some(("ctrl", k)) => (egui::Modifiers::COMMAND, k),
                    _ => (mods, arg),
                };
                let key = egui::Key::from_name(&format!("{}{}", k[..1].to_uppercase(), &k[1..]))?;
                let ev = |pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: m };
                Some(vec![vec![ev(true)], vec![ev(false)], vec![]])
            }
            _ => None,
        }
    }

    pub fn shot_raw_input(&mut self, raw: &mut egui::RawInput) {
        if let Some(plan) = self.shots.as_mut() {
            if let Some(batch) = plan.inject.pop_front() {
                if let Some(egui::Event::PointerButton { modifiers, .. } | egui::Event::Key { modifiers, .. }) = batch.first() {
                    raw.modifiers = *modifiers;
                }
                raw.events.extend(batch);
            }
        }
    }

    fn apply_step(&mut self, step: &str) {
        match step {
            "quick" => self.go(Screen::Quick),
            "advanced" => self.go(Screen::Advanced),
            "metadata" => self.go(Screen::Metadata),
            "mapping" => {
                self.go(Screen::Mapping);
                if let Ok(p) = std::env::var("SRS_MAP") {
                    self.load_mapping_file(PathBuf::from(p), None);
                }
            }
            "mapcols" => self.map.step = 1,
            "mapresult" => self.map.step = 2,
            "review" => self.go(Screen::Review),
            "history" => self.go(Screen::History),
            "presets" => {
                self.go(Screen::Presets);
                self.presets.selected = Some("sys.photo-date".into());
            }
            "settings" => self.go(Screen::Settings),
            "select" => self.selected_file = self.ws.files.get(1).or(self.ws.files.first()).map(|f| f.id),
            "quickdemo" => {
                self.quick.tab = QuickTab::Replace;
                if let RuleKind::FindReplace { find, replace, .. } = &mut self.quick.replace {
                    *find = "IMG_".into();
                    *replace = "Hue_".into();
                }
                self.quick.add_number = true;
            }
            "movedemo" => {
                self.quick.tab = QuickTab::Move;
                self.quick.move_to = RuleKind::default_move_to();
                self.quick.add_number = false;
            }
            "swapdemo" => {
                self.quick.tab = QuickTab::Replace;
                self.quick.add_number = false;
                if let RuleKind::FindReplace { find, replace, regex, .. } = &mut self.quick.replace {
                    *find = "^(a|b)$".into();
                    *replace = "x".into();
                    *regex = true;
                }
            }
            "run" => {
                self.go(Screen::Review);
                self.review.confirmed = true;
                self.start_rename();
            }
            "undo" => {
                if let Some(Dialog::Result(info)) = &self.dialog {
                    if let Ok(rep) = &info.report {
                        if let Ok(run) = srs_core::history::load_run(&rep.journal) {
                            self.dialog = None;
                            self.request_undo(run, false);
                        }
                    }
                }
            }
            "histundo" => {
                let run = self.hist.selected.and_then(|i| self.hist.runs.get(i)).cloned().or_else(|| self.hist.runs.first().cloned());
                if let Some(run) = run {
                    self.request_undo(run, false);
                }
            }
            "usepreset" => {
                if let Some(pr) = srs_core::preset::builtin().into_iter().find(|p| p.id == "sys.photo-date") {
                    self.use_preset(&pr);
                }
            }
            "savews" => {
                if let Ok(d) = std::env::var("SRS_SHOT_DIR") {
                    self.ws.path = Some(PathBuf::from(d).join("demo.srsw"));
                    self.save_workspace(false);
                }
            }
            "openws" => {
                if let Ok(d) = std::env::var("SRS_SHOT_DIR") {
                    self.open_workspace(&PathBuf::from(d).join("demo.srsw"));
                }
            }
            "confirm" => {
                if let Some(Dialog::Confirm { prepared, .. }) = &mut self.dialog {
                    if let Some(p) = prepared.take() {
                        self.dialog = None;
                        self.start_prepared(p);
                    }
                }
            }
            "explorer" => {
                self.go(Screen::Settings);
                if let Err(e) = crate::explorer::register(false) {
                    self.toast(e, crate::theme::Tone::Err);
                }
                self.explorer = crate::explorer::state();
            }
            "runlive" => {
                self.go(Screen::Review);
                self.review.confirmed = true;
                self.start_rename();
            }
            "exportxlsx" | "exportcsv" => {
                let ext = if step == "exportcsv" { "csv" } else { "xlsx" };
                self.export_report_to(&shot_dir().join(format!("report.{ext}")));
            }
            "exportpreset" => {
                if let Some(pr) = srs_core::preset::builtin().into_iter().find(|p| p.id == "sys.photo-date") {
                    self.export_preset_to(&pr, &shot_dir().join("preset.json"));
                }
            }
            "importpreset" => {
                self.import_presets_from(&shot_dir().join("preset.json"));
                self.go(Screen::Presets);
                self.presets.selected = self.presets.user.first().map(|p| p.id.clone());
            }
            "selint" => self.hist.selected = self.hist.runs.iter().position(|r| r.needs_reconcile()),
            "stop" => {
                if let Some(e) = &self.exec {
                    e.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            }
            "selroot" => self.hist.selected = self.hist.runs.iter().position(|r| r.header.kind == srs_core::journal::RunKind::Rename),
            "selresume" => self.hist.selected = self.hist.runs.iter().position(|r| r.header.kind == srs_core::journal::RunKind::Resume),
            "selfirst" => self.hist.selected = if self.hist.runs.is_empty() { None } else { Some(0) },
            "inspect" => {
                if let Some(run) = self.hist.selected.and_then(|i| self.hist.runs.get(i)).cloned() {
                    self.inspect_run(&run);
                }
            }
            "reconcile" => {
                let run = self.hist.selected.and_then(|i| self.hist.runs.get(i)).cloned();
                if let (Some(run), Some((rid, f))) = (run, self.hist.findings.clone()) {
                    if rid == run.header.run_id {
                        self.record_reconcile(&run, &f);
                    }
                }
            }
            "histresume" => {
                if let Some(run) = self.hist.selected.and_then(|i| self.hist.runs.get(i)).cloned() {
                    self.request_undo(run, true);
                }
            }
            // Needs SRS_UPDATE_URL. The app is replaced and closes; the plan ends here.
            "update" => self.start_update(),
            "askupdate" => self.request_update(),
            "close" => self.dialog = None,
            "dark" => self.s.theme = srs_core::settings::Theme::Dark,
            "light" => self.s.theme = srs_core::settings::Theme::Light,
            "en" => self.s.language = srs_core::settings::Language::En,
            "vi" => self.s.language = srs_core::settings::Language::Vi,
            "clear" => self.clear_files(true),
            _ => {}
        }
    }

    pub fn drive_shots(&mut self, ctx: &egui::Context) {
        let Some(mut plan) = self.shots.take() else { return };
        ctx.request_repaint();
        // screenshot results
        let images: Vec<std::sync::Arc<egui::ColorImage>> = ctx.input(|i| {
            i.raw.events.iter().filter_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None }).collect()
        });
        if let Some(img) = images.into_iter().next() {
            let mut rgba = Vec::with_capacity(img.pixels.len() * 4);
            for p in &img.pixels {
                rgba.extend_from_slice(&p.to_array());
            }
            let step: String = plan.steps.get(plan.idx).cloned().unwrap_or_default().chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
            let name = format!("{:02}-{step}.png", plan.idx);
            let _ = write_png(&plan.dir.join(name), img.size[0], img.size[1], &rgba);
            plan.idx += 1;
            plan.frames = 0;
            plan.applied = false;
            plan.requested = false;
        }
        if plan.idx >= plan.steps.len() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            self.shots = None;
            return;
        }
        if !plan.applied {
            let s = plan.steps[plan.idx].clone();
            match Self::input_step(&s) {
                Some(batches) => plan.inject.extend(batches),
                None => self.apply_step(&s),
            }
            plan.applied = true;
        }
        plan.frames += 1;
        // `runlive` and `update` capture the progress dialog while the work is still going,
        // but `update` as the last step runs to its end: the plan closes the app.
        let step = plan.steps.get(plan.idx).map(String::as_str);
        let live = plan.frames > 60 && (step == Some("runlive") && self.exec.is_some() || step == Some("update") && self.update.job.is_some() && plan.idx + 1 < plan.steps.len());
        if !plan.requested && plan.frames > 25 && plan.inject.is_empty() && (live || !self.busy(&plan.steps[plan.idx])) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            plan.requested = true;
        }
        if plan.frames > 2000 {
            // give up on a step that never settles, but keep a picture of it
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            plan.requested = true;
        }
        self.shots = Some(plan);
    }
}
