//! Screen 05 — Review & run: summary, every change, explicit confirmation.

use crate::app::{central_frame, file_name, side_frame, App, Filter, Screen};
use crate::i18n::{num, tr, trs};
use crate::theme::{self, ic, pal, Tone};
use eframe::egui::{self, Margin, RichText};
use srs_core::mapping::{self, ReportRow, RowStatus};
use srs_core::preview::Status;

impl App {
    pub fn ui_review(&mut self, ctx: &egui::Context) {
        let p = pal();
        let c = self.preview.counts.clone();
        let fresh = self.preview_fresh();
        egui::SidePanel::right("review_panel").exact_width(380.0).resizable(false).frame(side_frame()).show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                theme::h2(ui, tr("Xác nhận đổi tên", "Confirm renaming"));
                ui.add_space(4.0);
                for (g, vi, en) in [
                    (ic::SHIELD, "Không bao giờ ghi đè file đã có.", "Existing files are never overwritten."),
                    (ic::REFRESH, "Đổi chéo, vòng tròn và chỉ đổi hoa/thường đi qua tên tạm.", "Swaps, cycles and case-only changes use a temporary name."),
                    (ic::HISTORY, "Mỗi bước được ghi nhật ký trước khi làm — có thể hoàn tác.", "Each step is journaled first — the run can be undone."),
                    (ic::WARN, "File đổi nội dung hoặc đang mở sẽ được bỏ qua, không bị đổi dở.", "Files that changed or are open are skipped, never half-renamed."),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(theme::icon(g, 13.0, p.accent));
                        ui.add(egui::Label::new(RichText::new(tr(vi, en)).size(12.5).color(p.text2)).wrap());
                    });
                }
                ui.add_space(10.0);
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(theme::semi(trs(format!("Nguồn tên: {}", self.mode_label()), format!("Naming: {}", self.mode_label()))));
                    ui.add(egui::Label::new(RichText::new(self.rule_summary()).size(12.5).color(p.text3)).wrap());
                    ui.add_space(6.0);
                    if c.error > 0 {
                        theme::soft_card(Tone::Err.colors().0).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(trs(format!("{} file có lỗi sẽ được giữ nguyên tên.", num(c.error)), format!("{} files with errors keep their names.", num(c.error)))).size(12.5).color(Tone::Err.colors().1));
                        });
                    }
                    if c.pending > 0 {
                        theme::soft_card(Tone::Neutral.colors().0).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(trs(format!("{} file còn chờ đọc metadata và chưa được đưa vào.", num(c.pending)), format!("{} files are still waiting for metadata and are not included.", num(c.pending)))).size(12.5));
                        });
                    }
                    if c.warning > 0 {
                        theme::soft_card(Tone::Warn.colors().0).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(trs(format!("{} file có cảnh báo — hãy xem lại cột Trạng thái.", num(c.warning)), format!("{} files have warnings — check the Status column.", num(c.warning)))).size(12.5).color(Tone::Warn.colors().1));
                        });
                    }
                    if c.moving > 0 {
                        theme::soft_card(Tone::Accent.colors().0).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(trs(format!("{} file sẽ chuyển sang thư mục khác.", num(c.moving)), format!("{} files will move to another folder.", num(c.moving)))).size(12.5));
                            let dirs = &self.preview.new_dirs;
                            if !dirs.is_empty() {
                                ui.label(RichText::new(trs(format!("Sẽ tạo {} thư mục:", num(dirs.len())), format!("{} folders will be created:", num(dirs.len())))).size(12.5));
                                egui::ScrollArea::vertical().id_salt("new_dirs").max_height(110.0).show_rows(ui, 16.0, dirs.len(), |ui, rows| {
                                    for d in &dirs[rows] {
                                        ui.add(egui::Label::new(RichText::new(crate::app::folder_label(&self.ws.inputs, d)).size(12.0).color(p.text2)).truncate()).on_hover_text(d.display().to_string());
                                    }
                                });
                            }
                        });
                    }
                    ui.add_space(6.0);
                    ui.add(theme::Check::new(&mut self.review.confirmed, theme::semi(trs(format!("Tôi đã xem lại {} thay đổi", num(c.changes())), format!("I have reviewed the {} changes", num(c.changes()))))));
                    ui.add_space(6.0);
                    let can = fresh && c.changes() > 0 && self.review.confirmed && self.exec.is_none() && self.scanning.is_none();
                    let label = if c.moving > 0 {
                        trs(format!("Đổi tên và chuyển {} mục", num(c.changes())), format!("Rename and move {} items", num(c.changes())))
                    } else {
                        trs(format!("Đổi tên {} mục", num(c.changes())), format!("Rename {} items", num(c.changes())))
                    };
                    if ui.add_enabled(can, theme::primary_icon(ic::PLAY, &label).min_size(egui::vec2(ui.available_width(), 40.0))).clicked() {
                        self.start_rename();
                    }
                    if !fresh {
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new().size(12.0));
                            ui.label(theme::muted(tr("Đang cập nhật xem trước…", "Updating preview…")));
                        });
                    } else if c.changes() == 0 {
                        ui.label(theme::muted(tr("Chưa có thay đổi nào để thực hiện.", "There is nothing to rename yet.")));
                    }
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.add(theme::icon_text(ic::EXPORT, tr("Xuất báo cáo", "Export report"))).clicked() {
                        self.export_report();
                    }
                    if ui.add(theme::secondary(tr("Sửa quy tắc", "Edit rules"))).clicked() {
                        let s = match self.ws.mode {
                            srs_core::workspace::Mode::Quick => Screen::Quick,
                            srs_core::workspace::Mode::Advanced => Screen::Advanced,
                            srs_core::workspace::Mode::Mapping => Screen::Mapping,
                        };
                        self.go(s);
                    }
                });
            });
        });
        egui::CentralPanel::default().frame(central_frame()).show(ctx, |ui| {
            self.screen_header(ui, tr("Kiểm tra & thực hiện", "Review & run"), tr("Xem lại toàn bộ thay đổi trước khi đổi tên thật trên ổ đĩa.", "Look over every change before anything is renamed on disk."));
            if !self.has_files() {
                self.empty_state(ui);
                return;
            }
            ui.horizontal(|ui| {
                let gap = ui.spacing().item_spacing.x;
                let w = ((ui.available_width() - 4.0 * gap) / 5.0 - 32.0).max(80.0);
                theme::stat(ui, &num(c.changes()), if c.moving > 0 { tr("sẽ đổi / chuyển", "to rename / move") } else { tr("sẽ đổi tên", "to rename") }, Tone::Ok, w);
                theme::stat(ui, &num(c.warning), tr("cảnh báo", "warnings"), Tone::Warn, w);
                theme::stat(ui, &num(c.error), tr("lỗi — giữ nguyên", "errors — kept"), Tone::Err, w);
                theme::stat(ui, &num(c.via_temp), tr("qua tên tạm", "via temp name"), Tone::Temp, w);
                theme::stat(ui, &num(c.unchanged + c.skipped + c.excluded + c.pending), tr("không đổi", "unchanged"), Tone::Neutral, w);
            });
            ui.add_space(10.0);
            if self.filter == Filter::All && c.changes() > 0 {
                self.filter = Filter::Changes;
            }
            theme::card().inner_margin(Margin::same(6)).show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                self.file_table(ui, "review_table", true);
            });
        });
    }

    /// Report rows for the current preview (and unmatched mapping rows).
    pub fn report_rows(&self) -> Vec<ReportRow> {
        let mut out = Vec::new();
        for (i, f) in self.ws.files.iter().enumerate() {
            let Some(r) = self.preview_row(i) else { continue };
            let new_path = r.dest_dir.as_deref().unwrap_or(f.parent()).join(&r.new_name);
            let (status, _) = crate::app::status_badge(r.status);
            let label = match r.status {
                Status::Ok => "Hợp lệ",
                Status::Warning => "Cảnh báo",
                Status::Error => "Lỗi",
                Status::Pending => "Chờ metadata",
                Status::Skipped => "Bỏ qua",
                Status::Unchanged => "Giữ nguyên",
                Status::Excluded => "Đã loại",
            };
            let _ = status;
            out.push(ReportRow {
                original_path: f.path.display().to_string(),
                original_name: f.name(),
                proposed_path: new_path.display().to_string(),
                proposed_name: r.new_name.clone(),
                source_row: r.source_row,
                status: label.into(),
                error_code: r.code.to_string(),
                reason: r.vi.clone(),
            });
        }
        if let (srs_core::workspace::Mode::Mapping, Some(m)) = (self.ws.mode, &self.map.output) {
            for r in m.rows.iter().filter(|r| r.file.is_none() && r.status != RowStatus::Ok) {
                out.push(ReportRow {
                    original_path: String::new(),
                    original_name: r.key.clone(),
                    proposed_path: String::new(),
                    proposed_name: r.proposed.clone().unwrap_or_default(),
                    source_row: Some(r.row),
                    status: "Lỗi".into(),
                    error_code: r.status.code().into(),
                    reason: r.vi.clone(),
                });
            }
        }
        out
    }

    pub fn export_report(&mut self) {
        let Some(path) = self.file_dialog()
            .add_filter("Excel", &["xlsx"])
            .add_filter("CSV (UTF-8)", &["csv"])
            .set_file_name(format!("bao-cao-doi-ten-{}.xlsx", chrono::Local::now().format("%Y%m%d-%H%M")))
            .save_file()
        else {
            return;
        };
        self.export_report_to(&path);
    }

    /// Writes the current preview / mapping report; CSV when the path ends in `.csv`, else XLSX.
    pub fn export_report_to(&mut self, path: &std::path::Path) {
        let path = path.to_path_buf();
        let rows = self.report_rows();
        let is_csv = path.extension().map(|e| e.eq_ignore_ascii_case("csv")).unwrap_or(false);
        let r = if is_csv { mapping::write_report_csv(&path, &rows) } else { mapping::write_report_xlsx(&path, &rows) };
        match r {
            Ok(()) => self.toast(trs(format!("Đã xuất {} dòng → {}", num(rows.len()), file_name(&path)), format!("Exported {} rows → {}", num(rows.len()), file_name(&path))), Tone::Ok),
            Err(e) => self.toast(format!("{}: {e}", tr("Không xuất được", "Export failed")), Tone::Err),
        }
    }
}
