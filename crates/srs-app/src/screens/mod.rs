pub mod advanced;
pub mod dialogs;
pub mod history;
pub mod mapping;
pub mod metadata;
pub mod presets;
pub mod quick;
pub mod review;
pub mod rule_edit;
pub mod settings;

use crate::app::App;
use crate::i18n::{num, tr, trs};
use crate::theme::{self, ic, pal, Tone};
use eframe::egui::{self, vec2, RichText, Sense, Ui};

impl App {
    /// Screen 09: empty workspace with a drop zone, recent workspaces and tips.
    pub fn empty_state(&mut self, ui: &mut Ui) {
        let p = pal();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(12.0);
            let w = ui.available_width().min(820.0);
            ui.vertical_centered(|ui| {
                ui.set_max_width(w);
                let (rect, resp) = ui.allocate_exact_size(vec2(w, 260.0), Sense::click());
                let fill = if resp.hovered() { p.hover } else { p.surface };
                ui.painter().rect_filled(rect, egui::CornerRadius::same(20), fill);
                theme::dashed_rect(ui, rect.shrink(1.0), p.accent);
                let c = rect.center();
                let tile = egui::Rect::from_center_size(c - vec2(0.0, 62.0), vec2(64.0, 64.0));
                let (tb, tf) = theme::tile(1);
                ui.painter().rect_filled(tile, egui::CornerRadius::same(18), tb);
                ui.painter().text(tile.center(), egui::Align2::CENTER_CENTER, ic::FOLDER.to_string(), egui::FontId::new(28.0, theme::icons()), tf);
                ui.painter().text(c + vec2(0.0, 6.0), egui::Align2::CENTER_CENTER, tr("Kéo thả thư mục hoặc file vào đây", "Drag folders or files here"), egui::FontId::new(20.0, theme::bold()), p.text);
                ui.painter().text(
                    c + vec2(0.0, 36.0),
                    egui::Align2::CENTER_CENTER,
                    tr("hoặc bấm để chọn thư mục · chưa có file nào bị đổi cho đến khi bạn xác nhận", "or click to pick a folder · nothing is renamed until you confirm"),
                    egui::FontId::new(13.5, egui::FontFamily::Proportional),
                    p.text2,
                );
                if resp.clicked() {
                    if let Some(v) = self.file_dialog().pick_folders() {
                        self.add_inputs(v);
                    }
                }
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    let bw = 330.0;
                    ui.add_space(((w - bw) / 2.0).max(0.0));
                    if ui.add(theme::primary_icon(ic::FOLDER, tr("Chọn thư mục", "Choose folder"))).clicked() {
                        if let Some(v) = self.file_dialog().pick_folders() {
                            self.add_inputs(v);
                        }
                    }
                    if ui.add(theme::icon_text(ic::DOC, tr("Chọn file", "Choose files"))).clicked() {
                        if let Some(v) = self.file_dialog().pick_files() {
                            self.add_inputs(v);
                        }
                    }
                    if ui.add(theme::icon_text(ic::OPEN, tr("Mở workspace", "Open workspace"))).clicked() {
                        if let Some(f) = self.file_dialog().add_filter("Smart Rename workspace", &["srsw"]).pick_file() {
                            self.open_workspace(&f);
                        }
                    }
                });
                if let Some((n, _)) = &self.scanning {
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new());
                        ui.label(trs(format!("Đang quét… {} mục", num(*n)), format!("Scanning… {} items", num(*n))));
                    });
                }
                ui.add_space(22.0);
                ui.columns(2, |cols| {
                    theme::card().show(&mut cols[0], |ui| {
                        ui.set_width(ui.available_width());
                        theme::h2(ui, tr("Workspace gần đây", "Recent workspaces"));
                        ui.add_space(6.0);
                        let recent = self.s.recent.clone();
                        if recent.is_empty() {
                            ui.label(theme::muted(tr("Chưa có. Lưu workspace để mở lại nhanh lần sau.", "None yet. Save a workspace to reopen it quickly.")));
                        }
                        for r in recent.iter().take(5) {
                            let resp = ui.add(egui::Button::new(RichText::new(format!("{}   ·   {}", r.name, r.opened)).color(p.text)).fill(p.subtle).min_size(vec2(ui.available_width(), 32.0)));
                            if resp.on_hover_text(r.path.display().to_string()).clicked() {
                                let path = r.path.clone();
                                self.open_workspace(&path);
                            }
                        }
                    });
                    theme::card().show(&mut cols[1], |ui| {
                        ui.set_width(ui.available_width());
                        theme::h2(ui, tr("Mẹo nhanh", "Quick tips"));
                        ui.add_space(6.0);
                        for (g, t, vi, en) in [
                            (ic::BOLT, 0, "Đổi tên nhanh: tìm & thay, thêm số thứ tự trong vài giây.", "Quick rename: find & replace, add numbers in seconds."),
                            (ic::TAG, 2, "Đặt tên ảnh theo ngày chụp EXIF, nhạc theo nghệ sĩ – bài hát.", "Name photos by EXIF date, music by artist – title."),
                            (ic::GRID, 3, "Có danh sách mã trong Excel? Ghép theo tên file để đổi hàng loạt.", "Codes in Excel? Map them by file name."),
                            (ic::UNDO, 5, "Lỡ tay? Mọi lần chạy đều hoàn tác được trong Lịch sử.", "Oops? Every run can be undone in History."),
                        ] {
                            ui.horizontal(|ui| {
                                let (bg, fg) = theme::tile(t);
                                theme::soft_card(bg).inner_margin(egui::Margin::same(6)).show(ui, |ui| ui.label(theme::icon(g, 13.0, fg)));
                                ui.add(egui::Label::new(RichText::new(tr(vi, en)).size(13.0).color(p.text2)).wrap());
                            });
                        }
                    });
                });
            });
        });
        let _ = Tone::Ok;
    }

    /// Small header used at the top of each central panel.
    pub fn screen_header(&self, ui: &mut Ui, title: &str, sub: &str) {
        theme::h1(ui, title);
        ui.label(RichText::new(sub).size(13.5).color(pal().text2));
        ui.add_space(10.0);
    }
}
