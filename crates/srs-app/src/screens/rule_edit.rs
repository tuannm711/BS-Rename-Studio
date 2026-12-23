//! Editors for one rule and its condition, shared by Quick and Advanced.

use crate::i18n::tr;
use crate::theme::{self, ic, pal, Tone};
use eframe::egui::{self, RichText, Ui};
use srs_core::model::FileKind;
use srs_core::rules::{CaseMode, Condition, ExtMode, MissingPolicy, MoveBase, NumPos, RuleKind, Target, UnicodeForm};
use srs_core::template;

fn field(ui: &mut Ui, label: &str) {
    ui.add_space(4.0);
    ui.label(theme::semi(label).size(12.5).color(pal().text2));
}

fn text(ui: &mut Ui, v: &mut String, hint: &str) -> egui::Response {
    ui.add(egui::TextEdit::singleline(v).hint_text(hint).desired_width(f32::INFINITY))
}

fn target_combo(ui: &mut Ui, id: &str, t: &mut Target) {
    let label = |t: Target| match t {
        Target::Stem => tr("Tên (không gồm đuôi)", "Name (without extension)"),
        Target::Ext => tr("Phần mở rộng", "Extension"),
        Target::Full => tr("Tên đầy đủ", "Full name"),
    };
    egui::ComboBox::from_id_salt(id).selected_text(label(*t)).width(ui.available_width()).show_ui(ui, |ui| {
        for v in [Target::Stem, Target::Ext, Target::Full] {
            ui.selectable_value(t, v, label(v));
        }
    });
}

pub fn missing_combo(ui: &mut Ui, id: &str, m: &mut MissingPolicy, folder: bool) {
    let label = |m: MissingPolicy| match m {
        MissingPolicy::Error if folder => tr("Báo lỗi, không chuyển", "Error, do not move"),
        MissingPolicy::KeepName if folder => tr("Ở lại thư mục cũ (cảnh báo)", "Stay in its folder (warning)"),
        MissingPolicy::Error => tr("Báo lỗi, không đổi tên", "Error, do not rename"),
        MissingPolicy::KeepName => tr("Giữ tên cũ (cảnh báo)", "Keep current name (warning)"),
        MissingPolicy::SkipFile => tr("Bỏ qua file này", "Skip this file"),
    };
    egui::ComboBox::from_id_salt(id).selected_text(label(*m)).width(ui.available_width()).show_ui(ui, |ui| {
        for v in [MissingPolicy::Error, MissingPolicy::KeepName, MissingPolicy::SkipFile] {
            ui.selectable_value(m, v, label(v));
        }
    });
}

/// Menu listing metadata keys; returns the token to insert.
pub fn token_menu(ui: &mut Ui, label: &str) -> Option<String> {
    let mut out = None;
    ui.menu_button(label, |ui| {
        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
            let mut last_ns = "";
            for (k, vi, en) in template::KEYS {
                let ns = k.split('.').next().unwrap_or("");
                if ns != last_ns {
                    if !last_ns.is_empty() {
                        ui.separator();
                    }
                    theme::caption(ui, ns);
                    last_ns = ns;
                }
                if ui.button(format!("{}  ·  {}", k, tr(vi, en))).clicked() {
                    out = Some(format!("{{{k}}}"));
                    ui.close_menu();
                }
            }
        });
    });
    out
}

pub fn template_status(ui: &mut Ui, expr: &str) {
    match template::parse(expr) {
        Ok(t) => {
            let keys = t.keys();
            let unknown: Vec<&String> = keys.iter().filter(|k| !template::is_known_key(k)).collect();
            if unknown.is_empty() {
                theme::badge(ui, &format!("{} · {} {}", tr("Công thức hợp lệ", "Valid formula"), keys.len(), tr("trường", "fields")), Tone::Ok);
            } else {
                theme::badge(ui, tr("Trường không xác định", "Unknown field"), Tone::Err);
            }
        }
        Err(e) => {
            ui.horizontal_wrapped(|ui| {
                theme::badge(ui, e.code, Tone::Err);
                ui.label(RichText::new(format!("{} ({} {})", if crate::i18n::is_en() { &e.en } else { &e.vi }, tr("vị trí", "at"), e.pos + 1)).size(12.5).color(Tone::Err.colors().1));
            });
        }
    }
}

pub fn rule_editor(ui: &mut Ui, id: &str, kind: &mut RuleKind) {
    match kind {
        RuleKind::FindReplace { find, replace, case_sensitive, regex, first_only, target } => {
            field(ui, tr("Tìm", "Find"));
            let ph = if *regex { r"(\d+)" } else { tr("ví dụ: IMG_", "e.g. IMG_") };
            ui.add(egui::TextEdit::singleline(find).hint_text(ph).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY));
            field(ui, tr("Thay bằng", "Replace with"));
            ui.add(egui::TextEdit::singleline(replace).hint_text(if *regex { "$1" } else { tr("để trống để xoá", "leave empty to delete") }).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY));
            field(ui, tr("Áp dụng cho", "Apply to"));
            target_combo(ui, &format!("{id}-t"), target);
            ui.add_space(4.0);
            ui.add(theme::Check::new(case_sensitive, tr("Phân biệt hoa / thường", "Match case")));
            ui.add(theme::Check::new(regex, tr("Dùng biểu thức chính quy (regex)", "Regular expression")));
            ui.add(theme::Check::new(first_only, tr("Chỉ thay lần xuất hiện đầu", "First occurrence only")));
            if *regex {
                ui.label(theme::muted(tr("Dùng $1, $2… để chèn nhóm bắt được.", "Use $1, $2… for captured groups.")));
            }
        }
        RuleKind::Affix { prefix, suffix } => {
            field(ui, tr("Thêm vào đầu tên", "Prefix"));
            text(ui, prefix, tr("ví dụ: Hue_", "e.g. Trip_"));
            field(ui, tr("Thêm vào cuối tên (trước đuôi)", "Suffix (before extension)"));
            text(ui, suffix, tr("ví dụ: _final", "e.g. _final"));
        }
        RuleKind::Insert { text: t, position, from_end } => {
            field(ui, tr("Chuỗi chèn", "Text to insert"));
            text(ui, t, "");
            field(ui, tr("Vị trí (ký tự)", "Position (characters)"));
            ui.add(egui::DragValue::new(position).range(0..=255));
            ui.add(theme::Check::new(from_end, tr("Đếm từ cuối tên", "Count from the end")));
        }
        RuleKind::Remove { start, count, from_end } => {
            field(ui, tr("Bắt đầu từ ký tự", "Start at character"));
            ui.add(egui::DragValue::new(start).range(0..=255));
            field(ui, tr("Số ký tự xoá", "Characters to remove"));
            ui.add(egui::DragValue::new(count).range(0..=255));
            ui.add(theme::Check::new(from_end, tr("Đếm từ cuối tên", "Count from the end")));
        }
        RuleKind::Case { mode, target } => {
            field(ui, tr("Kiểu chữ", "Case"));
            ui.horizontal_wrapped(|ui| {
                for (m, l) in [
                    (CaseMode::Lower, tr("chữ thường", "lower case")),
                    (CaseMode::Upper, tr("CHỮ HOA", "UPPER CASE")),
                    (CaseMode::Title, tr("Hoa Mỗi Từ", "Title Case")),
                    (CaseMode::Sentence, tr("Hoa đầu câu", "Sentence case")),
                ] {
                    if theme::chip(ui, l, *mode == m).clicked() {
                        *mode = m;
                    }
                }
            });
            field(ui, tr("Áp dụng cho", "Apply to"));
            target_combo(ui, &format!("{id}-t"), target);
        }
        RuleKind::Normalize { unicode, strip_diacritics, collapse_spaces, trim, space_to, sanitize, replacement } => {
            field(ui, tr("Dạng Unicode", "Unicode form"));
            let l = |u: UnicodeForm| match u {
                UnicodeForm::Nfc => tr("NFC — dựng sẵn (khuyên dùng)", "NFC — composed (recommended)"),
                UnicodeForm::Nfd => tr("NFD — tổ hợp (macOS)", "NFD — decomposed (macOS)"),
                UnicodeForm::Keep => tr("Giữ nguyên", "Keep as is"),
            };
            egui::ComboBox::from_id_salt(format!("{id}-u")).selected_text(l(*unicode)).width(ui.available_width()).show_ui(ui, |ui| {
                for v in [UnicodeForm::Nfc, UnicodeForm::Nfd, UnicodeForm::Keep] {
                    ui.selectable_value(unicode, v, l(v));
                }
            });
            ui.add_space(4.0);
            ui.add(theme::Check::new(strip_diacritics, tr("Bỏ dấu tiếng Việt (Huế → Hue, đ → d)", "Remove accents (Huế → Hue)")));
            ui.add(theme::Check::new(collapse_spaces, tr("Gộp nhiều khoảng trắng thành một", "Collapse repeated spaces")));
            ui.add(theme::Check::new(trim, tr("Cắt khoảng trắng đầu / cuối", "Trim leading/trailing spaces")));
            field(ui, tr("Thay khoảng trắng bằng", "Replace spaces with"));
            text(ui, space_to, tr("để trống = giữ khoảng trắng", "empty = keep spaces"));
            ui.add(theme::Check::new(sanitize, tr("Thay ký tự Windows không cho phép", "Replace characters Windows forbids")));
            if *sanitize {
                field(ui, tr("Ký tự thay thế", "Replacement"));
                text(ui, replacement, "_");
            }
        }
        RuleKind::Numbering { start, step, width, position, separator, reset_per_folder } => {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    field(ui, tr("Bắt đầu", "Start"));
                    ui.add(egui::DragValue::new(start).range(0..=9_999_999));
                });
                ui.vertical(|ui| {
                    field(ui, tr("Bước", "Step"));
                    ui.add(egui::DragValue::new(step).range(1..=1000));
                });
                ui.vertical(|ui| {
                    field(ui, tr("Số chữ số", "Digits"));
                    ui.add(egui::DragValue::new(width).range(1..=9));
                });
            });
            field(ui, tr("Vị trí số", "Position"));
            ui.horizontal_wrapped(|ui| {
                for (p, l) in [(NumPos::Prefix, tr("Trước tên", "Before")), (NumPos::Suffix, tr("Sau tên", "After")), (NumPos::Replace, tr("Thay cả tên", "Replace name"))] {
                    if theme::chip(ui, l, *position == p).clicked() {
                        *position = p;
                    }
                }
            });
            if *position != NumPos::Replace {
                field(ui, tr("Dấu nối", "Separator"));
                text(ui, separator, "_");
            }
            ui.add(theme::Check::new(reset_per_folder, tr("Đếm lại từ đầu trong mỗi thư mục", "Restart in each folder")));
            let sample = format!("{:0w$}", start, w = *width);
            ui.label(theme::muted(format!("{} {}", tr("Ví dụ:", "Example:"), sample)));
        }
        RuleKind::Extension { mode, value } => {
            field(ui, tr("Phần mở rộng", "Extension"));
            ui.horizontal_wrapped(|ui| {
                for (m, l) in [
                    (ExtMode::Lower, tr("chữ thường", "lower case")),
                    (ExtMode::Upper, tr("CHỮ HOA", "UPPER CASE")),
                    (ExtMode::Replace, tr("Đổi thành…", "Change to…")),
                    (ExtMode::Remove, tr("Bỏ đuôi", "Remove")),
                ] {
                    if theme::chip(ui, l, *mode == m).clicked() {
                        *mode = m;
                    }
                }
            });
            if *mode == ExtMode::Replace {
                field(ui, tr("Đuôi mới (không có dấu chấm)", "New extension (no dot)"));
                text(ui, value, "jpg");
            }
            if matches!(mode, ExtMode::Replace | ExtMode::Remove) {
                theme::soft_card(Tone::Warn.colors().0).show(ui, |ui| {
                    ui.label(RichText::new(tr("Đổi đuôi có thể làm file không mở được. Cần bật “Cho phép đổi phần mở rộng” trong Cài đặt.", "Changing extensions can stop files opening. Enable “Allow extension changes” in Settings.")).size(12.5).color(Tone::Warn.colors().1));
                });
            }
        }
        RuleKind::Template { expr, missing, counter_start, counter_step, reset_per_folder } => {
            field(ui, tr("Công thức tên", "Name formula"));
            ui.add(egui::TextEdit::multiline(expr).font(egui::TextStyle::Monospace).desired_rows(2).desired_width(f32::INFINITY));
            template_status(ui, expr);
            ui.horizontal(|ui| {
                if let Some(t) = token_menu(ui, tr("＋ Chèn trường", "＋ Insert field")) {
                    expr.push_str(&t);
                }
                ui.menu_button(tr("Định dạng", "Format"), |ui| {
                    for (f, d) in [(":yyyyMMdd", "20240315"), (":yyyy-MM-dd", "2024-03-15"), (":yyyyMMdd_HHmmss", "20240315_142530"), (":000", "001"), (":upper", "ABC"), (":lower", "abc"), (":slug", "duong-pho"), (":ascii", "Hue")] {
                        if ui.button(format!("{f}   →  {d}")).clicked() {
                            if expr.ends_with('}') {
                                expr.pop();
                                expr.push_str(f);
                                expr.push('}');
                            }
                            ui.close_menu();
                        }
                    }
                });
                if ui.button("{Counter:000}").clicked() {
                    expr.push_str("{Counter:000}");
                }
            });
            ui.label(theme::muted(tr("Cú pháp: {Nhóm.Trường:định dạng|dự phòng}. Ví dụ {Exif.DateTaken:yyyyMMdd|File.Modified}", "Syntax: {Group.Field:format|fallback}")));
            field(ui, tr("Khi thiếu dữ liệu", "When data is missing"));
            missing_combo(ui, &format!("{id}-m"), missing, false);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    field(ui, tr("Số đếm bắt đầu", "Counter start"));
                    ui.add(egui::DragValue::new(counter_start).range(0..=9_999_999));
                });
                ui.vertical(|ui| {
                    field(ui, tr("Bước", "Step"));
                    ui.add(egui::DragValue::new(counter_step).range(1..=1000));
                });
            });
            ui.add(theme::Check::new(reset_per_folder, tr("Đếm lại trong mỗi thư mục", "Restart counter per folder")));
        }
        RuleKind::MoveTo { folder, base, missing } => {
            field(ui, tr("Thư mục đích", "Destination folder"));
            ui.add(egui::TextEdit::multiline(folder).font(egui::TextStyle::Monospace).desired_rows(2).desired_width(f32::INFINITY));
            template_status(ui, folder);
            ui.horizontal(|ui| {
                if let Some(t) = token_menu(ui, tr("＋ Chèn trường", "＋ Insert field")) {
                    folder.push_str(&t);
                }
                ui.menu_button(tr("Gợi ý", "Examples"), |ui| {
                    for (f, vi, en) in FOLDER_EXAMPLES {
                        if ui.button(tr(vi, en)).on_hover_text(f).clicked() {
                            *folder = f.into();
                            ui.close_menu();
                        }
                    }
                });
            });
            ui.label(theme::muted(tr(
                r"Dùng \ để tách các cấp thư mục. Dấu \ hoặc / nằm trong dữ liệu của file được thay bằng _.",
                r"Use \ between folder levels. A \ or / inside a file's data is replaced with _.",
            )));
            field(ui, tr("Tính từ", "Starting from"));
            ui.horizontal_wrapped(|ui| {
                for (b, l) in [(MoveBase::ScanRoot, tr("Thư mục đã thêm", "The added folder")), (MoveBase::CurrentFolder, tr("Thư mục của file", "The file's folder"))] {
                    if theme::chip(ui, l, *base == b).clicked() {
                        *base = b;
                    }
                }
            });
            field(ui, tr("Khi thiếu dữ liệu", "When data is missing"));
            missing_combo(ui, &format!("{id}-m"), missing, true);
            ui.label(theme::muted(tr(
                "Chỉ chuyển file, trong cùng ổ đĩa. Thư mục chưa có sẽ được tạo; hoàn tác sẽ xoá lại nếu trống.",
                "Moves files only, on the same drive. Missing folders are created; undo removes them again if they are empty.",
            )));
        }
    }
}

/// Ready-made folder templates: template, Vietnamese, English.
pub const FOLDER_EXAMPLES: [(&str, &str, &str); 5] = [
    (r"{Exif.DateTaken:yyyy|File.Modified}\{Exif.DateTaken:MM|File.Modified}", r"Ảnh: Năm\Tháng", r"Photos: Year\Month"),
    (r"{Exif.DateTaken:yyyy|File.Modified}\{Exif.DateTaken:yyyy-MM-dd|File.Modified}", r"Ảnh: Năm\Ngày", r"Photos: Year\Day"),
    (r"{Exif.CameraModel|Khác}", "Ảnh: theo máy ảnh", "Photos: by camera"),
    (r"{Audio.AlbumArtist|Audio.Artist}\{Audio.Album}", r"Nhạc: Nghệ sĩ\Album", r"Music: Artist\Album"),
    ("{File.Ext:lower}", "Theo đuôi file", "By file extension"),
];

pub fn condition_editor(ui: &mut Ui, id: &str, c: &mut Condition) {
    let p = pal();
    ui.label(theme::muted(tr("Để trống = áp dụng cho mọi file.", "Empty = applies to every file.")));
    field(ui, tr("Loại file", "File type"));
    ui.horizontal_wrapped(|ui| {
        for k in FileKind::ALL {
            let on = c.kinds.contains(&k);
            let l = if crate::i18n::is_en() { k.label_en() } else { k.label_vi() };
            if theme::chip(ui, l, on).clicked() {
                if on {
                    c.kinds.retain(|x| *x != k);
                } else {
                    c.kinds.push(k);
                }
            }
        }
    });
    field(ui, tr("Phần mở rộng (cách nhau dấu phẩy)", "Extensions (comma separated)"));
    text(ui, &mut c.extensions, "jpg, heic, png");
    field(ui, tr("Tên khớp mẫu (* và ?)", "Name matches (* and ?)"));
    text(ui, &mut c.name_glob, "IMG_*");
    field(ui, tr("Chỉ khi có trường", "Only when field exists"));
    let sel = if c.requires_field.is_empty() { tr("(không yêu cầu)", "(none)").to_string() } else { c.requires_field.clone() };
    egui::ComboBox::from_id_salt(format!("{id}-req")).selected_text(sel).width(ui.available_width()).height(320.0).show_ui(ui, |ui| {
        ui.selectable_value(&mut c.requires_field, String::new(), tr("(không yêu cầu)", "(none)"));
        for (k, _, _) in template::KEYS.iter().filter(|(k, _, _)| *k != "Counter") {
            ui.selectable_value(&mut c.requires_field, k.to_string(), *k);
        }
    });
    let _ = (p, ic::INFO);
}

/// Every rule kind for the "add rule" menu.
pub fn all_kinds() -> Vec<RuleKind> {
    vec![
        RuleKind::default_find_replace(),
        RuleKind::default_affix(),
        RuleKind::default_insert(),
        RuleKind::default_remove(),
        RuleKind::default_case(),
        RuleKind::default_normalize(),
        RuleKind::default_numbering(),
        RuleKind::default_extension(),
        RuleKind::default_template(),
        RuleKind::default_move_to(),
    ]
}

/// One-line description of a rule's settings, for pipeline cards.
pub fn summary(kind: &RuleKind) -> String {
    match kind {
        RuleKind::FindReplace { find, replace, regex, .. } => {
            if find.is_empty() {
                tr("(chưa nhập chuỗi tìm)", "(nothing to find yet)").into()
            } else {
                format!("{}“{}” → “{}”", if *regex { "regex " } else { "" }, find, replace)
            }
        }
        RuleKind::Affix { prefix, suffix } => format!("“{prefix}” … “{suffix}”"),
        RuleKind::Insert { text, position, from_end } => format!("“{text}” @ {}{}", if *from_end { "-" } else { "" }, position),
        RuleKind::Remove { start, count, from_end } => format!("{count} {} @ {}{}", tr("ký tự", "chars"), if *from_end { "-" } else { "" }, start),
        RuleKind::Case { mode, .. } => format!("{mode:?}"),
        RuleKind::Normalize { strip_diacritics, space_to, .. } => {
            let mut v = vec!["NFC".to_string()];
            if *strip_diacritics {
                v.push(tr("bỏ dấu", "no accents").into());
            }
            if !space_to.is_empty() {
                v.push(format!("␠→{space_to}"));
            }
            v.join(" · ")
        }
        RuleKind::Numbering { start, width, position, .. } => format!("{:0w$} · {position:?}", start, w = *width),
        RuleKind::Extension { mode, value } => {
            if *mode == ExtMode::Replace {
                format!(".{value}")
            } else {
                format!("{mode:?}")
            }
        }
        RuleKind::Template { expr, .. } => expr.clone(),
        RuleKind::MoveTo { folder, .. } => format!("→ {folder}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_examples_compile() {
        for (f, _, _) in FOLDER_EXAMPLES {
            let r = srs_core::rules::Rule::new(1, RuleKind::MoveTo { folder: f.into(), base: MoveBase::ScanRoot, missing: MissingPolicy::Error });
            assert!(srs_core::rules::Compiled::new(&[r]).is_ok(), "{f}");
        }
    }
}
