//! Screen 07 — Preset library: built-in and personal presets, import/export.

use super::rule_edit;
use crate::app::{central_frame, side_frame, App, Dialog, Screen};
use crate::i18n::{tr, trs};
use crate::theme::{self, ic, pal, Tone};
use eframe::egui::{self, vec2, CornerRadius, Margin, RichText, Sense, Stroke};
use srs_core::preset::{self, Category, Preset};
use srs_core::workspace::Mode;

fn cat_tile(c: Category) -> usize {
    match c {
        Category::Image => 2,
        Category::Audio => 5,
        Category::Video => 4,
        Category::Document => 6,
        Category::Excel => 3,
        Category::Folder => 1,
    }
}

fn cat_icon(c: Category) -> char {
    match c {
        Category::Image => ic::PHOTO,
        Category::Audio => ic::MUSIC,
        Category::Video => ic::VIDEO,
        Category::Document => ic::DOC,
        Category::Excel => ic::GRID,
        Category::Folder => ic::FOLDER,
    }
}

impl App {
    pub fn ui_presets(&mut self, ctx: &egui::Context) {
        let p = pal();
        let all = self.all_presets();
        let selected = self.presets.selected.clone().and_then(|id| all.iter().find(|x| x.id == id).cloned());
        egui::SidePanel::right("preset_detail").exact_width(380.0).resizable(false).frame(side_frame()).show(ctx, |ui| {
            theme::side_scroll(ui, |ui| match &selected {
                None => {
                    theme::h2(ui, tr("Chi tiết mẫu", "Preset details"));
                    ui.label(theme::muted(tr("Chọn một mẫu để xem quy tắc bên trong.", "Pick a preset to see its rules.")));
                }
                Some(pr) => self.preset_detail(ui, pr),
            });
        });
        egui::CentralPanel::default().frame(central_frame()).show(ctx, |ui| {
            ui.horizontal(|ui| {
                theme::h1(ui, tr("Bộ mẫu", "Presets"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(theme::icon_text(ic::IMPORT, tr("Nhập JSON", "Import JSON"))).clicked() {
                        self.import_presets();
                    }
                    if ui.add(theme::primary_icon(ic::ADD, tr("Lưu quy tắc hiện tại", "Save current rules"))).clicked() {
                        self.dialog = Some(Dialog::SavePreset { name: String::new(), category: Category::Folder, description: String::new() });
                    }
                });
            });
            ui.label(RichText::new(tr("Bắt đầu nhanh với mẫu có sẵn, hoặc lưu quy tắc của bạn để dùng lại.", "Start from a ready-made preset or save your own rules.")).size(13.5).color(p.text2));
            ui.add_space(10.0);
            #[derive(Clone, Copy)]
            enum Show {
                All,
                Favourites,
                Only(Category),
            }
            let mut show = vec![(Show::All, tr("Tất cả", "All")), (Show::Favourites, tr("★ Yêu thích", "★ Favourites"))];
            show.extend(Category::ALL.map(|c| (Show::Only(c), if crate::i18n::is_en() { c.label_en() } else { c.label_vi() })));
            let (category, only_fav) = (self.presets.category, self.presets.only_fav);
            let on = |s| match s {
                Show::All => category.is_none() && !only_fav,
                Show::Favourites => only_fav,
                Show::Only(c) => category == Some(c),
            };
            match theme::choices(ui, 110.0, &show, on) {
                Some(Show::All) => (self.presets.category, self.presets.only_fav) = (None, false),
                Some(Show::Favourites) => self.presets.only_fav = !only_fav,
                Some(Show::Only(c)) => self.presets.category = if category == Some(c) { None } else { Some(c) },
                None => {}
            }
            ui.add_space(4.0);
            ui.add(theme::input_sized(&mut self.presets.search, tr("Tìm mẫu…", "Search presets…"), 200.0));
            for e in &self.presets.errors {
                ui.label(RichText::new(e).size(12.0).color(Tone::Err.colors().1));
            }
            ui.add_space(10.0);
            let q = srs_core::names::fold(self.presets.search.trim());
            let list: Vec<Preset> = all
                .into_iter()
                .filter(|x| self.presets.category.map(|c| x.category == c).unwrap_or(true))
                .filter(|x| !self.presets.only_fav || x.favorite)
                .filter(|x| q.is_empty() || srs_core::names::fold(&x.name).contains(&q) || srs_core::names::fold(&x.description).contains(&q))
                .collect();
            theme::main_scroll(ui, |ui| {
                let w = ui.available_width();
                let cols = ((w + 12.0) / 272.0).floor().max(1.0) as usize;
                let cw = (w - 12.0 * (cols as f32 - 1.0)) / cols as f32;
                for chunk in list.chunks(cols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        for pr in chunk {
                            self.preset_card(ui, pr, cw);
                        }
                    });
                    ui.add_space(12.0);
                }
                if list.is_empty() {
                    ui.label(theme::muted(tr("Không có mẫu nào khớp.", "No preset matches.")));
                }
            });
        });
    }

    fn preset_card(&mut self, ui: &mut egui::Ui, pr: &Preset, w: f32) {
        let p = pal();
        let sel = self.presets.selected.as_deref() == Some(&pr.id);
        let resp = theme::click_card(ui, egui::Frame::new()
            .fill(p.surface)
            .stroke(Stroke::new(if sel { 2.0_f32 } else { 1.0 }, if sel { p.accent } else { p.border }))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(if sel { 13 } else { 14 })) // a frame grows with its stroke
            , |ui| {
                ui.set_width(w - 30.0);
                ui.set_height(128.0);
                ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    let (bg, fg) = theme::tile(cat_tile(pr.category));
                    let (r, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
                    ui.painter().rect_filled(r, CornerRadius::same(10), bg);
                    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, cat_icon(pr.category).to_string(), egui::FontId::new(15.0, theme::icons()), fg);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.add(egui::Label::new(theme::semi(&pr.name).size(14.0)).truncate());
                        ui.horizontal(|ui| {
                            theme::badge(ui, if crate::i18n::is_en() { pr.category.label_en() } else { pr.category.label_vi() }, Tone::Neutral);
                            if !pr.builtin {
                                theme::badge(ui, tr("của tôi", "mine"), Tone::Accent);
                            }
                        });
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        let star = if pr.favorite { ic::STAR_FILL } else { ic::STAR };
                        let col = if pr.favorite { egui::Color32::from_rgb(0xF5, 0xA5, 0x24) } else { p.text3 };
                        if ui.add(egui::Button::new(theme::icon(star, 14.0, col)).frame(false)).on_hover_text(tr("Yêu thích", "Favourite")).clicked() {
                            if pr.favorite {
                                self.s.favorites.retain(|x| x != &pr.id);
                            } else {
                                self.s.favorites.push(pr.id.clone());
                            }
                        }
                    });
                });
                ui.add_space(4.0);
                ui.add(egui::Label::new(RichText::new(&pr.description).size(12.5).color(p.text2)).wrap());
                ui.add(egui::Label::new(RichText::new(pr.summary()).family(egui::FontFamily::Monospace).size(11.5).color(p.accent_dark)).truncate());
                });
            });
        let r = resp.response;
        if r.clicked() {
            self.presets.selected = Some(pr.id.clone());
        }
        if r.double_clicked() {
            self.use_preset(pr);
        }
    }

    fn preset_detail(&mut self, ui: &mut egui::Ui, pr: &Preset) {
        let p = pal();
        theme::h2(ui, &pr.name);
        ui.add(egui::Label::new(RichText::new(&pr.description).size(13.0).color(p.text2)).wrap());
        ui.add_space(8.0);
        let req = pr.requires();
        if !req.is_empty() {
            ui.label(theme::semi(tr("Cần có", "Requires")).size(12.5).color(p.text2));
            ui.horizontal_wrapped(|ui| {
                for k in req {
                    theme::badge(ui, &k, Tone::Temp);
                }
            });
            ui.add_space(6.0);
        }
        ui.label(theme::semi(tr("Các bước", "Steps")).size(12.5).color(p.text2));
        for (i, r) in pr.rules.iter().enumerate() {
            theme::soft_card(p.subtle).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(theme::semi(format!("{}. {}", i + 1, if crate::i18n::is_en() { r.title_en() } else { r.title_vi() })).size(13.0));
                ui.add(egui::Label::new(RichText::new(rule_edit::summary(&r.kind)).family(egui::FontFamily::Monospace).size(12.0).color(p.accent_dark)).wrap());
                if !r.condition.is_always() {
                    let kinds: Vec<&str> = r.condition.kinds.iter().map(|k| if crate::i18n::is_en() { k.label_en() } else { k.label_vi() }).collect();
                    ui.label(theme::muted(format!("{} {}", tr("Chỉ áp dụng:", "Only for:"), kinds.join(", "))));
                }
            });
        }
        ui.add_space(10.0);
        if theme::wide(ui, true, theme::primary_icon(ic::PLAY, tr("Dùng mẫu này", "Use this preset"))).clicked() {
            self.use_preset(pr);
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.add(theme::icon_text(ic::COPY, tr("Nhân bản", "Duplicate"))).clicked() {
                let mut c = pr.clone();
                c.id = preset::new_id();
                c.name = format!("{} ({})", pr.name, tr("bản sao", "copy"));
                c.builtin = false;
                match preset::save_user(&preset::presets_dir(), &c) {
                    Ok(()) => {
                        self.reload_presets();
                        self.presets.selected = Some(c.id);
                    }
                    Err(e) => self.toast(e, Tone::Err),
                }
            }
            if ui.add(theme::icon_text(ic::EXPORT, tr("Xuất JSON", "Export JSON"))).clicked() {
                if let Some(path) = self.file_dialog().add_filter("JSON", &["json"]).set_file_name(format!("{}.json", pr.id)).save_file() {
                    self.export_preset_to(pr, &path);
                }
            }
        });
        if !pr.builtin {
            ui.add_space(4.0);
            if ui.add(theme::danger(tr("Xoá mẫu", "Delete preset"))).clicked() {
                self.dialog = Some(crate::app::Dialog::DeletePreset { id: pr.id.clone(), name: pr.name.clone() });
            }
        }
    }

    /// Deletes a user preset (after the user confirmed) and forgets it as a favourite.
    pub fn delete_preset(&mut self, id: &str) {
        match preset::delete_user(&preset::presets_dir(), id) {
            Ok(()) => {
                self.s.favorites.retain(|x| x != id);
                self.reload_presets();
                if self.presets.selected.as_deref() == Some(id) {
                    self.presets.selected = None;
                }
                self.toast(tr("Đã xoá mẫu", "Preset deleted"), Tone::Ok);
            }
            Err(e) => self.toast(e, Tone::Err),
        }
    }

    pub fn use_preset(&mut self, pr: &Preset) {
        self.adv.rules = pr.rules.clone();
        self.adv.selected = Some(0);
        self.adv.next_id = pr.rules.iter().map(|r| r.id).max().unwrap_or(0);
        self.ws.mode = Mode::Advanced;
        self.go(Screen::Advanced);
        self.toast(trs(format!("Đã nạp mẫu “{}”", pr.name), format!("Loaded preset “{}”", pr.name)), Tone::Ok);
    }

    pub fn export_preset_to(&mut self, pr: &Preset, path: &std::path::Path) {
        match std::fs::write(path, preset::export_json(std::slice::from_ref(pr))) {
            Ok(()) => self.toast(tr("Đã xuất mẫu", "Preset exported"), Tone::Ok),
            Err(e) => self.toast(e.to_string(), Tone::Err),
        }
    }

    fn import_presets(&mut self) {
        let Some(path) = self.file_dialog().add_filter("JSON", &["json"]).pick_file() else { return };
        self.import_presets_from(&path);
    }

    pub fn import_presets_from(&mut self, path: &std::path::Path) {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) => {
                self.toast(e.to_string(), Tone::Err);
                return;
            }
        };
        match preset::import_json(&text) {
            Ok(list) => {
                let n = list.len();
                let mut errs = Vec::new();
                for mut pr in list {
                    if self.presets.user.iter().any(|u| u.id == pr.id) {
                        pr.id = preset::new_id();
                    }
                    if let Err(e) = preset::save_user(&preset::presets_dir(), &pr) {
                        errs.push(e);
                    }
                }
                self.reload_presets();
                if errs.is_empty() {
                    self.toast(trs(format!("Đã nhập {n} mẫu", ), format!("Imported {n} presets")), Tone::Ok);
                } else {
                    self.dialog = Some(Dialog::Message { title: tr("Nhập mẫu có lỗi", "Import errors").into(), body: errs.join("\n") });
                }
            }
            Err(e) => self.dialog = Some(Dialog::Message { title: tr("Không nhập được", "Could not import").into(), body: e }),
        }
    }
}
