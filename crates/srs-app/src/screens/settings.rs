//! Screen 08 — Settings. Every change is saved immediately.

use crate::app::{central_frame, open_folder, App};
use crate::explorer::{self, State, LABELS};
use crate::i18n::{is_en, tr, trs};
use crate::theme::{self, ic, pal, Tone, ACCENTS};
use eframe::egui::{self, vec2, Color32, CornerRadius, RichText, Sense, Stroke};
use srs_core::rules::UnicodeForm;
use srs_core::settings::{Language, Theme};
use srs_core::template::TimePolicy;

/// Below this width the description is unreadable next to the control, so the
/// control moves to its own line.
const MIN_TEXT_WIDTH: f32 = 160.0;

/// One setting: text on the left, control on the right. The text gets whatever
/// the control really leaves free (its width is measured, then remembered for
/// the next pass), so a wide control never covers it.
/// Returns the rectangles of the text and of the control.
fn row(ui: &mut egui::Ui, title: &str, sub: &str, add: impl FnOnce(&mut egui::Ui)) -> (egui::Rect, egui::Rect) {
    let p = pal();
    let text = |ui: &mut egui::Ui, width: f32| {
        ui.vertical(|ui| {
            ui.set_width(width);
            if sub.is_empty() {
                // a single line stands level with the control
                ui.add_space(6.0);
            }
            ui.add(egui::Label::new(theme::semi(title).size(13.5).color(p.text)).wrap());
            if !sub.is_empty() {
                ui.add(egui::Label::new(RichText::new(sub).size(12.0).color(p.text3)).wrap());
            }
        })
        .response
        .rect
    };
    if ui.min_rect().height() > 0.0 {
        // a line between two rows, none after the last one
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(2.0);
    }
    let id = ui.id().with(("setting-control-width", title));
    let known: Option<f32> = ui.data(|d| d.get_temp(id));
    let full = ui.available_width();
    let beside = full - known.unwrap_or(0.0) - 16.0;
    let controls = egui::Layout::right_to_left(egui::Align::Center);
    let add = |ui: &mut egui::Ui| {
        add(ui);
        ui.min_rect()
    };
    let rects = if beside >= MIN_TEXT_WIDTH {
        ui.horizontal(|ui| {
            let t = text(ui, beside);
            (t, ui.with_layout(controls, add).inner)
        })
        .inner
    } else {
        let t = text(ui, full);
        (t, ui.allocate_ui_with_layout(vec2(full, 28.0), controls, add).inner)
    };
    let width = rects.1.width();
    if known.is_none_or(|k| (k - width).abs() > 0.5) {
        ui.data_mut(|d| d.insert_temp(id, width));
        ui.ctx().request_discard("setting control width changed");
    }
    rects
}

fn section(ui: &mut egui::Ui, tile: usize, glyph: char, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (bg, fg) = theme::tile(tile);
            theme::icon_tile(ui, bg, fg, glyph, 28.0);
            theme::h2(ui, title);
        });
        ui.add_space(8.0);
        ui.vertical(body);
    });
    ui.add_space(12.0);
}

impl App {
    pub fn ui_settings(&mut self, ctx: &egui::Context) {
        let p = pal();
        egui::CentralPanel::default().frame(central_frame()).show(ctx, |ui| {
            self.screen_header(ui, tr("Cài đặt", "Settings"), tr("Thay đổi được lưu ngay. File và tên file của bạn không bao giờ rời khỏi máy.", "Changes are saved immediately. Your files and their names never leave this computer."));
            theme::main_scroll(ui, |ui| {
                let mut menu = None;
                let (mut check, mut update) = (false, false);
                ui.columns(2, |cols| {
                    let state = &self.explorer;
                    let up = &self.update;
                    let s = &mut self.s;
                    section(&mut cols[0], 1, ic::VIEW, tr("Giao diện", "Appearance"), |ui| {
                        row(ui, tr("Ngôn ngữ", "Language"), "", |ui| {
                            if let Some(l) = theme::choice_row(ui, false, &[(Language::En, "English"), (Language::Vi, "Tiếng Việt")], |l| l == s.language) {
                                s.language = l;
                            }
                        });
                        row(ui, tr("Chủ đề", "Theme"), "", |ui| {
                            if let Some(t) = theme::choice_row(ui, false, &[(Theme::System, tr("Theo Windows", "System")), (Theme::Dark, tr("Tối", "Dark")), (Theme::Light, tr("Sáng", "Light"))], |t| t == s.theme) {
                                s.theme = t;
                            }
                        });
                        row(ui, tr("Màu nhấn", "Accent colour"), "", |ui| {
                            for (i, (c, vi, en)) in ACCENTS.iter().enumerate().rev() {
                                let (r, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                                let col = Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, *c as u8);
                                ui.painter().circle_filled(r.center(), 11.0, col);
                                if s.accent == i {
                                    ui.painter().circle_stroke(r.center(), 13.0, Stroke::new(2.0_f32, col));
                                }
                                if resp.on_hover_text(tr(vi, en)).clicked() {
                                    s.accent = i;
                                }
                            }
                        });
                        row(ui, tr("Mở lại workspace gần nhất khi khởi động", "Reopen the last workspace on start"), "", |ui| {
                            theme::toggle(ui, &mut s.reopen_last);
                        });
                    });
                    section(&mut cols[0], 3, ic::DOC, "Windows Explorer", |ui| {
                        let sub = match state {
                            State::Elsewhere(p) => trs(format!("Đang mở một bản khác của ứng dụng: {}", p.display()), format!("Opens another copy of the app: {}", p.display())),
                            _ => tr("Trong menu chuột phải của file và thư mục. Trên Windows 11, mục này nằm trong “Hiện thêm tuỳ chọn”.", "In the right-click menu of files and folders. On Windows 11 it is under “Show more options”.").to_string(),
                        };
                        row(ui, tr(LABELS.0, LABELS.1), &sub, |ui| {
                            let mut on = *state != State::Off;
                            if theme::toggle(ui, &mut on).clicked() {
                                menu = Some(on);
                            }
                            if matches!(state, State::Elsewhere(_)) && ui.add(theme::secondary(tr("Dùng bản này", "Use this copy"))).clicked() {
                                menu = Some(true);
                            }
                        });
                    });
                    section(&mut cols[0], 0, ic::FOLDER, tr("Quét thư mục", "Folder scanning"), |ui| {
                        row(ui, tr("Quét cả thư mục con", "Include sub-folders"), "", |ui| {
                            theme::toggle(ui, &mut s.recursive);
                        });
                        row(ui, tr("Bỏ qua file ẩn và file hệ thống", "Skip hidden and system files"), "", |ui| {
                            theme::toggle(ui, &mut s.skip_hidden);
                        });
                        row(ui, tr("Đổi tên cả thư mục", "Rename folders too"), tr("Thư mục con được đưa vào danh sách như một mục.", "Sub-folders are listed as items."), |ui| {
                            theme::toggle(ui, &mut s.include_folders);
                        });
                        row(ui, tr("Số mục tối đa mỗi workspace", "Maximum items per workspace"), tr("Liên kết tượng trưng và junction không bao giờ được đi theo.", "Symbolic links and junctions are never followed."), |ui| {
                            theme::number(ui, egui::DragValue::new(&mut s.max_files).range(100..=2_000_000).speed(100));
                        });
                    });
                    section(&mut cols[1], 2, ic::TAG, tr("Metadata & thời gian", "Metadata & time"), |ui| {
                        row(ui, tr("Ngày giờ có múi giờ", "Dates with a time zone"), tr("Ngày không có múi giờ luôn giữ nguyên như đã ghi và được đánh dấu “không rõ múi giờ”.", "Dates without a zone are always kept as recorded."), |ui| {
                            if let Some(t) = theme::choice_row(ui, false, &[(TimePolicy::Utc, "UTC"), (TimePolicy::Local, tr("Giờ máy", "Local")), (TimePolicy::AsRecorded, tr("Như đã ghi", "As recorded"))], |t| t == s.time_policy) {
                                s.time_policy = t;
                            }
                        });
                        row(ui, tr("Đọc toạ độ GPS trong ảnh", "Read GPS coordinates"), tr("Tắt mặc định để bảo vệ quyền riêng tư.", "Off by default for privacy."), |ui| {
                            theme::toggle(ui, &mut s.allow_gps);
                        });
                        row(ui, tr("Ảnh thu nhỏ", "Thumbnails"), tr("Cho JPEG và PNG, ở màn hình Metadata.", "For JPEG and PNG, on the Metadata screen."), |ui| {
                            theme::toggle(ui, &mut s.thumbnails);
                        });
                    });
                    section(&mut cols[1], 4, ic::SHIELD, tr("Tên file & an toàn", "Names & safety"), |ui| {
                        row(ui, tr("Chuẩn Unicode mặc định", "Default Unicode form"), "", |ui| {
                            if let Some(u) = theme::choice_row(ui, false, &[(UnicodeForm::Keep, tr("Giữ", "Keep")), (UnicodeForm::Nfd, "NFD"), (UnicodeForm::Nfc, "NFC")], |u| u == s.unicode_form) {
                                s.unicode_form = u;
                            }
                        });
                        row(ui, tr("Ký tự thay cho ký tự không hợp lệ", "Replacement for invalid characters"), "\\ / : * ? \" < > |", |ui| {
                            ui.add(theme::input_sized(&mut s.invalid_replacement, "", 76.0));
                        });
                        row(ui, tr("Cho phép đổi phần mở rộng", "Allow extension changes"), tr("Nếu tắt, mọi thay đổi đuôi file bị chặn ở bước xem trước.", "When off, any extension change is blocked in the preview."), |ui| {
                            theme::toggle(ui, &mut s.allow_ext_change);
                        });
                    });
                    section(&mut cols[1], 1, ic::DOWNLOAD, tr("Cập nhật", "Updates"), |ui| {
                        row(ui, tr("Tự kiểm tra khi mở ứng dụng", "Check when the app starts"), tr("Chỉ hỏi GitHub số phiên bản mới nhất. Không bao giờ tự cài.", "Only asks GitHub for the latest version number. Never installs by itself."), |ui| {
                            theme::toggle(ui, &mut s.check_updates);
                        });
                        let status = match (&up.checked, up.available) {
                            _ if up.checking => tr("Đang kiểm tra…", "Checking…").to_string(),
                            (_, Some(v)) => trs(format!("Có phiên bản {v}"), format!("Version {v} is available")),
                            (Some(Ok(())), None) => tr("Đang dùng bản mới nhất", "This is the latest version").to_string(),
                            (Some(Err(e)), None) => e.clone(),
                            (None, None) => String::new(),
                        };
                        row(ui, &trs(format!("Phiên bản {}", env!("CARGO_PKG_VERSION")), format!("Version {}", env!("CARGO_PKG_VERSION"))), &status, |ui| {
                            if up.available.is_some() {
                                update = ui.add(theme::primary(tr("Cập nhật", "Update"))).clicked();
                            } else {
                                check = ui.add_enabled(!up.checking, theme::secondary(tr("Kiểm tra ngay", "Check now"))).clicked();
                            }
                        });
                    });
                    section(&mut cols[1], 5, ic::HISTORY, tr("Lịch sử", "History"), |ui| {
                        row(ui, tr("Giữ nhật ký (ngày)", "Keep journals (days)"), tr("Nhật ký của lần chạy bị gián đoạn không bao giờ bị xoá tự động.", "Journals of interrupted runs are never deleted automatically."), |ui| {
                            theme::number(ui, egui::DragValue::new(&mut s.journal_days).range(1..=3650));
                        });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui.add(theme::icon_text(ic::FOLDER, tr("Mở thư mục dữ liệu", "Open data folder"))).clicked() {
                                open_folder(&srs_core::app_data_dir());
                            }
                        });
                    });
                });
                if check {
                    self.check_for_update();
                }
                if update {
                    self.request_update();
                }
                if let Some(on) = menu {
                    if let Err(e) = if on { explorer::register(is_en()) } else { explorer::unregister(false) } {
                        self.toast(format!("{}: {e}", tr("Không sửa được menu Explorer", "Could not change the Explorer menu")), Tone::Err);
                    }
                    self.explorer = explorer::state();
                }
                if self.s.invalid_replacement.chars().any(|c| "\\/:*?\"<>|".contains(c)) {
                    self.s.invalid_replacement = "_".into();
                    self.toast(tr("Ký tự thay thế không được là ký tự cấm", "The replacement cannot be a forbidden character"), Tone::Warn);
                }
                ui.add_space(4.0);
                theme::soft_card(p.surface).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
                        ui.painter().rect_filled(r, CornerRadius::same(10), p.accent);
                        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "SR", egui::FontId::new(14.0, theme::bold()), Color32::WHITE);
                        ui.vertical(|ui| {
                            ui.label(theme::semi(format!("Smart Rename Studio {}", env!("CARGO_PKG_VERSION"))));
                            ui.label(theme::muted(tr("Viết bằng Rust · egui. Dữ liệu lưu tại %APPDATA%\\SmartRename.", "Built with Rust · egui. Data lives in %APPDATA%\\SmartRename.")));
                        });
                    });
                });
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_control_never_covers_the_description() {
        // 300 px is narrower than a column in the smallest window (1100×680).
        for width in [300.0, 354.0, 420.0, 560.0] {
            for control in [40.0, 180.0, 260.0] {
                let ctx = egui::Context::default();
                theme::install_fonts(&ctx);
                let mut rects = None;
                for _ in 0..3 {
                    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 600.0));
                    let _ = ctx.run(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ctx| {
                        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
                            assert_eq!(ui.available_width(), width);
                            rects = Some(row(ui, "Ngày giờ có múi giờ", "Ngày không có múi giờ luôn giữ nguyên như đã ghi và được đánh dấu “không rõ múi giờ”.", |ui| {
                                ui.allocate_exact_size(vec2(control, 28.0), Sense::click());
                            }));
                        });
                    });
                }
                let (text, ctl) = rects.unwrap();
                assert!(!text.shrink(0.5).intersects(ctl.shrink(0.5)), "width {width}, control {control}: {text:?} vs {ctl:?}");
                assert!(text.width() >= MIN_TEXT_WIDTH - 0.5, "width {width}, control {control}: text only {}", text.width());
                assert!((ctl.width() - control).abs() < 0.5, "width {width}: control {control} measured as {}", ctl.width());
                // Side by side whenever there is room, on its own line otherwise.
                let beside = ctl.top() < text.bottom();
                assert_eq!(beside, width - control - 16.0 >= MIN_TEXT_WIDTH, "width {width}, control {control}: {text:?} {ctl:?}");
            }
        }
    }
}
