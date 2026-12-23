//! Screen 03 — Metadata & template builder: inspect what each file carries and
//! build a name formula by clicking fields.

use super::rule_edit;
use crate::app::{central_frame, side_frame, App, Screen};
use crate::i18n::{num, tr, trs};
use crate::theme::{self, ic, pal, Tone};
use crate::thumbs::Thumbs;
use eframe::egui::{self, vec2, Align, Layout, Margin, RichText, Sense};
use egui_extras::{Column, TableBuilder};
use srs_core::metadata::ReadStatus;
use srs_core::rules::{Compiled, FileCtx, Outcome, Rule, RuleKind};
use srs_core::template;
use srs_core::workspace::Mode;

const NAMESPACES: [&str; 8] = ["File", "Exif", "Image", "Audio", "Video", "Pdf", "Office", "Counter"];

impl App {
    pub fn ui_metadata(&mut self, ctx: &egui::Context) {
        let p = pal();
        egui::SidePanel::right("meta_panel").exact_width(400.0).resizable(false).frame(side_frame()).show(ctx, |ui| {
            theme::side_scroll(ui, |ui| {
                theme::h2(ui, tr("Trình tạo mẫu tên", "Name template builder"));
                ui.label(theme::muted(tr("Bấm vào một trường bên trái hoặc nút bên dưới để chèn.", "Click a field on the left or a button below to insert it.")));
                ui.add_space(6.0);
                ui.add(theme::input_area(&mut self.meta_ui.template, 3).font(egui::TextStyle::Monospace));
                rule_edit::template_status(ui, &self.meta_ui.template);
                ui.add_space(8.0);
                let groups: Vec<(usize, &str)> = NAMESPACES.into_iter().enumerate().collect();
                if let Some(i) = theme::choices(ui, theme::CHOICE_MAX, &groups, |i| i == self.meta_ui.ns) {
                    self.meta_ui.ns = i;
                }
                ui.add_space(8.0);
                let ns = NAMESPACES[self.meta_ui.ns];
                let keys: Vec<_> = template::KEYS.iter().filter(|(k, _, _)| k.split('.').next() == Some(ns)).collect();
                let items: Vec<(&str, &str)> = keys.iter().map(|(k, vi, en)| (k.split('.').nth(1).unwrap_or(k), tr(vi, en))).collect();
                if let Some(i) = theme::tokens(ui, &items) {
                    self.meta_ui.template.push_str(&format!("{{{}}}", keys[i].0));
                }
                ui.add_space(6.0);
                ui.label(theme::semi(tr("Thêm nhanh", "Quick add")).size(12.5).color(p.text2));
                let quick = [("_", "_"), ("-", "-"), (tr("Dấu cách", "Space"), " "), (tr("Số đếm", "Counter"), "{Counter:000}"), (tr("Tên gốc", "Base name"), "{File.BaseName}"), (tr("Xoá hết", "Clear"), "")];
                match theme::tokens(ui, &quick) {
                    Some(5) => self.meta_ui.template.clear(),
                    Some(i) => self.meta_ui.template.push_str(quick[i].1),
                    None => {}
                }
                ui.add_space(10.0);
                ui.label(theme::semi(tr("Khi thiếu dữ liệu", "When data is missing")).size(12.5).color(p.text2));
                rule_edit::missing_combo(ui, "meta-missing", &mut self.meta_ui.missing, false);
                ui.add_space(10.0);
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    theme::h2(ui, tr("Xem thử", "Sample"));
                    self.template_samples(ui);
                });
                ui.add_space(10.0);
                let ok = template::parse(&self.meta_ui.template).is_ok() && !self.meta_ui.template.trim().is_empty();
                if ui.add_enabled(ok, theme::primary_icon(ic::ADD, tr("Thêm vào pipeline Nâng cao", "Add to the Advanced pipeline"))).clicked() {
                    self.adv.add(RuleKind::Template { expr: self.meta_ui.template.clone(), missing: self.meta_ui.missing, counter_start: 1, counter_step: 1, reset_per_folder: false });
                    self.ws.mode = Mode::Advanced;
                    self.go(Screen::Advanced);
                    self.toast(tr("Đã thêm bước Mẫu metadata", "Template step added"), Tone::Ok);
                }
                ui.add_space(4.0);
                if ui.add_enabled(ok, theme::secondary(tr("Thay toàn bộ pipeline bằng mẫu này", "Replace the pipeline with this"))).clicked() {
                    self.adv.rules.clear();
                    self.adv.add(RuleKind::Template { expr: self.meta_ui.template.clone(), missing: self.meta_ui.missing, counter_start: 1, counter_step: 1, reset_per_folder: false });
                    self.go(Screen::Advanced);
                }
            });
        });
        egui::CentralPanel::default().frame(central_frame()).show(ctx, |ui| {
            self.screen_header(ui, tr("Metadata & mẫu tên", "Metadata & templates"), tr("Xem thông tin bên trong file (EXIF, tag nhạc, video, PDF, Office) và dùng để đặt tên.", "See what is inside each file and use it to build names."));
            if !self.has_files() {
                self.empty_state(ui);
                return;
            }
            let h = ui.available_height();
            if self.s.thumbnails {
                self.thumbs.get_or_insert_with(|| Thumbs::new(ctx)).begin(ctx);
            } else {
                self.thumbs = None;
            }
            let list = |app: &mut Self, ui: &mut egui::Ui, h: f32| {
                theme::card().inner_margin(Margin::same(6)).show(ui, |ui| {
                    ui.set_height(h - 14.0);
                    ui.set_width(ui.available_width());
                    app.meta_file_list(ui);
                });
            };
            // Side by side there would be no room left for the values.
            let stacked = ui.available_width() < 560.0;
            let gap = ui.spacing().item_spacing.y;
            let top = ((h - gap) * 0.4).floor();
            let mut fields_h = h;
            if stacked {
                list(self, ui, top);
                fields_h = h - gap - top;
            }
            ui.columns(if stacked { 1 } else { 2 }, |cols| {
                if !stacked {
                    list(self, &mut cols[0], h);
                }
                theme::card().show(&mut cols[usize::from(!stacked)], |ui| {
                    ui.set_height(fields_h - 34.0);
                    ui.set_width(ui.available_width());
                    self.meta_fields(ui);
                });
            });
            if let Some(t) = &mut self.thumbs {
                t.end();
            }
        });
    }

    fn meta_file_list(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        let idx = self.visible();
        let files = self.ws.files.clone();
        let mut pick = None;
        TableBuilder::new(ui)
            .id_salt("meta_files")
            .sense(Sense::click())
            .cell_layout(Layout::left_to_right(Align::Center))
            .min_scrolled_height(60.0)
            .column(Column::remainder().clip(true))
            .column(Column::exact(96.0))
            .header(28.0, |mut h| {
                h.col(|ui| theme::caption(ui, tr("File", "File")));
                h.col(|ui| theme::caption(ui, tr("Metadata", "Metadata")));
            })
            .body(|body| {
                body.rows(32.0, idx.len(), |mut row| {
                    let f = &files[idx[row.index()]];
                    row.set_selected(self.selected_file == Some(f.id));
                    row.col(|ui| {
                        match self.thumbs.as_mut().and_then(|t| t.get(f)) {
                            Some(t) => {
                                // same width for every shape, so the names line up
                                let (r, resp) = ui.allocate_exact_size(vec2(38.0, 28.0), Sense::hover());
                                let size = t.size_vec2();
                                let size = size * (r.width() / size.x).min(r.height() / size.y);
                                egui::Image::new(&t).corner_radius(3).paint_at(ui, egui::Rect::from_center_size(r.center(), size));
                                resp.on_hover_ui(|ui| {
                                    ui.image(&t);
                                });
                            }
                            None => {
                                ui.label(theme::icon(crate::app::kind_icon(f.kind), 13.0, p.text3));
                            }
                        }
                        ui.add(egui::Label::new(RichText::new(f.name()).color(p.text)).truncate());
                    });
                    row.col(|ui| match self.ws.meta.get(&f.id) {
                        None => {
                            theme::badge(ui, tr("đang đọc", "reading"), Tone::Neutral);
                        }
                        Some(m) => {
                            let n = m.fields.len();
                            match &m.status {
                                ReadStatus::Ok => theme::badge(ui, &format!("{n} {}", tr("trường", "fields")), Tone::Ok),
                                ReadStatus::Unsupported => theme::badge(ui, tr("chỉ hệ thống", "file only"), Tone::Neutral),
                                ReadStatus::Failed(e) => theme::badge(ui, tr("lỗi đọc", "read error"), Tone::Warn).on_hover_text(e),
                            };
                        }
                    });
                    if row.response().clicked() {
                        pick = Some(f.id);
                    }
                });
            });
        if let Some(id) = pick {
            self.selected_file = Some(id);
            self.ensure_meta(id);
        }
    }

    fn meta_fields(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        let Some(id) = self.selected_file.or_else(|| self.ws.files.first().map(|f| f.id)) else { return };
        self.ensure_meta(id);
        let Some(f) = self.ws.files.iter().find(|f| f.id == id).cloned() else { return };
        let Some(m) = self.ws.meta.get(&id).cloned() else { return };
        ui.horizontal(|ui| {
            let (bg, fg) = theme::tile(2);
            match self.thumbs.as_mut().and_then(|t| t.get(&f)) {
                Some(t) => {
                    ui.add(egui::Image::new(&t).fit_to_exact_size(vec2(120.0, 90.0)).corner_radius(6));
                }
                None => {
                    theme::icon_tile(ui, bg, fg, crate::app::kind_icon(f.kind), 34.0);
                }
            }
            ui.vertical(|ui| {
                ui.add(egui::Label::new(theme::semi(f.name()).size(15.0)).truncate());
                ui.label(theme::muted(format!("{} · {} · {}", if crate::i18n::is_en() { f.kind.label_en() } else { f.kind.label_vi() }, crate::i18n::bytes(f.size), m.parser)));
            });
        });
        match &m.status {
            ReadStatus::Failed(e) => {
                theme::soft_card(Tone::Warn.colors().0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(format!("{} {e}", tr("Không đọc được nội dung file:", "Could not read the file contents:"))).size(12.5).color(Tone::Warn.colors().1));
                });
            }
            ReadStatus::Unsupported => {
                // the column is justified, which would stretch the words of a wrapped line
                ui.vertical(|ui| ui.label(theme::muted(tr("Loại file này chỉ có thông tin hệ thống (tên, ngày, kích thước).", "Only file-system information is available for this type."))));
            }
            ReadStatus::Ok => {}
        }
        ui.add_space(6.0);
        let mut insert = None;
        TableBuilder::new(ui)
            .id_salt("meta_fields")
            .sense(Sense::click())
            .cell_layout(Layout::left_to_right(Align::Center))
            .min_scrolled_height(60.0)
            .column(Column::initial(140.0).clip(true))
            .column(Column::remainder().clip(true))
            .column(Column::initial(84.0).clip(true))
            .header(28.0, |mut h| {
                h.col(|ui| theme::caption(ui, tr("Trường", "Field")));
                h.col(|ui| theme::caption(ui, tr("Giá trị", "Value")));
                h.col(|ui| theme::caption(ui, tr("Nguồn", "Source")));
            })
            .body(|body| {
                body.rows(30.0, m.fields.len(), |mut row| {
                    let fl = &m.fields[row.index()];
                    row.col(|ui| {
                        ui.label(RichText::new(&fl.key).family(egui::FontFamily::Monospace).size(12.5).color(p.accent_dark));
                    });
                    row.col(|ui| {
                        let r = ui.add(egui::Label::new(RichText::new(fl.value.display()).color(p.text)).truncate());
                        if let Some(n) = &fl.note {
                            ui.label(theme::icon(ic::INFO, 11.0, Tone::Warn.colors().1)).on_hover_text(n);
                        }
                        r.on_hover_text(format!("{} · {}", fl.value.type_label(), fl.raw_key));
                    });
                    row.col(|ui| {
                        ui.add(egui::Label::new(RichText::new(&fl.source).size(12.0).color(p.text3)).truncate());
                    });
                    if row.response().on_hover_text(tr("Bấm để chèn vào mẫu tên", "Click to insert into the template")).clicked() {
                        insert = Some(fl.key.clone());
                    }
                });
            });
        if let Some(k) = insert {
            self.meta_ui.template.push_str(&format!("{{{k}}}"));
        }
        let _ = num(0);
    }

    fn template_samples(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        let rule = Rule::new(1, RuleKind::Template { expr: self.meta_ui.template.clone(), missing: self.meta_ui.missing, counter_start: 1, counter_step: 1, reset_per_folder: false });
        let compiled = match Compiled::new(&[rule]) {
            Ok(c) => c,
            Err(e) => {
                ui.label(RichText::new(trs(e.vi, e.en)).color(Tone::Err.colors().1));
                return;
            }
        };
        let mut picks: Vec<usize> = Vec::new();
        if let Some(sel) = self.selected_file.and_then(|id| self.ws.files.iter().position(|f| f.id == id)) {
            picks.push(sel);
        }
        for i in 0..self.ws.files.len().min(6) {
            if !picks.contains(&i) {
                picks.push(i);
            }
        }
        picks.truncate(6);
        if picks.is_empty() {
            ui.label(theme::muted(tr("Thêm file để xem thử.", "Add files to see samples.")));
            return;
        }
        let files = self.ws.files.clone();
        let meta = self.ws.meta.clone();
        let ctxs: Vec<FileCtx> = picks.iter().map(|&i| FileCtx { entry: &files[i], meta: meta.get(&files[i].id), table: None }).collect();
        let res = compiled.eval_all(&ctxs, self.s.time_policy);
        for (k, r) in res.iter().enumerate() {
            let f = &files[picks[k]];
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(RichText::new(f.name()).size(12.5).color(p.text3)).truncate());
            });
            ui.horizontal(|ui| {
                ui.label(theme::icon(ic::RIGHT, 9.0, p.text3));
                match &r.outcome {
                    Outcome::Name(n) => {
                        ui.label(RichText::new(n).family(egui::FontFamily::Monospace).color(p.accent_dark));
                        if let Some((vi, en)) = r.warnings.first() {
                            ui.label(theme::icon(ic::WARN, 11.0, Tone::Warn.colors().1)).on_hover_text(trs(vi.clone(), en.clone()));
                        }
                    }
                    Outcome::Pending => {
                        ui.label(theme::muted(tr("đang đọc metadata…", "reading metadata…")));
                    }
                    Outcome::Skip { vi, en } => {
                        ui.label(RichText::new(trs(vi.clone(), en.clone())).color(Tone::Neutral.colors().1));
                    }
                    Outcome::Error { vi, en, .. } => {
                        ui.label(RichText::new(trs(vi.clone(), en.clone())).color(Tone::Err.colors().1));
                    }
                }
            });
            ui.add_space(2.0);
        }
    }
}
