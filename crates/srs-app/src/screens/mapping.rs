//! Screen 04 — Excel / CSV mapping wizard: pick a sheet, choose key and target
//! columns, check every row, export a report.

use crate::app::{central_frame, side_frame, App, Screen};
use crate::i18n::{num, tr, trs};
use crate::theme::{self, ic, pal, Tone};
use eframe::egui::{self, Align, Layout, Margin, RichText};
use egui_extras::{Column, TableBuilder};
use srs_core::mapping::{CsvEncoding, MatchBy, RowStatus, TargetBy};

pub fn row_status_label(s: RowStatus) -> (Tone, &'static str) {
    match s {
        RowStatus::Ok => (Tone::Ok, tr("Khớp", "Matched")),
        RowStatus::NotFound => (Tone::Warn, tr("Không thấy file", "No file")),
        RowStatus::DuplicateKey => (Tone::Err, tr("Trùng khoá", "Duplicate key")),
        RowStatus::MultipleFiles => (Tone::Err, tr("Nhiều file", "Many files")),
        RowStatus::EmptyKey => (Tone::Neutral, tr("Khoá trống", "Empty key")),
        RowStatus::EmptyTarget => (Tone::Warn, tr("Tên mới trống", "Empty name")),
        RowStatus::Formula => (Tone::Err, tr("Có công thức", "Formula")),
        RowStatus::DuplicateTarget => (Tone::Err, tr("Trùng tên đích", "Duplicate target")),
        RowStatus::InvalidName => (Tone::Err, tr("Tên không hợp lệ", "Invalid name")),
        RowStatus::TemplateError => (Tone::Err, tr("Lỗi công thức", "Formula error")),
    }
}

impl App {
    pub fn ui_mapping(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("map_panel").exact_width(390.0).resizable(false).frame(side_frame()).show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let labels = [tr("Nguồn", "Source"), tr("Ghép cột", "Columns"), tr("Kết quả", "Result")];
                if let Some(s) = theme::steps(ui, &labels, self.map.step) {
                    if s == 0 || self.map.table.is_some() {
                        self.map.step = s;
                    }
                }
                ui.add_space(10.0);
                match self.map.step {
                    0 => self.map_step_source(ui),
                    1 => self.map_step_columns(ui),
                    _ => self.map_step_result(ui),
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if self.map.step > 0 && ui.add(theme::secondary(tr("Quay lại", "Back"))).clicked() {
                        self.map.step -= 1;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.map.step < 2 && ui.add_enabled(self.map.table.is_some(), theme::primary(tr("Tiếp tục", "Next"))).clicked() {
                            self.map.step += 1;
                        }
                    });
                });
            });
        });
        egui::CentralPanel::default().frame(central_frame()).show(ctx, |ui| {
            self.screen_header(ui, tr("Ghép Excel / CSV", "Excel / CSV mapping"), tr("Đổi tên theo bảng: mỗi dòng nói file nào sẽ có tên gì. Chỉ ghép chính xác, không đoán.", "Rename from a table: each row says which file gets which name. Exact matches only."));
            if self.map.table.is_none() {
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let (bg, fg) = theme::tile(3);
                        theme::soft_card(bg).show(ui, |ui| ui.label(theme::icon(ic::GRID, 26.0, fg)));
                        ui.vertical(|ui| {
                            theme::h2(ui, tr("Chọn file Excel hoặc CSV", "Choose an Excel or CSV file"));
                            ui.label(theme::muted(tr("Hỗ trợ .xlsx, .xlsm, .xls, .ods và .csv (UTF-8, UTF-16, Windows-1258). Có thể kéo thả file vào cửa sổ.", "Supports .xlsx, .xlsm, .xls, .ods and .csv. You can drop the file on the window.")));
                        });
                    });
                    if let Some(e) = &self.map.error {
                        ui.add_space(8.0);
                        ui.label(RichText::new(e).color(Tone::Err.colors().1));
                    }
                    if self.map.loading {
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new());
                            ui.label(tr("Đang đọc bảng tính…", "Reading spreadsheet…"));
                        });
                    }
                });
                if !self.has_files() {
                    ui.add_space(12.0);
                    self.empty_state(ui);
                }
                return;
            }
            if self.map.step < 2 {
                self.table_preview(ui);
            } else {
                self.mapping_rows(ui);
            }
        });
    }

    fn map_step_source(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        theme::h2(ui, tr("1. Chọn bảng dữ liệu", "1. Choose the table"));
        if ui.add(theme::icon_text(ic::OPEN, tr("Chọn file…", "Choose file…"))).clicked() {
            if let Some(f) = self.file_dialog().add_filter("Excel / CSV", &["xlsx", "xlsm", "xls", "xlsb", "ods", "csv", "tsv", "txt"]).pick_file() {
                self.load_mapping_file(f, None);
            }
        }
        if let Some(path) = &self.map.path {
            ui.add(egui::Label::new(RichText::new(path.display().to_string()).size(12.5).color(p.text2)).wrap());
        }
        let Some(path) = self.map.path.clone() else { return };
        ui.add_space(8.0);
        let mut reload = false;
        if srs_core::mapping::is_spreadsheet(&path) {
            ui.label(theme::semi(tr("Sheet", "Sheet")).size(12.5).color(p.text2));
            let cur = self.map.sheet.clone().unwrap_or_default();
            egui::ComboBox::from_id_salt("sheet").selected_text(cur).width(ui.available_width()).show_ui(ui, |ui| {
                for s in self.map.sheets.clone() {
                    if ui.selectable_label(self.map.sheet.as_deref() == Some(&s), &s).clicked() {
                        self.map.sheet = Some(s);
                        reload = true;
                    }
                }
            });
            ui.label(theme::semi(tr("Dòng tiêu đề", "Header row")).size(12.5).color(p.text2));
            if ui.add(egui::DragValue::new(&mut self.map.header_row).range(1..=1000)).changed() {
                reload = true;
            }
        } else {
            ui.label(theme::semi(tr("Bảng mã", "Encoding")).size(12.5).color(p.text2));
            let enc_l = |e: CsvEncoding| match e {
                CsvEncoding::Auto => tr("Tự nhận", "Auto"),
                CsvEncoding::Utf8 => "UTF-8",
                CsvEncoding::Utf16Le => "UTF-16 LE",
                CsvEncoding::Windows1258 => "Windows-1258 (Việt)",
                CsvEncoding::Windows1252 => "Windows-1252",
            };
            egui::ComboBox::from_id_salt("enc").selected_text(enc_l(self.map.csv.encoding)).width(ui.available_width()).show_ui(ui, |ui| {
                for e in [CsvEncoding::Auto, CsvEncoding::Utf8, CsvEncoding::Utf16Le, CsvEncoding::Windows1258, CsvEncoding::Windows1252] {
                    if ui.selectable_value(&mut self.map.csv.encoding, e, enc_l(e)).changed() {
                        reload = true;
                    }
                }
            });
            ui.label(theme::semi(tr("Dấu phân cách", "Delimiter")).size(12.5).color(p.text2));
            ui.horizontal_wrapped(|ui| {
                for (d, l) in [(None, tr("Tự nhận", "Auto")), (Some(b','), ","), (Some(b';'), ";"), (Some(b'\t'), "Tab"), (Some(b'|'), "|")] {
                    if theme::chip(ui, l, self.map.csv.delimiter == d).clicked() {
                        self.map.csv.delimiter = d;
                        reload = true;
                    }
                }
            });
            if ui.add(theme::Check::new(&mut self.map.csv.has_header, tr("Dòng đầu là tiêu đề", "First row is a header"))).changed() {
                reload = true;
            }
        }
        if reload {
            self.reload_table();
        }
        if let Some(t) = &self.map.table {
            ui.add_space(8.0);
            theme::badge(ui, &format!("{} {} · {} {} · {}", num(t.rows.len()), tr("dòng", "rows"), t.headers.len(), tr("cột", "columns"), t.encoding), Tone::Ok);
        }
        if let Some(e) = &self.map.error {
            ui.label(RichText::new(e).color(Tone::Err.colors().1));
        }
    }

    fn map_step_columns(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        let Some(t) = self.map.table.clone() else { return };
        theme::h2(ui, tr("2. Ghép cột với file", "2. Match columns to files"));
        let col = |i: usize| t.headers.get(i).cloned().unwrap_or_else(|| format!("#{}", i + 1));
        ui.label(theme::semi(tr("Cột khoá (xác định file)", "Key column (identifies the file)")).size(12.5).color(p.text2));
        egui::ComboBox::from_id_salt("keycol").selected_text(col(self.map.cfg.key_column)).width(ui.available_width()).show_ui(ui, |ui| {
            for i in 0..t.headers.len() {
                ui.selectable_value(&mut self.map.cfg.key_column, i, col(i));
            }
        });
        ui.label(theme::semi(tr("Ghép theo", "Match by")).size(12.5).color(p.text2));
        ui.horizontal_wrapped(|ui| {
            for (m, l) in [(MatchBy::RelativePath, tr("Đường dẫn tương đối", "Relative path")), (MatchBy::FileName, tr("Tên file", "File name")), (MatchBy::BaseName, tr("Tên không đuôi", "Base name"))] {
                if theme::chip(ui, l, self.map.cfg.match_by == m).clicked() {
                    self.map.cfg.match_by = m;
                }
            }
        });
        ui.add(theme::Check::new(&mut self.map.cfg.case_sensitive, tr("Phân biệt hoa / thường khi ghép", "Case-sensitive matching")));
        ui.add_space(8.0);
        ui.label(theme::semi(tr("Tên mới lấy từ", "New name from")).size(12.5).color(p.text2));
        let is_tpl = matches!(self.map.cfg.target, TargetBy::Template(_));
        ui.horizontal(|ui| {
            if theme::chip(ui, tr("Một cột", "A column"), !is_tpl).clicked() && is_tpl {
                self.map.cfg.target = TargetBy::Column(if t.headers.len() > 1 { 1 } else { 0 });
            }
            if theme::chip(ui, tr("Công thức", "A formula"), is_tpl).clicked() && !is_tpl {
                if self.map.template_text.is_empty() {
                    let h: Vec<String> = t.headers.iter().take(2).map(|h| format!("{{Table.{h}}}")).collect();
                    self.map.template_text = h.join("_");
                }
                self.map.cfg.target = TargetBy::Template(self.map.template_text.clone());
            }
        });
        match &mut self.map.cfg.target {
            TargetBy::Column(c) => {
                let cur = col(*c);
                egui::ComboBox::from_id_salt("tcol").selected_text(cur).width(ui.available_width()).show_ui(ui, |ui| {
                    for i in 0..t.headers.len() {
                        ui.selectable_value(c, i, col(i));
                    }
                });
            }
            TargetBy::Template(s) => {
                ui.add(egui::TextEdit::multiline(s).font(egui::TextStyle::Monospace).desired_rows(2).desired_width(f32::INFINITY));
                super::rule_edit::template_status(ui, s);
                ui.horizontal_wrapped(|ui| {
                    for h in &t.headers {
                        if ui.add(egui::Button::new(RichText::new(h).size(12.0)).fill(p.subtle)).clicked() {
                            s.push_str(&format!("{{Table.{h}}}"));
                        }
                    }
                    for k in ["{File.BaseName}", "{Counter:000}", "_"] {
                        if ui.add(egui::Button::new(RichText::new(k).size(12.0).family(egui::FontFamily::Monospace)).fill(p.subtle)).clicked() {
                            s.push_str(k);
                        }
                    }
                });
                self.map.template_text = s.clone();
            }
        }
        ui.add_space(6.0);
        ui.add(theme::Check::new(&mut self.map.cfg.keep_extension, tr("Giữ phần mở rộng gốc nếu ô tên mới không có", "Keep the original extension when missing")));
        ui.add(theme::Check::new(&mut self.map.cfg.allow_formulas, tr("Cho phép ô có công thức (mặc định chặn)", "Allow formula cells (blocked by default)")));
    }

    fn map_step_result(&mut self, ui: &mut egui::Ui) {
        theme::h2(ui, tr("3. Kết quả ghép", "3. Match result"));
        let Some(out) = &self.map.output else {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new());
                ui.label(tr("Đang ghép…", "Matching…"));
            });
            return;
        };
        let ok = out.count(RowStatus::Ok);
        let total = out.rows.len();
        ui.horizontal_wrapped(|ui| {
            theme::stat(ui, &num(ok), tr("dòng khớp", "matched"), Tone::Ok, 92.0);
            theme::stat(ui, &num(total - ok), tr("cần xem lại", "to check"), if total > ok { Tone::Warn } else { Tone::Neutral }, 92.0);
        });
        ui.add_space(6.0);
        let mut chips: Vec<(Option<RowStatus>, String)> = vec![(None, format!("{} · {}", tr("Tất cả", "All"), num(total)))];
        for s in [RowStatus::Ok, RowStatus::NotFound, RowStatus::DuplicateKey, RowStatus::MultipleFiles, RowStatus::DuplicateTarget, RowStatus::EmptyTarget, RowStatus::EmptyKey, RowStatus::Formula, RowStatus::InvalidName, RowStatus::TemplateError] {
            let n = out.count(s);
            if n > 0 {
                chips.push((Some(s), format!("{} · {}", row_status_label(s).1, num(n))));
            }
        }
        ui.horizontal_wrapped(|ui| {
            for (s, l) in chips {
                if theme::chip(ui, &l, self.map.row_filter == s).clicked() {
                    self.map.row_filter = s;
                }
            }
        });
        ui.add_space(8.0);
        ui.label(theme::muted(tr("Chỉ những dòng “Khớp” và không bị lỗi khi kiểm tra ổ đĩa mới được đổi tên.", "Only matched rows that also pass the disk check are renamed.")));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.add(theme::icon_text(ic::EXPORT, tr("Xuất báo cáo", "Export report"))).clicked() {
                self.export_report();
            }
            if ui.add_enabled(self.preview.counts.changes() > 0, theme::primary(tr("Kiểm tra & đổi tên", "Review & rename"))).clicked() {
                self.go(Screen::Review);
            }
        });
    }

    fn table_preview(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        let Some(t) = self.map.table.clone() else { return };
        let key = self.map.cfg.key_column;
        let target = match self.map.cfg.target {
            TargetBy::Column(c) => Some(c),
            _ => None,
        };
        theme::card().inner_margin(Margin::same(6)).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            egui::ScrollArea::horizontal().show(ui, |ui| {
                let mut tb = TableBuilder::new(ui).id_salt("tprev").cell_layout(Layout::left_to_right(Align::Center)).column(Column::exact(54.0));
                for _ in &t.headers {
                    tb = tb.column(Column::initial(150.0).at_least(60.0).clip(true).resizable(true));
                }
                tb.header(30.0, |mut h| {
                    h.col(|ui| theme::caption(ui, tr("Dòng", "Row")));
                    for (i, name) in t.headers.iter().enumerate() {
                        h.col(|ui| {
                            let tone = if i == key {
                                Some((Tone::Accent, tr("khoá", "key")))
                            } else if Some(i) == target {
                                Some((Tone::Ok, tr("tên mới", "new name")))
                            } else {
                                None
                            };
                            ui.label(theme::semi(name).size(13.0));
                            if let Some((tone, l)) = tone {
                                theme::badge(ui, l, tone);
                            }
                        });
                    }
                })
                .body(|body| {
                    body.rows(30.0, t.rows.len(), |mut row| {
                        let r = &t.rows[row.index()];
                        row.col(|ui| {
                            ui.label(RichText::new(r.number.to_string()).color(p.text3).size(12.5));
                        });
                        for i in 0..t.headers.len() {
                            row.col(|ui| {
                                let v = r.cells.get(i).cloned().unwrap_or_default();
                                let f = r.formulas.get(i).copied().unwrap_or(false);
                                if f {
                                    ui.label(theme::icon(ic::WARN, 11.0, Tone::Warn.colors().1)).on_hover_text(tr("Ô có công thức", "Formula cell"));
                                }
                                ui.add(egui::Label::new(RichText::new(v).color(p.text)).truncate());
                            });
                        }
                    });
                });
            });
        });
    }

    fn mapping_rows(&mut self, ui: &mut egui::Ui) {
        let p = pal();
        let Some(out) = self.map.output.clone() else {
            ui.add(egui::Spinner::new());
            return;
        };
        let rows: Vec<usize> = (0..out.rows.len()).filter(|&i| self.map.row_filter.map(|s| out.rows[i].status == s).unwrap_or(true)).collect();
        theme::card().inner_margin(Margin::same(6)).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            TableBuilder::new(ui)
                .id_salt("maprows")
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::exact(54.0))
                .column(Column::initial(170.0).clip(true).resizable(true))
                .column(Column::remainder().at_least(140.0).clip(true))
                .column(Column::remainder().at_least(140.0).clip(true))
                .column(Column::exact(140.0))
                .header(30.0, |mut h| {
                    h.col(|ui| theme::caption(ui, tr("Dòng", "Row")));
                    h.col(|ui| theme::caption(ui, tr("Khoá", "Key")));
                    h.col(|ui| theme::caption(ui, tr("File khớp", "Matched file")));
                    h.col(|ui| theme::caption(ui, tr("Tên mới", "New name")));
                    h.col(|ui| theme::caption(ui, tr("Trạng thái", "Status")));
                })
                .body(|body| {
                    body.rows(32.0, rows.len(), |mut row| {
                        let r = &out.rows[rows[row.index()]];
                        row.col(|ui| {
                            ui.label(RichText::new(r.row.to_string()).color(p.text3));
                        });
                        row.col(|ui| {
                            ui.add(egui::Label::new(RichText::new(&r.key).family(egui::FontFamily::Monospace).size(12.5)).truncate());
                        });
                        row.col(|ui| {
                            ui.add(egui::Label::new(RichText::new(r.file_rel.clone().unwrap_or_else(|| "—".into())).color(p.text2)).truncate());
                        });
                        row.col(|ui| {
                            ui.add(egui::Label::new(theme::semi(r.proposed.clone().unwrap_or_default()).color(p.accent_dark)).truncate());
                        });
                        row.col(|ui| {
                            let (tone, l) = row_status_label(r.status);
                            let resp = theme::badge(ui, l, tone);
                            if !r.vi.is_empty() {
                                resp.on_hover_text(format!("{} {}", r.status.code(), trs(r.vi.clone(), r.en.clone())));
                            }
                        });
                    });
                });
        });
    }
}
