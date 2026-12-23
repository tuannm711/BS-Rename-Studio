//! Screen 02 — Advanced rules: an ordered pipeline with conditions, and a
//! per-file trace showing what every step did.

use super::rule_edit;
use crate::app::{central_frame, side_frame, App, Dialog};
use crate::i18n::{tr, trs};
use crate::theme::{self, ic, pal, Tone};
use eframe::egui::{self, vec2, CornerRadius, Margin, RichText, Sense, Stroke};

enum PipeAction {
    Select(usize),
    Up(usize),
    Down(usize),
    Delete(usize),
    Duplicate(usize),
}

impl App {
    pub fn ui_advanced(&mut self, ctx: &egui::Context) {
        let p = pal();
        egui::SidePanel::right("adv_panel").exact_width(390.0).resizable(false).frame(side_frame()).show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal(|ui| {
                    theme::h2(ui, &trs(format!("Pipeline · {} quy tắc", self.adv.rules.len()), format!("Pipeline · {} rules", self.adv.rules.len())));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.menu_button(theme::semi(tr("＋ Thêm", "＋ Add")).color(p.accent), |ui| {
                            for k in rule_edit::all_kinds() {
                                let l = if crate::i18n::is_en() { k.label_en() } else { k.label_vi() };
                                if ui.button(l).clicked() {
                                    self.adv.add(k);
                                    ui.close_menu();
                                }
                            }
                        });
                    });
                });
                ui.label(theme::muted(tr("Các bước chạy lần lượt từ trên xuống; bước sau nhận tên do bước trước tạo ra.", "Steps run top to bottom; each step receives the previous result.")));
                ui.add_space(6.0);
                let mut act = None;
                let n = self.adv.rules.len();
                for i in 0..n {
                    let sel = self.adv.selected == Some(i);
                    let r = &mut self.adv.rules[i];
                    let fill = if sel { p.accent_soft } else { p.surface };
                    let stroke = if sel { p.accent } else { p.border };
                    let resp = theme::click_card(ui, egui::Frame::new().fill(fill).stroke(Stroke::new(1.0_f32, stroke)).corner_radius(CornerRadius::same(12)).inner_margin(Margin::symmetric(10, 8)), |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (rect, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
                            ui.painter().rect_filled(rect, CornerRadius::same(7), if r.enabled { p.accent } else { p.border_strong });
                            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, (i + 1).to_string(), egui::FontId::new(12.0, theme::sb()), egui::Color32::WHITE);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                let title = if crate::i18n::is_en() { r.title_en() } else { r.title_vi() };
                                ui.label(theme::semi(title).size(13.5).color(if r.enabled { p.text } else { p.text3 }));
                                ui.add(egui::Label::new(RichText::new(rule_edit::summary(&r.kind)).size(12.0).color(p.text3).family(egui::FontFamily::Monospace)).truncate());
                                if !r.condition.is_always() {
                                    theme::badge(ui, tr("có điều kiện", "conditional"), Tone::Temp);
                                }
                            });
                        });
                        ui.horizontal(|ui| {
                            ui.add(theme::Check::new(&mut r.enabled, RichText::new(tr("Bật", "On")).size(12.0)));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if theme::icon_button(ui, ic::DELETE, tr("Xoá", "Delete")).clicked() {
                                    act = Some(PipeAction::Delete(i));
                                }
                                if theme::icon_button(ui, ic::COPY, tr("Nhân bản", "Duplicate")).clicked() {
                                    act = Some(PipeAction::Duplicate(i));
                                }
                                if i + 1 < n && theme::icon_button(ui, ic::DOWN, tr("Xuống", "Down")).clicked() {
                                    act = Some(PipeAction::Down(i));
                                }
                                if i > 0 && theme::icon_button(ui, ic::UP, tr("Lên", "Up")).clicked() {
                                    act = Some(PipeAction::Up(i));
                                }
                            });
                        });
                    });
                    if resp.response.clicked() && act.is_none() {
                        act = Some(PipeAction::Select(i));
                    }
                    ui.add_space(4.0);
                }
                if n == 0 {
                    theme::soft_card(p.subtle).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(theme::muted(tr("Chưa có quy tắc. Bấm “＋ Thêm” hoặc chọn một mẫu trong Bộ mẫu.", "No rules yet. Use “＋ Add” or pick a preset.")));
                    });
                }
                match act {
                    Some(PipeAction::Select(i)) => self.adv.selected = Some(i),
                    Some(PipeAction::Up(i)) => {
                        self.adv.rules.swap(i, i - 1);
                        self.adv.selected = Some(i - 1);
                    }
                    Some(PipeAction::Down(i)) => {
                        self.adv.rules.swap(i, i + 1);
                        self.adv.selected = Some(i + 1);
                    }
                    Some(PipeAction::Delete(i)) => {
                        self.adv.rules.remove(i);
                        self.adv.selected = if self.adv.rules.is_empty() { None } else { Some(i.min(self.adv.rules.len() - 1)) };
                    }
                    Some(PipeAction::Duplicate(i)) => self.adv.duplicate(i),
                    None => {}
                }
                ui.add_space(8.0);
                if let Some(i) = self.adv.selected.filter(|i| *i < self.adv.rules.len()) {
                    theme::card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let r = &mut self.adv.rules[i];
                        ui.horizontal(|ui| {
                            theme::h2(ui, &format!("{} {}", tr("Bước", "Step"), i + 1));
                            theme::badge(ui, if crate::i18n::is_en() { r.kind.label_en() } else { r.kind.label_vi() }, Tone::Accent);
                        });
                        ui.add(egui::TextEdit::singleline(&mut r.label).hint_text(tr("Tên bước (tuỳ chọn)", "Step name (optional)")).desired_width(f32::INFINITY));
                        rule_edit::rule_editor(ui, &format!("adv-{}", r.id), &mut r.kind);
                        ui.add_space(6.0);
                        egui::CollapsingHeader::new(theme::semi(tr("Điều kiện áp dụng", "Apply only when"))).id_salt(format!("cond-{}", r.id)).default_open(!r.condition.is_always()).show(ui, |ui| {
                            rule_edit::condition_editor(ui, &format!("cond-{}", r.id), &mut r.condition);
                        });
                    });
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add(theme::secondary(tr("Lưu thành mẫu…", "Save as preset…"))).clicked() {
                        self.dialog = Some(Dialog::SavePreset { name: String::new(), category: Default::default(), description: String::new() });
                    }
                    if ui.add(theme::secondary(tr("Mở Bộ mẫu", "Browse presets"))).clicked() {
                        self.go(crate::app::Screen::Presets);
                    }
                });
            });
        });
        egui::CentralPanel::default().frame(central_frame()).show(ctx, |ui| {
            self.screen_header(ui, tr("Quy tắc nâng cao", "Advanced rules"), tr("Kết hợp nhiều bước, đặt điều kiện, và xem từng bước đã làm gì với từng file.", "Chain steps, add conditions and trace what each step did."));
            if !self.has_files() {
                self.empty_state(ui);
                return;
            }
            if let Some(e) = &self.preview.rule_error {
                theme::soft_card(Tone::Err.colors().0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(format!("{} {}: {}", tr("Bước", "Step"), e.rule_index + 1, trs(e.vi.clone(), e.en.clone()))).color(Tone::Err.colors().1));
                });
                ui.add_space(6.0);
            }
            let trace_h = 210.0;
            let table_h = (ui.available_height() - trace_h - 12.0).max(160.0);
            theme::card().inner_margin(Margin::same(6)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height(table_h);
                self.file_table(ui, "adv_table", true);
            });
            ui.add_space(8.0);
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(trace_h - 40.0);
                self.trace_panel(ui);
            });
        });
    }

    fn trace_panel(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        let Some(id) = self.selected_file else {
            theme::h2(ui, tr("Truy vết từng bước", "Step trace"));
            ui.label(theme::muted(tr("Chọn một file trong bảng để xem từng quy tắc đã biến đổi tên như thế nào.", "Select a file to see how each rule changed its name.")));
            return;
        };
        let Some(i) = self.ws.files.iter().position(|f| f.id == id) else { return };
        let fname = self.ws.files[i].name();
        let row = self.preview_row(i).cloned();
        ui.horizontal(|ui| {
            theme::h2(ui, tr("Truy vết", "Trace"));
            ui.label(RichText::new(&fname).family(egui::FontFamily::Monospace).color(p.text2));
            if let Some(r) = &row {
                let (tone, l) = crate::app::status_badge(r.status);
                theme::badge(ui, l, tone);
            }
        });
        let Some(r) = row else {
            ui.label(theme::muted(tr("Đang tính…", "Computing…")));
            return;
        };
        egui::ScrollArea::vertical().id_salt("trace").max_height(150.0).show(ui, |ui| {
            for s in &r.steps {
                ui.horizontal(|ui| {
                    let (bg, fg) = if s.applied { Tone::Accent.colors() } else { Tone::Neutral.colors() };
                    theme::soft_card(bg).inner_margin(Margin::symmetric(8, 2)).show(ui, |ui| ui.label(RichText::new((s.rule_index + 1).to_string()).family(theme::sb()).color(fg)));
                    ui.label(theme::semi(trs(s.title_vi.clone(), s.title_en.clone())).size(13.0));
                    if s.applied {
                        ui.label(RichText::new(&s.before).family(egui::FontFamily::Monospace).color(p.text3));
                        ui.label(theme::icon(ic::RIGHT, 9.0, p.text3));
                        ui.label(RichText::new(&s.after).family(egui::FontFamily::Monospace).color(p.accent_dark));
                    } else {
                        ui.label(theme::muted(s.note.clone().unwrap_or_else(|| tr("không áp dụng", "not applied").into())));
                    }
                });
                for t in &s.tokens {
                    ui.horizontal(|ui| {
                        ui.add_space(36.0);
                        ui.label(RichText::new(&t.token).family(egui::FontFamily::Monospace).size(12.0).color(p.text2));
                        ui.label(RichText::new("=").color(p.text3));
                        match &t.value {
                            Some(v) => ui.label(RichText::new(v).family(egui::FontFamily::Monospace).size(12.0).color(Tone::Ok.colors().1)),
                            None => ui.label(RichText::new(tr("(thiếu)", "(missing)")).size(12.0).color(Tone::Err.colors().1)),
                        };
                        if let Some(u) = &t.used {
                            ui.label(theme::muted(format!("← {u}")));
                        }
                        if let Some(n) = &t.note {
                            ui.label(theme::muted(n.clone()));
                        }
                    });
                }
            }
            if !r.vi.is_empty() {
                let tone = match r.status {
                    srs_core::preview::Status::Error => Tone::Err,
                    srs_core::preview::Status::Warning => Tone::Warn,
                    _ => Tone::Neutral,
                };
                ui.label(RichText::new(format!("{} {}", r.code, trs(r.vi.clone(), r.en.clone()))).color(tone.colors().1));
            }
            if r.via_temp {
                ui.label(RichText::new(tr("Sẽ đổi qua tên tạm để tránh ghi đè (đổi chéo / vòng / chỉ khác hoa-thường).", "Will use a temporary name to avoid overwriting (swap / cycle / case-only).")).color(Tone::Temp.colors().1));
            }
        });
    }
}
