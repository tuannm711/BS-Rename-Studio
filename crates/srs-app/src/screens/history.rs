//! Screen 06 — History & recovery: every run from its journal, disk
//! reconciliation for interrupted runs, conditional undo and resume.

use crate::app::{central_frame, file_name, open_folder, App};
use crate::i18n::{num, tr, trs};
use crate::theme::{self, ic, pal, Tone};
use eframe::egui::{self, Align, CornerRadius, Layout, Margin, RichText, Stroke};
use egui_extras::{Column, TableBuilder};
use srs_core::history::{self, Location, RunInfo, RunStatus};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use srs_core::journal::{Reconciled, RunKind};

fn status_tone(s: RunStatus) -> Tone {
    match s {
        RunStatus::Completed => Tone::Ok,
        RunStatus::Partial => Tone::Warn,
        RunStatus::Cancelled => Tone::Neutral,
        RunStatus::Interrupted => Tone::Err,
        RunStatus::Reconciled => Tone::Temp,
        RunStatus::InProgress => Tone::Accent,
    }
}

fn kind_label(k: RunKind) -> &'static str {
    match k {
        RunKind::Rename => tr("Đổi tên", "Rename"),
        RunKind::Undo => tr("Hoàn tác", "Undo"),
        RunKind::Resume => tr("Tiếp tục", "Resume"),
    }
}

fn when(created: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(created).map(|d| d.with_timezone(&chrono::Local).format("%d/%m/%Y %H:%M").to_string()).unwrap_or_else(|_| created.to_string())
}

impl App {
    pub fn ui_history(&mut self, ctx: &egui::Context) {
        let p = pal();
        // A run of another window: look again every other second until it is done.
        if self.hist.runs.first().is_some_and(|r| r.status() == RunStatus::InProgress) && !self.hist.loading {
            let wait = std::time::Duration::from_secs(2);
            if self.hist.loaded.is_none_or(|t| t.elapsed() >= wait) {
                self.load_history();
            }
            ctx.request_repaint_after(wait);
        }
        egui::SidePanel::left("hist_list").exact_width(370.0).resizable(false).frame(central_frame()).show(ctx, |ui| {
            ui.horizontal(|ui| {
                theme::h1(ui, tr("Lịch sử", "History"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if theme::icon_button(ui, ic::REFRESH, tr("Tải lại", "Reload")).clicked() {
                        self.load_history();
                    }
                    if theme::icon_button(ui, ic::FOLDER, tr("Mở thư mục nhật ký", "Open journal folder")).clicked() {
                        open_folder(&history::journal_dir());
                    }
                });
            });
            ui.label(RichText::new(tr("Mỗi lần chạy có một nhật ký riêng.", "Each run has its own journal.")).size(13.0).color(p.text2));
            ui.add_space(8.0);
            if self.hist.loading && self.hist.runs.is_empty() {
                ui.add(egui::Spinner::new());
            }
            if !self.hist.loading && self.hist.runs.is_empty() {
                theme::soft_card(p.surface).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(theme::muted(tr("Chưa có lần chạy nào.", "No runs yet.")));
                });
            }
            let mut pick = None;
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                for (i, r) in self.hist.runs.iter().enumerate() {
                    let sel = self.hist.selected == Some(i);
                    let st = r.status();
                    let resp = theme::click_card(ui, egui::Frame::new()
                        .fill(if sel { p.accent_soft } else { p.surface })
                        .stroke(Stroke::new(1.0_f32, if sel { p.accent } else { p.border }))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::symmetric(12, 10))
                        , |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let (tb, tf) = theme::tile(match r.header.kind {
                                    RunKind::Rename => 4,
                                    RunKind::Undo => 5,
                                    RunKind::Resume => 3,
                                });
                                theme::soft_card(tb).inner_margin(Margin::same(6)).show(ui, |ui| {
                                    ui.label(theme::icon(if r.header.kind == RunKind::Undo { ic::UNDO } else { ic::PLAY }, 12.0, tf));
                                });
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.add(egui::Label::new(theme::semi(&r.header.label).size(13.5)).truncate());
                                    ui.label(theme::muted(format!("{} · {} {}", when(&r.header.created), num(r.header.items.len()), tr("mục", "items"))));
                                });
                            });
                            ui.horizontal(|ui| {
                                theme::badge(ui, kind_label(r.header.kind), Tone::Accent);
                                theme::badge(ui, if crate::i18n::is_en() { st.label_en() } else { st.label_vi() }, status_tone(st));
                                if r.undone_by.is_some() {
                                    theme::badge(ui, tr("đã hoàn tác", "undone"), Tone::Neutral);
                                }
                            });
                        });
                    if resp.response.clicked() {
                        pick = Some(i);
                    }
                    ui.add_space(4.0);
                }
                for (path, e) in &self.hist.bad {
                    ui.label(RichText::new(format!("{}: {e}", file_name(path))).size(12.0).color(Tone::Err.colors().1));
                }
            });
            if let Some(i) = pick {
                self.hist.selected = Some(i);
                self.hist.findings = None;
            }
        });
        egui::CentralPanel::default().frame(central_frame()).show(ctx, |ui| {
            let Some(v) = self.hist.selected.filter(|&i| i < self.hist.runs.len()).map(|i| self.hist_view(i)) else {
                self.screen_header(ui, tr("Lịch sử & khôi phục", "History & recovery"), tr("Chọn một lần chạy để xem chi tiết, hoàn tác hoặc khôi phục.", "Pick a run to see details, undo or recover."));
                return;
            };
            let run = v.run.clone();
            let st = run.status();
            theme::h1(ui, &run.header.label);
            ui.horizontal_wrapped(|ui| {
                theme::badge(ui, kind_label(run.header.kind), Tone::Accent);
                theme::badge(ui, if crate::i18n::is_en() { st.label_en() } else { st.label_vi() }, status_tone(st));
                ui.label(theme::muted(format!("{} · {}", when(&run.header.created), run.header.run_id)));
            });
            if !run.header.rule_summary.is_empty() {
                ui.add(egui::Label::new(RichText::new(&run.header.rule_summary).size(12.5).color(p.text3)).truncate());
            }
            ui.add_space(8.0);
            let (moved, original, other) = v.counts;
            ui.horizontal_wrapped(|ui| {
                theme::stat(ui, &num(moved), tr("ở tên mới", "at new name"), Tone::Ok, 120.0);
                theme::stat(ui, &num(original), tr("ở tên cũ", "at old name"), Tone::Neutral, 120.0);
                theme::stat(ui, &num(other), tr("tên tạm / chưa rõ", "temp / unknown"), if other > 0 { Tone::Err } else { Tone::Neutral }, 120.0);
            });
            ui.add_space(8.0);
            if st == RunStatus::InProgress {
                theme::soft_card(Tone::Accent.colors().0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().size(14.0));
                        ui.label(RichText::new(tr(
                            "Lần chạy này đang được thực hiện ở một cửa sổ khác. Hoàn tác, tiếp tục và đối chiếu dùng được khi chạy xong.",
                            "Another window is executing this run. Undo, resume and the disk check are available when it is done.",
                        )).size(12.5));
                    });
                });
                ui.add_space(6.0);
            }
            if run.needs_reconcile() {
                theme::soft_card(Tone::Err.colors().0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(theme::semi(tr("Lần chạy bị gián đoạn (mất điện, ứng dụng bị tắt…)", "This run was interrupted (power loss, app closed…)")).color(Tone::Err.colors().1));
                    ui.label(RichText::new(trs(
                        format!("{} bước chưa rõ kết quả. Hoàn tác và tiếp tục bị khoá cho đến khi đối chiếu với ổ đĩa — ứng dụng không tự sửa gì.", run.uncertain_steps().len()),
                        format!("{} steps have an unknown outcome. Undo and resume stay locked until you reconcile with the disk — nothing is fixed automatically.", run.uncertain_steps().len()),
                    ))
                    .size(12.5)
                    .color(Tone::Err.colors().1));
                    if ui.add(theme::primary_icon(ic::SEARCH, tr("Đối chiếu ổ đĩa", "Check the disk"))).clicked() {
                        self.inspect_run(&run);
                    }
                });
                ui.add_space(6.0);
            }
            if let Some((rid, f)) = self.hist.findings.clone() {
                if rid == run.header.run_id {
                    theme::card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        theme::h2(ui, tr("Kết quả đối chiếu", "Disk check result"));
                        if f.is_empty() {
                            ui.label(RichText::new(tr(
                                "Nhật ký đã ghi rõ kết quả của mọi bước — không có bước nào làm dở. Ghi nhận để mở khoá hoàn tác và tiếp tục.",
                                "The journal has a clear outcome for every step — nothing was half done. Record it to unlock undo and resume.",
                            )).size(12.5));
                        }
                        for x in &f {
                            ui.horizontal(|ui| {
                                let (t, l) = match x.state {
                                    Reconciled::Done => (Tone::Ok, tr("đã đổi", "done")),
                                    Reconciled::NotDone => (Tone::Neutral, tr("chưa đổi", "not done")),
                                    Reconciled::Unknown => (Tone::Err, tr("không rõ", "unknown")),
                                };
                                theme::badge(ui, l, t);
                                ui.label(RichText::new(&x.vi).size(12.5));
                            });
                        }
                        ui.label(theme::muted(tr("Ghi nhận sẽ lưu kết quả này vào nhật ký; sau đó có thể hoàn tác hoặc tiếp tục.", "Recording saves this into the journal; then you can undo or resume.")));
                        if ui.add(theme::primary(tr("Ghi nhận kết quả", "Record result"))).clicked() {
                            self.record_reconcile(&run, &f);
                        }
                    });
                    ui.add_space(6.0);
                }
            }
            ui.horizontal(|ui| {
                let (moved, other) = { let c = run.counts(); (c.0, c.2) };
                let idle = !run.needs_reconcile() && st != RunStatus::InProgress && !self.hist.preparing && self.exec.is_none();
                let can_undo = idle && run.header.kind != RunKind::Resume && run.undone_by.is_none() && moved + other > 0;
                if ui.add_enabled(can_undo, theme::primary_icon(ic::UNDO, tr("Hoàn tác lần chạy", "Undo this run"))).clicked() {
                    self.request_undo((*run).clone(), false);
                }
                let can_resume = idle && run.header.kind != RunKind::Undo && run.undone_by.is_none() && run.resumed_by.is_none() && original + other > 0 && st != RunStatus::Completed;
                if ui.add_enabled(can_resume, theme::icon_text(ic::PLAY, tr("Tiếp tục phần còn lại", "Resume the rest"))).clicked() {
                    self.request_undo((*run).clone(), true);
                }
                if ui.add(theme::icon_text(ic::DOC, tr("Mở nhật ký", "Open journal"))).clicked() {
                    crate::app::reveal(&run.path);
                }
                if self.hist.preparing {
                    ui.add(egui::Spinner::new());
                }
            });
            if run.header.kind == RunKind::Resume {
                let src = run.header.source_run.clone().unwrap_or_default();
                ui.label(theme::muted(trs(
                    format!("Lần này tiếp tục {src}. Muốn trả lại tên cũ, hãy hoàn tác từ lần chạy gốc — toàn bộ chuỗi sẽ được hoàn tác cùng lúc."),
                    format!("This continues {src}. To get the old names back, undo the original run — the whole chain is undone together."),
                )));
            }
            if let Some(r) = &run.resumed_by {
                ui.label(theme::muted(format!("{} {r}", tr("Đã được tiếp tục bởi", "Resumed by"))));
            }
            if let Some(u) = &run.undone_by {
                ui.label(theme::muted(format!("{} {u}", tr("Đã được hoàn tác bởi", "Undone by"))));
            }
            for (dirs, vi, en) in [(&v.created, "Đã tạo {} thư mục", "Created {} folders"), (&v.kept, "Giữ lại {} thư mục vì còn chứa file khác", "Kept {} folders because they hold other files")] {
                if !dirs.is_empty() {
                    let list = dirs.iter().take(20).map(|d| d.display().to_string()).collect::<Vec<_>>().join("\n");
                    ui.label(theme::muted(tr(vi, en).replace("{}", &num(dirs.len())))).on_hover_text(list);
                }
            }
            ui.add_space(8.0);
            theme::card().inner_margin(Margin::same(6)).show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                let items = &run.header.items;
                let locs = v.locs.clone();
                TableBuilder::new(ui)
                    .id_salt("hist_items")
                    .cell_layout(Layout::left_to_right(Align::Center))
                    .column(Column::remainder().at_least(140.0).clip(true))
                    .column(Column::exact(20.0))
                    .column(Column::remainder().at_least(140.0).clip(true))
                    .column(Column::exact(130.0))
                    .header(30.0, |mut h| {
                        h.col(|ui| theme::caption(ui, tr("Tên trước", "Before")));
                        h.col(|_| {});
                        h.col(|ui| theme::caption(ui, tr("Tên sau", "After")));
                        h.col(|ui| theme::caption(ui, tr("Hiện ở", "Now at")));
                    })
                    .body(|body| {
                        body.rows(32.0, items.len(), |mut row| {
                            let it = &items[row.index()];
                            row.col(|ui| {
                                ui.add(egui::Label::new(RichText::new(file_name(&it.from)).color(p.text)).truncate()).on_hover_text(it.from.display().to_string());
                            });
                            row.col(|ui| {
                                ui.label(theme::icon(ic::RIGHT, 9.0, p.text3));
                            });
                            row.col(|ui| {
                                ui.add(egui::Label::new(theme::semi(crate::app::target_label(&it.from, &it.to)).color(p.accent_dark)).truncate()).on_hover_text(it.to.display().to_string());
                            });
                            row.col(|ui| {
                                let (t, l) = match locs.get(&it.id).cloned().unwrap_or(Location::Unknown) {
                                    Location::Target => (Tone::Ok, tr("tên mới", "new name")),
                                    Location::Original => (Tone::Neutral, tr("tên cũ", "old name")),
                                    Location::Temp(_) => (Tone::Temp, tr("tên tạm", "temp name")),
                                    Location::Unknown => (Tone::Err, tr("chưa rõ", "unknown")),
                                };
                                theme::badge(ui, l, t);
                            });
                        });
                    });
            });
        });
    }
}

/// Cached, derived view of one run in the History screen.
pub struct HistView {
    pub run_id: String,
    pub run: Arc<RunInfo>,
    pub locs: Arc<HashMap<u64, Location>>,
    pub counts: (usize, usize, usize),
    pub created: Arc<Vec<PathBuf>>,
    pub kept: Arc<Vec<PathBuf>>,
}

impl App {
    /// The selected run with its locations after resume/undo follow-ups; built
    /// once per selection instead of every frame.
    pub fn hist_view(&mut self, i: usize) -> HistView {
        let id = self.hist.runs[i].header.run_id.clone();
        if let Some(v) = &self.hist.view {
            if v.run_id == id {
                return HistView { run_id: id, run: v.run.clone(), locs: v.locs.clone(), counts: v.counts, created: v.created.clone(), kept: v.kept.clone() };
            }
        }
        let run = Arc::new(self.hist.runs[i].clone());
        let chain = history::follow_ups(&run, &self.hist.runs);
        let locs = run.locations_after(&chain);
        let counts = history::counts_of(locs.values());
        let created = Arc::new(run.created_dirs().into_iter().map(|d| d.0).collect());
        let kept = Arc::new(run.kept_dirs());
        let v = HistView { run_id: id, run, locs: Arc::new(locs), counts, created, kept };
        self.hist.view = Some(HistView { run_id: v.run_id.clone(), run: v.run.clone(), locs: v.locs.clone(), counts, created: v.created.clone(), kept: v.kept.clone() });
        v
    }

    pub fn inspect_run(&mut self, run: &history::RunInfo) {
        self.hist.findings = Some((run.header.run_id.clone(), history::inspect(run)));
    }

    pub fn record_reconcile(&mut self, run: &history::RunInfo, f: &[history::DiskFinding]) {
        match history::reconcile(run, f) {
            Ok(()) => {
                self.toast(tr("Đã ghi nhận kết quả đối chiếu", "Reconciliation recorded"), Tone::Ok);
                self.hist.findings = None;
                self.load_history();
            }
            Err(e) if srs_core::lock::is_busy(&e) => self.toast(tr(srs_core::lock::BUSY.0, srs_core::lock::BUSY.1), Tone::Warn),
            Err(e) => self.toast(e.to_string(), Tone::Err),
        }
    }
}
