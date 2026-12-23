//! Modal dialogs: progress (10), result (11), undo/resume confirmation (12),
//! plus small messages.

use crate::app::{App, Dialog, ResultInfo, Screen};
use crate::i18n::{num, tr, trs};
use crate::theme::{self, ic, pal, Tone};
use eframe::egui::{self, vec2, Margin, RichText};
use srs_core::history;
use srs_core::journal::RunKind;
use srs_core::preset::{self, Category, Preset, SCHEMA_VERSION};
use std::sync::atomic::Ordering;

fn modal(ctx: &egui::Context, id: &str, width: f32, add: impl FnOnce(&mut egui::Ui)) -> bool {
    let p = pal();
    let frame = egui::Frame::new()
        .fill(p.surface)
        .stroke(egui::Stroke::new(1.0_f32, p.border))
        .corner_radius(egui::CornerRadius::same(20))
        .inner_margin(Margin::same(24))
        .shadow(egui::Shadow { offset: [0, 16], blur: 48, spread: 0, color: egui::Color32::from_black_alpha(60) });
    let r = egui::Modal::new(egui::Id::new(id)).frame(frame).backdrop_color(egui::Color32::from_rgba_unmultiplied(20, 22, 50, 110)).show(ctx, |ui| {
        ui.set_width(width);
        add(ui);
    });
    r.should_close()
}

fn progress(ui: &mut egui::Ui, part: f32) {
    let p = pal();
    ui.scope(|ui| {
        ui.visuals_mut().extreme_bg_color = p.accent_soft; // the track
        ui.add(egui::ProgressBar::new(part).desired_height(10.0).fill(p.accent).corner_radius(egui::CornerRadius::same(5)));
    });
}

fn kind_title(k: RunKind) -> &'static str {
    match k {
        RunKind::Rename => tr("Đang đổi tên", "Renaming"),
        RunKind::Undo => tr("Đang hoàn tác", "Undoing"),
        RunKind::Resume => tr("Đang tiếp tục", "Resuming"),
    }
}

impl App {
    pub fn dialogs(&mut self, ctx: &egui::Context) {
        let p = pal();
        if let Some(e) = &self.exec {
            let prog = e.progress.clone();
            let cancel = e.cancel.clone();
            let kind = e.kind;
            let elapsed = e.started.elapsed().as_secs();
            let total = e.total;
            modal(ctx, "exec", 460.0, |ui| {
                ui.horizontal(|ui| {
                    let (bg, fg) = theme::tile(4);
                    theme::icon_tile(ui, bg, fg, ic::PLAY, 38.0);
                    ui.vertical(|ui| {
                        theme::h2(ui, kind_title(kind));
                        ui.label(theme::muted(tr("Mỗi bước được ghi nhật ký trước khi làm. Đừng tắt máy.", "Every step is journaled first. Please keep the PC on.")));
                    });
                });
                ui.add_space(14.0);
                let (done, all, cur, temp, failed) = match &prog {
                    Some(p) => (p.items_done, p.items_total.max(1), p.current.clone(), p.via_temp, p.failed),
                    None => (0, total.max(1), tr("Đang kiểm tra lại ổ đĩa…", "Re-checking the disk…").to_string(), 0, 0),
                };
                let frac = done as f32 / all as f32;
                progress(ui, frac);
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(theme::semi(format!("{} / {}", num(done), num(all))));
                    ui.label(theme::muted(format!("· {elapsed}s")));
                    if temp > 0 {
                        theme::badge(ui, &format!("{} {}", num(temp), tr("qua tên tạm", "via temp")), Tone::Temp);
                    }
                    if failed > 0 {
                        theme::badge(ui, &format!("{} {}", num(failed), tr("lỗi", "failed")), Tone::Err);
                    }
                });
                ui.add(egui::Label::new(RichText::new(cur).family(egui::FontFamily::Monospace).size(12.0).color(p.text3)).truncate());
                ui.add_space(14.0);
                let stopping = cancel.load(Ordering::Relaxed);
                ui.horizontal(|ui| {
                    if ui.add_enabled(!stopping, theme::secondary(tr("Dừng sau mục hiện tại", "Stop after the current item"))).clicked() {
                        cancel.store(true, Ordering::Relaxed);
                    }
                    if stopping {
                        ui.add(egui::Spinner::new());
                        ui.label(theme::muted(tr("Đang dừng an toàn…", "Stopping safely…")));
                    }
                });
            });
            return;
        }
        if let Some(j) = &self.update.job {
            let stopping = j.cancel.load(Ordering::Relaxed);
            modal(ctx, "update", 460.0, |ui| {
                ui.horizontal(|ui| {
                    let (bg, fg) = theme::tile(1);
                    theme::icon_tile(ui, bg, fg, ic::DOWNLOAD, 38.0);
                    ui.vertical(|ui| {
                        theme::h2(ui, &trs(format!("Đang cập nhật lên {}", j.version), format!("Updating to {}", j.version)));
                        ui.label(theme::muted(tr("Ứng dụng sẽ đóng rồi tự mở lại khi xong.", "The app closes and opens again when done.")));
                    });
                });
                ui.add_space(14.0);
                let frac = j.total.filter(|t| *t > 0).map_or(0.0, |t| j.done as f32 / t as f32);
                progress(ui, frac);
                ui.add_space(6.0);
                let mb = |n: u64| format!("{:.1}", n as f64 / 1e6);
                ui.label(theme::muted(match j.total {
                    Some(t) if j.done >= t => tr("Đã kiểm tra mã SHA-256, đang cài…", "SHA-256 checked, installing…").to_string(),
                    Some(t) => format!("{} / {} MB", mb(j.done), mb(t)),
                    None => tr("Đang kết nối…", "Connecting…").to_string(),
                }));
                ui.add_space(14.0);
                if ui.add_enabled(!stopping, theme::secondary(tr("Huỷ", "Cancel"))).clicked() {
                    j.cancel.store(true, Ordering::Relaxed);
                }
            });
            return;
        }
        let Some(d) = self.dialog.take() else { return };
        let mut keep = true;
        let mut next: Option<Dialog> = None;
        match d {
            Dialog::Message { title, body } => {
                let closed = modal(ctx, "msg", 440.0, |ui| {
                    theme::h2(ui, &title);
                    ui.add_space(6.0);
                    ui.add(egui::Label::new(RichText::new(&body).color(p.text2)).wrap());
                    ui.add_space(14.0);
                    if ui.add(theme::primary(tr("Đóng", "Close"))).clicked() {
                        keep = false;
                    }
                });
                if closed {
                    keep = false;
                }
                if keep {
                    self.dialog = Some(Dialog::Message { title, body });
                }
            }
            Dialog::Skipped { items, truncated } => {
                let closed = modal(ctx, "skipped", 560.0, |ui| {
                    theme::h2(ui, tr("Một số mục không được thêm", "Some items were not added"));
                    if truncated {
                        ui.label(RichText::new(tr("Đã đạt số mục tối đa trong Cài đặt — phần còn lại chưa được quét.", "The item limit from Settings was reached — the rest was not scanned.")).color(Tone::Warn.colors().1));
                    }
                    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                        for (pth, why) in &items {
                            ui.label(RichText::new(format!("{} — {why}", pth.display())).size(12.5).color(p.text2));
                        }
                    });
                    ui.add_space(12.0);
                    if ui.add(theme::primary(tr("Đã hiểu", "OK"))).clicked() {
                        keep = false;
                    }
                });
                if closed {
                    keep = false;
                }
                if keep {
                    self.dialog = Some(Dialog::Skipped { items, truncated });
                }
            }
            Dialog::Incoming => {
                let n = num(self.incoming.paths.len());
                let mut answer = None;
                let closed = modal(ctx, "incoming", 460.0, |ui| {
                    theme::h2(ui, &trs(format!("Thêm {n} mục từ Explorer?"), format!("Add {n} items from Explorer?")));
                    ui.label(RichText::new(tr("Cửa sổ này đang có danh sách khác. Các quy tắc hiện tại sẽ áp dụng cho cả file mới.", "This window already holds a list. The current rules will apply to the new files too.")).color(p.text2));
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if ui.add(theme::primary(tr("Thêm vào danh sách", "Add to the list"))).clicked() {
                            answer = Some((true, false));
                        }
                        if ui.add(theme::secondary(tr("Thay danh sách cũ", "Replace the list"))).clicked() {
                            answer = Some((true, true));
                        }
                        if ui.add(theme::secondary(tr("Bỏ qua", "Ignore"))).clicked() {
                            answer = Some((false, false));
                        }
                    });
                });
                match answer.or(closed.then_some((false, false))) {
                    Some((add, replace)) => {
                        if replace {
                            self.clear_files(true);
                        }
                        self.answer_incoming(add);
                    }
                    None => self.dialog = Some(Dialog::Incoming),
                }
            }
            Dialog::ClearAll => {
                let mut clear = false;
                let closed = modal(ctx, "clear", 420.0, |ui| {
                    theme::h2(ui, tr("Xoá danh sách?", "Clear the list?"));
                    ui.label(RichText::new(tr("Chỉ xoá khỏi workspace — không file nào trên ổ đĩa bị ảnh hưởng.", "Only clears the workspace — no file on disk is touched.")).color(p.text2));
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if ui.add(theme::danger(tr("Xoá danh sách", "Clear list"))).clicked() {
                            clear = true;
                        }
                        if ui.add(theme::secondary(tr("Huỷ", "Cancel"))).clicked() {
                            keep = false;
                        }
                    });
                });
                if clear {
                    self.clear_files(true);
                    keep = false;
                }
                if closed {
                    keep = false;
                }
                if keep {
                    self.dialog = Some(Dialog::ClearAll);
                }
            }
            Dialog::ConfirmUpdate => {
                let (mut update, mut save) = (false, false);
                let closed = modal(ctx, "askupdate", 480.0, |ui| {
                    theme::h2(ui, tr("Cập nhật và mở lại?", "Update and restart?"));
                    ui.label(RichText::new(tr("Ứng dụng sẽ đóng rồi tự mở lại, nên danh sách file và quy tắc chưa lưu sẽ mất. Không file nào trên ổ đĩa bị ảnh hưởng.", "The app closes and opens again, so an unsaved file list and unsaved rules are lost. No file on disk is touched.")).color(p.text2));
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        update = ui.add(theme::primary(tr("Cập nhật", "Update"))).clicked();
                        save = ui.add(theme::secondary(tr("Lưu workspace trước", "Save the workspace first"))).clicked();
                        keep = !ui.add(theme::secondary(tr("Để sau", "Later"))).clicked();
                    });
                });
                if update {
                    self.start_update();
                } else if save {
                    self.save_workspace(false);
                }
                if keep && !update && !closed && self.dialog.is_none() {
                    self.dialog = Some(Dialog::ConfirmUpdate);
                }
            }
            Dialog::UpdateFailed(error) => {
                let closed = modal(ctx, "updatefailed", 460.0, |ui| {
                    theme::h2(ui, tr("Chưa cập nhật được", "Could not update"));
                    ui.add(egui::Label::new(RichText::new(&error).color(p.text2)).wrap());
                    ui.label(theme::muted(tr("Phiên bản đang dùng vẫn giữ nguyên.", "The version you have is unchanged.")));
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if ui.add(theme::primary(tr("Mở trang tải về", "Open the download page"))).clicked() {
                            crate::app::open_folder(std::path::Path::new(crate::update::PAGE));
                            keep = false;
                        }
                        if ui.add(theme::secondary(tr("Đóng", "Close"))).clicked() {
                            keep = false;
                        }
                    });
                });
                if keep && !closed {
                    self.dialog = Some(Dialog::UpdateFailed(error));
                }
            }
            Dialog::DeletePreset { id, name } => {
                let mut delete = false;
                let closed = modal(ctx, "delpreset", 420.0, |ui| {
                    theme::h2(ui, tr("Xoá mẫu?", "Delete preset?"));
                    ui.label(RichText::new(trs(format!("Mẫu “{name}” sẽ bị xoá khỏi Bộ mẫu. Không file nào trên ổ đĩa bị đổi tên hay xoá."), format!("“{name}” will be removed from your presets. No file on disk is renamed or deleted."))).color(p.text2));
                    ui.label(theme::muted(tr("Mẹo: bấm “Xuất JSON” trước nếu muốn giữ một bản.", "Tip: use “Export JSON” first to keep a copy.")));
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if ui.add(theme::danger(tr("Xoá mẫu", "Delete preset"))).clicked() {
                            delete = true;
                        }
                        if ui.add(theme::secondary(tr("Huỷ", "Cancel"))).clicked() {
                            keep = false;
                        }
                    });
                });
                if delete {
                    self.delete_preset(&id);
                    keep = false;
                }
                if closed {
                    keep = false;
                }
                if keep {
                    self.dialog = Some(Dialog::DeletePreset { id, name });
                }
            }
            Dialog::SavePreset { mut name, mut category, mut description } => {
                let mut save = false;
                let closed = modal(ctx, "savepreset", 460.0, |ui| {
                    theme::h2(ui, tr("Lưu quy tắc thành mẫu", "Save rules as a preset"));
                    ui.label(theme::muted(trs(format!("Từ: {}", self.mode_label()), format!("From: {}", self.mode_label()))));
                    ui.add_space(8.0);
                    ui.label(theme::semi(tr("Tên mẫu", "Name")).size(12.5));
                    ui.add(theme::input(&mut name, ""));
                    ui.label(theme::semi(tr("Nhóm", "Category")).size(12.5));
                    let groups = Category::ALL.map(|c| (c, if crate::i18n::is_en() { c.label_en() } else { c.label_vi() }));
                    if let Some(c) = theme::choices(ui, theme::CHOICE_MAX, &groups, |c| c == category) {
                        category = c;
                    }
                    ui.label(theme::semi(tr("Mô tả", "Description")).size(12.5));
                    ui.add(theme::input_area(&mut description, 2));
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.add_enabled(!name.trim().is_empty(), theme::primary(tr("Lưu mẫu", "Save preset"))).clicked() {
                            save = true;
                        }
                        if ui.add(theme::secondary(tr("Huỷ", "Cancel"))).clicked() {
                            keep = false;
                        }
                    });
                });
                if save {
                    let pr = Preset { schema_version: SCHEMA_VERSION, id: preset::new_id(), name: name.trim().to_string(), category, description: description.clone(), favorite: false, builtin: false, rules: self.active_rules() };
                    match preset::save_user(&preset::presets_dir(), &pr) {
                        Ok(()) => {
                            self.reload_presets();
                            self.presets.selected = Some(pr.id.clone());
                            self.toast(tr("Đã lưu mẫu", "Preset saved"), Tone::Ok);
                            keep = false;
                        }
                        Err(e) => {
                            self.toast(e, Tone::Err);
                        }
                    }
                }
                if closed {
                    keep = false;
                }
                if keep {
                    self.dialog = Some(Dialog::SavePreset { name, category, description });
                }
            }
            Dialog::Confirm { mut prepared, resume, run_id } => {
                let mut go = false;
                let pr = prepared.as_ref();
                let n = pr.map(|x| x.restorable.len()).unwrap_or(0);
                let blocked = pr.map(|x| x.blocked.clone()).unwrap_or_default();
                let closed = modal(ctx, "confirm", 520.0, |ui| {
                    ui.horizontal(|ui| {
                        let (bg, fg) = theme::tile(5);
                        theme::icon_tile(ui, bg, fg, if resume { ic::PLAY } else { ic::UNDO }, 38.0);
                        ui.vertical(|ui| {
                            theme::h2(ui, if resume { tr("Tiếp tục lần chạy?", "Resume this run?") } else { tr("Hoàn tác lần chạy?", "Undo this run?") });
                            ui.label(theme::muted(&run_id));
                        });
                    });
                    ui.add_space(10.0);
                    ui.horizontal_wrapped(|ui| {
                        theme::stat(ui, &num(n), if resume { tr("sẽ được đổi tiếp", "will be renamed") } else { tr("sẽ trở về tên cũ", "will get their old name") }, Tone::Ok, 170.0);
                        theme::stat(ui, &num(blocked.len()), tr("giữ nguyên (đã thay đổi)", "kept (changed since)"), if blocked.is_empty() { Tone::Neutral } else { Tone::Warn }, 170.0);
                    });
                    if let Some(x) = pr {
                        for (n, vi, en) in [
                            (x.request.plan.new_folders().len(), "Sẽ tạo {} thư mục", "{} folders will be created"),
                            (x.request.plan.removed_folders().len(), "Sẽ xoá {} thư mục do lần chạy đó tạo ra, nếu không còn chứa gì", "{} folders created by that run will be removed, if nothing is left in them"),
                        ] {
                            if n > 0 {
                                ui.label(RichText::new(tr(vi, en).replace("{}", &num(n))).size(12.5).color(p.text2));
                            }
                        }
                    }
                    if !blocked.is_empty() {
                        ui.add_space(6.0);
                        egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                            for b in &blocked {
                                ui.label(RichText::new(format!("{} — {}", b.name, trs(b.vi.clone(), b.en.clone()))).size(12.5).color(Tone::Warn.colors().1));
                            }
                        });
                    }
                    ui.add_space(6.0);
                    ui.label(theme::muted(tr("Chỉ những file vẫn đúng là file của lần chạy đó (cùng định danh) mới được đổi. Lần này cũng được ghi nhật ký.", "Only files that are still the very same files are touched. This is journaled too.")));
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        let l = if resume { trs(format!("Tiếp tục {} mục", num(n)), format!("Resume {} items", num(n))) } else { trs(format!("Hoàn tác {} mục", num(n)), format!("Undo {} items", num(n))) };
                        if ui.add_enabled(n > 0, theme::primary(&l)).clicked() {
                            go = true;
                        }
                        if ui.add(theme::secondary(tr("Huỷ", "Cancel"))).clicked() {
                            keep = false;
                        }
                    });
                });
                if go {
                    if let Some(x) = prepared.take() {
                        self.start_prepared(x);
                    }
                    keep = false;
                }
                if closed {
                    keep = false;
                }
                if keep {
                    self.dialog = Some(Dialog::Confirm { prepared, resume, run_id });
                }
            }
            Dialog::Result(info) => {
                let mut action = 0;
                let closed = modal(ctx, "result", 560.0, |ui| self.result_body(ui, &info, &mut action));
                match action {
                    1 => {
                        keep = false;
                        if let Ok(rep) = &info.report {
                            match history::load_run(&rep.journal) {
                                Ok(run) => self.request_undo(run, false),
                                Err(e) => next = Some(Dialog::Message { title: tr("Không đọc được nhật ký", "Cannot read journal").into(), body: e.to_string() }),
                            }
                        }
                    }
                    2 => {
                        keep = false;
                        self.go(Screen::History);
                    }
                    3 => keep = false,
                    _ => {}
                }
                if closed {
                    keep = false;
                }
                if keep {
                    self.dialog = Some(Dialog::Result(info));
                } else if next.is_some() {
                    self.dialog = next.take();
                }
            }
        }
    }

    fn result_body(&self, ui: &mut egui::Ui, info: &ResultInfo, action: &mut u8) {
        let p = pal();
        match &info.report {
            Err(e) => {
                theme::h2(ui, tr("Không thể bắt đầu", "Could not start"));
                ui.label(RichText::new(e).color(Tone::Err.colors().1));
                ui.label(theme::muted(tr("Không file nào bị đổi.", "No file was changed.")));
                ui.add_space(12.0);
                if ui.add(theme::primary(tr("Đóng", "Close"))).clicked() {
                    *action = 3;
                }
            }
            Ok(rep) => {
                let ok = rep.failed.is_empty() && rep.stuck.is_empty() && rep.skipped.is_empty() && info.pre_skipped.is_empty() && !rep.cancelled && rep.aborted.is_none();
                ui.horizontal(|ui| {
                    let (bg, fg) = if ok { Tone::Ok.colors() } else { Tone::Warn.colors() };
                    theme::icon_tile(ui, bg, fg, if ok { ic::CHECK } else { ic::WARN }, 38.0);
                    ui.vertical(|ui| {
                        let title = match (info.kind, ok, rep.cancelled) {
                            (_, _, true) => tr("Đã dừng theo yêu cầu", "Stopped as requested"),
                            (RunKind::Undo, true, _) => tr("Hoàn tác xong", "Undo complete"),
                            (_, true, _) => tr("Đổi tên xong!", "All renamed!"),
                            _ => tr("Hoàn tất với một số mục cần xem lại", "Finished — some items need attention"),
                        };
                        theme::h2(ui, title);
                        ui.label(theme::muted(format!("{} · {:.1}s", rep.run_id, rep.elapsed_ms as f64 / 1000.0)));
                    });
                });
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    theme::stat(ui, &num(rep.done.len()), tr("đã xong", "done"), Tone::Ok, 130.0);
                    theme::stat(ui, &num(rep.via_temp), tr("qua tên tạm", "via temp"), Tone::Temp, 130.0);
                    theme::stat(ui, &num(rep.skipped.len() + info.pre_skipped.len()), tr("bỏ qua", "skipped"), Tone::Neutral, 130.0);
                    theme::stat(ui, &num(rep.failed.len()), tr("lỗi (đã hoàn lại)", "failed (rolled back)"), if rep.failed.is_empty() { Tone::Neutral } else { Tone::Err }, 130.0);
                });
                if !rep.created_dirs.is_empty() {
                    ui.label(theme::muted(trs(format!("Đã tạo {} thư mục.", num(rep.created_dirs.len())), format!("Created {} folders.", num(rep.created_dirs.len())))));
                }
                let mut lines: Vec<(Tone, String)> = Vec::new();
                for (n, vi, en) in &info.pre_skipped {
                    lines.push((Tone::Warn, format!("{n} — {}", trs(vi.clone(), en.clone()))));
                }
                for (id, vi, en) in rep.skipped.iter().chain(rep.failed.iter()) {
                    let n = info.names.get(id).map(|x| x.0.clone()).unwrap_or_else(|| id.to_string());
                    lines.push((Tone::Err, format!("{n} — {}", trs(vi.clone(), en.clone()))));
                }
                if let Some(e) = &rep.aborted {
                    lines.push((Tone::Err, trs(format!("Đã dừng vì không ghi được nhật ký ({e}). Mở Lịch sử để đối chiếu với ổ đĩa."), format!("Stopped because the journal could not be written ({e}). Open History to check the disk."))));
                }
                for d in &rep.kept_dirs {
                    lines.push((Tone::Warn, trs(format!("Giữ lại thư mục {} vì còn chứa file khác.", d.display()), format!("Kept the folder {} because it holds other files.", d.display()))));
                }
                if !rep.stuck.is_empty() {
                    lines.push((Tone::Err, trs(format!("{} mục không hoàn lại được — xem Lịch sử để khôi phục.", rep.stuck.len()), format!("{} items could not be rolled back — see History.", rep.stuck.len()))));
                }
                if !lines.is_empty() {
                    ui.add_space(8.0);
                    egui::ScrollArea::vertical().max_height(170.0).show(ui, |ui| {
                        for (t, l) in &lines {
                            ui.label(RichText::new(l).size(12.5).color(t.colors().1));
                        }
                    });
                    if info.kind != RunKind::Undo && (!rep.skipped.is_empty() || !rep.failed.is_empty() || !info.pre_skipped.is_empty()) {
                        ui.add_space(4.0);
                        ui.label(theme::muted(tr(
                            "Các file trên đã được đọc lại từ ổ đĩa. Khi sẵn sàng (ví dụ đã đóng Word/Excel), mở “Kiểm tra & thực hiện” để xem lại và đổi tiếp.",
                            "These files were re-read from disk. When ready (e.g. after closing Word/Excel), open “Review & rename” to check them again and continue.",
                        )));
                    }
                }
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if ui.add(theme::primary(tr("Xong", "Done"))).clicked() {
                        *action = 3;
                    }
                    if info.kind != RunKind::Undo && !rep.done.is_empty() && ui.add(theme::icon_text(ic::UNDO, tr("Hoàn tác ngay", "Undo now"))).clicked() {
                        *action = 1;
                    }
                    if ui.add(theme::secondary(tr("Xem lịch sử", "Open history"))).clicked() {
                        *action = 2;
                    }
                });
                let _ = (vec2(0.0, 0.0), p);
            }
        }
    }
}
