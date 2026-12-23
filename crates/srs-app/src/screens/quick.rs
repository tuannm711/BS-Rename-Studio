//! Screen 01 — Quick rename: one common rule (+ optional numbering) with a live
//! preview of every file.

use super::rule_edit;
use crate::app::{central_frame, side_frame, App, Dialog, QuickTab};
use crate::i18n::tr;
use crate::theme::{self, pal, Tone};
use eframe::egui::{self, RichText};

impl App {
    pub fn ui_quick(&mut self, ctx: &egui::Context) {
        let p = pal();
        egui::SidePanel::right("quick_panel").exact_width(360.0).resizable(false).frame(side_frame()).show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                theme::h2(ui, tr("Bạn muốn đổi gì?", "What do you want to change?"));
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    for (t, l) in [
                        (QuickTab::Replace, tr("Tìm & thay", "Find & replace")),
                        (QuickTab::Affix, tr("Thêm chữ", "Add text")),
                        (QuickTab::Number, tr("Đánh số", "Numbering")),
                        (QuickTab::Case, tr("Hoa / thường", "Case")),
                        (QuickTab::Clean, tr("Làm sạch", "Clean up")),
                        (QuickTab::Ext, tr("Đuôi file", "Extension")),
                        (QuickTab::Move, tr("Vào thư mục", "Into folders")),
                    ] {
                        if theme::chip(ui, l, self.quick.tab == t).clicked() {
                            self.quick.tab = t;
                        }
                    }
                });
                ui.add_space(10.0);
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let tab = self.quick.tab;
                    rule_edit::rule_editor(ui, &format!("quick-{tab:?}"), self.quick.primary_mut());
                });
                if self.quick.tab != QuickTab::Number {
                    ui.add_space(10.0);
                    theme::card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(theme::Check::new(&mut self.quick.add_number, theme::semi(tr("Thêm số thứ tự sau bước này", "Also add a sequence number"))));
                        if self.quick.add_number {
                            rule_edit::rule_editor(ui, "quick-num", &mut self.quick.number);
                        }
                    });
                }
                ui.add_space(10.0);
                theme::soft_card(p.subtle).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(tr(
                        "Xem trước cập nhật ngay khi bạn gõ. Chưa có file nào bị đổi cho đến khi bạn bấm “Kiểm tra & đổi tên” và xác nhận.",
                        "The preview updates as you type. Nothing is renamed until you open “Review & rename” and confirm.",
                    ))
                    .size(12.5)
                    .color(p.text2));
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add(theme::secondary(tr("Lưu thành mẫu…", "Save as preset…"))).clicked() {
                        self.dialog = Some(Dialog::SavePreset { name: String::new(), category: Default::default(), description: String::new() });
                    }
                    if ui.add(theme::secondary(tr("Mở trong Nâng cao", "Open in Advanced"))).clicked() {
                        self.adv.rules = self.quick.rules();
                        self.adv.selected = Some(0);
                        self.go(crate::app::Screen::Advanced);
                    }
                });
            });
        });
        egui::CentralPanel::default().frame(central_frame()).show(ctx, |ui| {
            self.screen_header(ui, tr("Đổi tên nhanh", "Quick rename"), tr("Chọn một thao tác phổ biến, xem kết quả ngay trên toàn bộ danh sách.", "Pick a common action and see the result on the whole list."));
            if !self.has_files() {
                self.empty_state(ui);
                return;
            }
            if let Some(e) = &self.preview.rule_error {
                theme::soft_card(Tone::Err.colors().0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(crate::i18n::trs(e.vi.clone(), e.en.clone())).color(Tone::Err.colors().1));
                });
                ui.add_space(6.0);
            }
            theme::card().inner_margin(egui::Margin::same(6)).show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                self.file_table(ui, "quick_table", true);
            });
        });
    }
}
