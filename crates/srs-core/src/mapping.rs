//! Excel / CSV mapping.
//!
//! - CSV: BOM detection (UTF-8 / UTF-16), strict UTF-8 otherwise with a
//!   Windows-1258 fallback, auto or chosen delimiter.
//! - XLSX/XLS/ODS via calamine; cells are read as text exactly as stored, so a
//!   code typed as text `0001` keeps its zeros. Formula cells are blocked unless
//!   the user explicitly allows them.
//! - Matching is exact only (relative path, file name or base name); fuzzy
//!   suggestions are never applied.

use crate::lang::{tr, trs};
use crate::metadata::MetadataRecord;
use crate::model::FileEntry;
use crate::names;
use crate::rules::{FileCtx, MissingPolicy};
use crate::template::{self, TimePolicy};
use calamine::{open_workbook_auto, Data, Reader};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TableRow {
    /// Row number as the user sees it in the sheet (1-based, header included).
    pub number: usize,
    pub cells: Vec<String>,
    pub formulas: Vec<bool>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Table {
    pub source: PathBuf,
    pub sheet: Option<String>,
    pub headers: Vec<String>,
    pub rows: Vec<TableRow>,
    pub encoding: String,
}

impl Table {
    pub fn column_index(&self, name: &str) -> Option<usize> {
        self.headers.iter().position(|h| h == name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CsvEncoding {
    #[default]
    Auto,
    Utf8,
    Utf16Le,
    Windows1258,
    Windows1252,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CsvOptions {
    pub encoding: CsvEncoding,
    /// None = detect from the first line.
    pub delimiter: Option<u8>,
    pub has_header: bool,
}

impl Default for CsvOptions {
    fn default() -> Self {
        CsvOptions { encoding: CsvEncoding::Auto, delimiter: None, has_header: true }
    }
}

fn decode(bytes: &[u8], enc: CsvEncoding) -> (String, &'static str) {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return (String::from_utf8_lossy(&bytes[3..]).into_owned(), "UTF-8 (BOM)");
    }
    if bytes.starts_with(&[0xFF, 0xFE]) || enc == CsvEncoding::Utf16Le {
        let start = if bytes.starts_with(&[0xFF, 0xFE]) { 2 } else { 0 };
        let (s, _, _) = encoding_rs::UTF_16LE.decode(&bytes[start..]);
        return (s.into_owned(), "UTF-16 LE");
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let (s, _, _) = encoding_rs::UTF_16BE.decode(&bytes[2..]);
        return (s.into_owned(), "UTF-16 BE");
    }
    match enc {
        CsvEncoding::Windows1258 => (encoding_rs::WINDOWS_1258.decode(bytes).0.into_owned(), "Windows-1258"),
        CsvEncoding::Windows1252 => (encoding_rs::WINDOWS_1252.decode(bytes).0.into_owned(), "Windows-1252"),
        CsvEncoding::Utf8 => (String::from_utf8_lossy(bytes).into_owned(), "UTF-8"),
        _ => match std::str::from_utf8(bytes) {
            Ok(s) => (s.to_string(), "UTF-8"),
            Err(_) => (encoding_rs::WINDOWS_1258.decode(bytes).0.into_owned(), tr("Windows-1258 (tự nhận)", "Windows-1258 (detected)")),
        },
    }
}

pub fn read_csv(path: &Path, opts: CsvOptions) -> Result<Table, String> {
    let bytes = std::fs::read(path).map_err(|e| trs(format!("Không đọc được file: {e}"), format!("Cannot read the file: {e}")))?;
    let (text, enc) = decode(&bytes, opts.encoding);
    let delim = opts.delimiter.unwrap_or_else(|| {
        let first = text.lines().next().unwrap_or("");
        let cands = *b",;\t|";
        *cands.iter().max_by_key(|c| first.matches(**c as char).count()).unwrap_or(&b',')
    });
    let mut rdr = csv::ReaderBuilder::new().delimiter(delim).has_headers(false).flexible(true).from_reader(text.as_bytes());
    let mut rows = Vec::new();
    for (i, rec) in rdr.records().enumerate() {
        let rec = rec.map_err(|e| trs(format!("Dòng {} lỗi CSV: {e}", i + 1), format!("CSV error in row {}: {e}", i + 1)))?;
        let cells: Vec<String> = rec.iter().map(|s| s.to_string()).collect();
        let formulas = cells.iter().map(|c| c.starts_with('=')).collect();
        rows.push(TableRow { number: i + 1, cells, formulas });
    }
    let headers = if opts.has_header && !rows.is_empty() {
        rows.remove(0).cells.into_iter().map(|h| h.trim().to_string()).collect()
    } else {
        let n = rows.iter().map(|r| r.cells.len()).max().unwrap_or(0);
        (1..=n).map(|i| format!("Cột {i}")).collect()
    };
    Ok(Table { source: path.to_path_buf(), sheet: None, headers, rows, encoding: enc.into() })
}

pub fn sheet_names(path: &Path) -> Result<Vec<String>, String> {
    let wb = open_workbook_auto(path).map_err(|e| trs(format!("Không mở được bảng tính: {e}"), format!("Cannot open the spreadsheet: {e}")))?;
    Ok(wb.sheet_names().to_vec())
}

fn cell_text(d: &Data) -> String {
    match d {
        Data::Empty => String::new(),
        Data::String(s) => s.clone(),
        Data::Int(i) => i.to_string(),
        Data::Float(f) => template::trim_float(*f),
        Data::Bool(b) => if *b { "TRUE".into() } else { "FALSE".into() },
        Data::DateTime(dt) => match dt.as_datetime() {
            Some(x) => {
                if x.time() == chrono::NaiveTime::MIN {
                    x.format("%Y-%m-%d").to_string()
                } else {
                    x.format("%Y-%m-%d %H-%M-%S").to_string()
                }
            }
            None => dt.as_f64().to_string(),
        },
        Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
        Data::Error(e) => format!("#{e:?}"),
    }
}

/// Read one sheet. `header_row` is 1-based within the used range.
pub fn read_sheet(path: &Path, sheet: &str, header_row: usize) -> Result<Table, String> {
    let mut wb = open_workbook_auto(path).map_err(|e| trs(format!("Không mở được bảng tính: {e}"), format!("Cannot open the spreadsheet: {e}")))?;
    let range = wb.worksheet_range(sheet).map_err(|e| trs(format!("Không đọc được sheet “{sheet}”: {e}"), format!("Cannot read the sheet “{sheet}”: {e}")))?;
    let formulas = wb.worksheet_formula(sheet).ok();
    let (start_row, start_col) = range.start().unwrap_or((0, 0));
    let mut rows = Vec::new();
    for (ri, r) in range.rows().enumerate() {
        let abs_row = start_row + ri as u32;
        let cells: Vec<String> = r.iter().map(cell_text).collect();
        let f: Vec<bool> = (0..r.len())
            .map(|ci| {
                formulas
                    .as_ref()
                    .and_then(|fr| fr.get_value((abs_row, start_col + ci as u32)))
                    .map(|s| !s.is_empty())
                    .unwrap_or(false)
            })
            .collect();
        rows.push(TableRow { number: abs_row as usize + 1, cells, formulas: f });
    }
    let hr = header_row.max(1) - 1;
    let headers = if hr < rows.len() {
        let h = rows.remove(hr);
        rows.drain(..hr);
        h.cells.into_iter().enumerate().map(|(i, c)| if c.trim().is_empty() { format!("Cột {}", i + 1) } else { c.trim().to_string() }).collect()
    } else {
        Vec::new()
    };
    rows.retain(|r| r.cells.iter().any(|c| !c.trim().is_empty()));
    Ok(Table { source: path.to_path_buf(), sheet: Some(sheet.to_string()), headers, rows, encoding: "XLSX".into() })
}

pub fn is_spreadsheet(path: &Path) -> bool {
    matches!(path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(), Some("xlsx" | "xlsm" | "xls" | "xlsb" | "ods"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MatchBy {
    #[default]
    RelativePath,
    FileName,
    BaseName,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TargetBy {
    Column(usize),
    Template(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MappingConfig {
    pub key_column: usize,
    pub match_by: MatchBy,
    pub target: TargetBy,
    pub keep_extension: bool,
    pub allow_formulas: bool,
    pub case_sensitive: bool,
}

impl Default for MappingConfig {
    fn default() -> Self {
        MappingConfig { key_column: 0, match_by: MatchBy::RelativePath, target: TargetBy::Column(1), keep_extension: true, allow_formulas: false, case_sensitive: false }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowStatus {
    Ok,
    NotFound,
    DuplicateKey,
    MultipleFiles,
    EmptyKey,
    EmptyTarget,
    Formula,
    DuplicateTarget,
    InvalidName,
    TemplateError,
}

impl RowStatus {
    pub fn code(self) -> &'static str {
        match self {
            RowStatus::Ok => "",
            RowStatus::NotFound => "MAP_NOT_FOUND",
            RowStatus::DuplicateKey => "MAP_DUPLICATE_KEY",
            RowStatus::MultipleFiles => "MAP_MULTIPLE_FILES",
            RowStatus::EmptyKey => "MAP_EMPTY_KEY",
            RowStatus::EmptyTarget => "MAP_EMPTY_TARGET",
            RowStatus::Formula => "MAP_FORMULA_BLOCKED",
            RowStatus::DuplicateTarget => "MAP_DUPLICATE_TARGET",
            RowStatus::InvalidName => "MAP_INVALID_NAME",
            RowStatus::TemplateError => "MAP_TEMPLATE_ERROR",
        }
    }
    pub fn is_error(self) -> bool {
        self != RowStatus::Ok
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RowResult {
    pub row: usize,
    pub key: String,
    pub file: Option<u64>,
    pub file_rel: Option<String>,
    pub proposed: Option<String>,
    pub status: RowStatus,
    pub vi: String,
    pub en: String,
}

#[derive(Debug, Clone, Default)]
pub struct MappingOutput {
    pub rows: Vec<RowResult>,
    /// New name per matched file (only rows with status Ok).
    pub targets: HashMap<u64, (String, usize)>,
    /// Files that are blocked by a mapping problem.
    pub file_errors: HashMap<u64, (&'static str, String, String)>,
}

impl MappingOutput {
    pub fn count(&self, s: RowStatus) -> usize {
        self.rows.iter().filter(|r| r.status == s).count()
    }
}

fn norm_key(s: &str, case_sensitive: bool) -> String {
    let t = s.trim().replace('/', "\\");
    let t = t.trim_start_matches(".\\").trim_start_matches('\\').to_string();
    if case_sensitive { t } else { names::fold(&t) }
}

fn file_key(f: &FileEntry, by: MatchBy, cs: bool) -> String {
    let raw = match by {
        MatchBy::RelativePath => f.rel_path(),
        MatchBy::FileName => f.name(),
        MatchBy::BaseName => f.parts().stem,
    };
    norm_key(&raw, cs)
}

pub fn run(files: &[FileEntry], table: &Table, cfg: &MappingConfig, meta: &HashMap<u64, MetadataRecord>, policy: TimePolicy) -> MappingOutput {
    let mut out = MappingOutput::default();
    let mut file_index: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, f) in files.iter().enumerate() {
        file_index.entry(file_key(f, cfg.match_by, cfg.case_sensitive)).or_default().push(i);
    }
    let mut key_rows: HashMap<String, usize> = HashMap::new();
    for r in &table.rows {
        let k = norm_key(r.cells.get(cfg.key_column).map(|s| s.as_str()).unwrap_or(""), cfg.case_sensitive);
        if !k.is_empty() {
            *key_rows.entry(k).or_default() += 1;
        }
    }
    let tpl = match &cfg.target {
        TargetBy::Template(t) => Some(template::parse(t)),
        _ => None,
    };
    for r in &table.rows {
        let raw_key = r.cells.get(cfg.key_column).cloned().unwrap_or_default();
        let k = norm_key(&raw_key, cfg.case_sensitive);
        let mut res = RowResult { row: r.number, key: raw_key.clone(), file: None, file_rel: None, proposed: None, status: RowStatus::Ok, vi: String::new(), en: String::new() };
        let set = |res: &mut RowResult, s: RowStatus, vi: String, en: String| {
            res.status = s;
            res.vi = vi;
            res.en = en;
        };
        if k.is_empty() {
            set(&mut res, RowStatus::EmptyKey, "Ô khoá trống".into(), "Key cell is empty".into());
            out.rows.push(res);
            continue;
        }
        if !cfg.allow_formulas && r.formulas.iter().any(|f| *f) {
            set(&mut res, RowStatus::Formula, "Dòng có công thức — bị chặn theo mặc định".into(), "Row contains a formula — blocked by default".into());
        } else if key_rows.get(&k).copied().unwrap_or(0) > 1 {
            set(&mut res, RowStatus::DuplicateKey, format!("Khoá “{raw_key}” xuất hiện ở nhiều dòng"), format!("Key “{raw_key}” appears on several rows"));
        }
        let matches = file_index.get(&k).cloned().unwrap_or_default();
        match matches.len() {
            0 => {
                if res.status == RowStatus::Ok {
                    set(&mut res, RowStatus::NotFound, "Không tìm thấy file khớp".into(), "No matching file".into());
                }
            }
            1 => {
                let f = &files[matches[0]];
                res.file = Some(f.id);
                res.file_rel = Some(f.rel_path());
            }
            n => {
                if res.status == RowStatus::Ok {
                    set(&mut res, RowStatus::MultipleFiles, format!("{n} file cùng khớp khoá — hãy ghép theo đường dẫn tương đối"), format!("{n} files match this key — match by relative path"));
                }
                for &i in &matches {
                    out.file_errors.insert(files[i].id, ("MAP_MULTIPLE_FILES", "Nhiều file trùng một khoá".into(), "Several files share one key".into()));
                }
            }
        }
        if res.status == RowStatus::Ok {
            let f = &files[matches[0]];
            let row_map: HashMap<String, String> = table.headers.iter().cloned().zip(r.cells.iter().cloned()).collect();
            let name = match (&cfg.target, &tpl) {
                (TargetBy::Column(c), _) => Ok(r.cells.get(*c).cloned().unwrap_or_default().trim().to_string()),
                (TargetBy::Template(_), Some(Ok(t))) => {
                    let ctx = FileCtx { entry: f, meta: meta.get(&f.id), table: Some(&row_map) };
                    let lk = |key: &str| crate::rules::lookup(&ctx, key);
                    match t.render(&lk, 1, policy).0 {
                        Ok(s) => Ok(s),
                        Err(e) => Err((RowStatus::TemplateError, e.message_vi(), e.message_en())),
                    }
                }
                (TargetBy::Template(_), Some(Err(e))) => Err((RowStatus::TemplateError, e.vi.clone(), e.en.clone())),
                _ => Err((RowStatus::TemplateError, "Thiếu công thức".into(), "Missing formula".into())),
            };
            let _ = MissingPolicy::Error;
            match name {
                Err((s, vi, en)) => set(&mut res, s, vi, en),
                Ok(n) if n.is_empty() => set(&mut res, RowStatus::EmptyTarget, "Ô tên mới trống".into(), "New name cell is empty".into()),
                Ok(mut n) => {
                    if cfg.keep_extension && !f.is_dir {
                        if let Some(ext) = f.parts().ext {
                            let suffix = format!(".{}", ext.to_lowercase());
                            if !n.to_lowercase().ends_with(&suffix) {
                                n = format!("{n}.{ext}");
                            }
                        }
                    }
                    match names::validate_component(&n) {
                        Err(issue) => set(&mut res, RowStatus::InvalidName, issue.message_vi(), issue.message_en()),
                        Ok(()) => res.proposed = Some(n),
                    }
                }
            }
        }
        if res.status.is_error() {
            if let Some(id) = res.file {
                out.file_errors.entry(id).or_insert((res.status.code(), res.vi.clone(), res.en.clone()));
            }
        }
        out.rows.push(res);
    }
    // two rows → same target in the same folder
    let mut by_target: HashMap<String, Vec<usize>> = HashMap::new();
    let pos: HashMap<u64, usize> = files.iter().enumerate().map(|(i, f)| (f.id, i)).collect();
    for (i, r) in out.rows.iter().enumerate() {
        if let (RowStatus::Ok, Some(id), Some(n)) = (r.status, r.file, &r.proposed) {
            let parent = files[pos[&id]].parent().to_path_buf();
            by_target.entry(names::fold_path(&parent.join(n))).or_default().push(i);
        }
    }
    for idxs in by_target.values().filter(|v| v.len() > 1) {
        let rows: Vec<String> = idxs.iter().map(|&i| out.rows[i].row.to_string()).collect();
        for &i in idxs {
            let r = &mut out.rows[i];
            r.status = RowStatus::DuplicateTarget;
            r.vi = format!("Trùng tên đích · dòng {}", rows.join(", "));
            r.en = format!("Duplicate target · rows {}", rows.join(", "));
            if let Some(id) = r.file {
                out.file_errors.insert(id, ("MAP_DUPLICATE_TARGET", r.vi.clone(), r.en.clone()));
            }
        }
    }
    for r in &out.rows {
        if let (RowStatus::Ok, Some(id), Some(n)) = (r.status, r.file, &r.proposed) {
            if !out.file_errors.contains_key(&id) {
                out.targets.insert(id, (n.clone(), r.row));
            }
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReportRow {
    pub original_path: String,
    pub original_name: String,
    pub proposed_path: String,
    pub proposed_name: String,
    pub source_row: Option<usize>,
    pub status: String,
    pub error_code: String,
    pub reason: String,
}

pub const REPORT_HEADERS: [&str; 8] = ["OriginalPath", "OriginalName", "ProposedPath", "ProposedName", "SourceRow", "Status", "ErrorCode", "Reason"];

fn report_cells(r: &ReportRow) -> [String; 8] {
    [
        r.original_path.clone(),
        r.original_name.clone(),
        r.proposed_path.clone(),
        r.proposed_name.clone(),
        r.source_row.map(|x| x.to_string()).unwrap_or_default(),
        r.status.clone(),
        r.error_code.clone(),
        r.reason.clone(),
    ]
}

/// CSV report (UTF-8 with BOM so Excel shows Vietnamese correctly).
pub fn write_report_csv(path: &Path, rows: &[ReportRow]) -> Result<(), String> {
    let mut buf: Vec<u8> = vec![0xEF, 0xBB, 0xBF];
    {
        let mut w = csv::Writer::from_writer(&mut buf);
        w.write_record(REPORT_HEADERS).map_err(|e| e.to_string())?;
        for r in rows {
            w.write_record(report_cells(r)).map_err(|e| e.to_string())?;
        }
        w.flush().map_err(|e| e.to_string())?;
    }
    std::fs::write(path, buf).map_err(|e| e.to_string())
}

pub fn write_report_xlsx(path: &Path, rows: &[ReportRow]) -> Result<(), String> {
    let mut wb = rust_xlsxwriter::Workbook::new();
    let ws = wb.add_worksheet();
    let bold = rust_xlsxwriter::Format::new().set_bold();
    for (c, h) in REPORT_HEADERS.iter().enumerate() {
        ws.write_string_with_format(0, c as u16, *h, &bold).map_err(|e| e.to_string())?;
    }
    for (i, r) in rows.iter().enumerate() {
        for (c, v) in report_cells(r).iter().enumerate() {
            ws.write_string(i as u32 + 1, c as u16, v).map_err(|e| e.to_string())?;
        }
    }
    wb.save(path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fe(id: u64, rel: &str) -> FileEntry {
        let root = PathBuf::from("C:\\root");
        FileEntry::new(id, root.join(rel), root, false, 1, None, None)
    }

    fn table(rows: &[&[&str]]) -> Table {
        Table {
            source: PathBuf::new(),
            sheet: None,
            headers: vec!["Key".into(), "New".into(), "Ma".into()],
            rows: rows.iter().enumerate().map(|(i, r)| TableRow { number: i + 2, cells: r.iter().map(|s| s.to_string()).collect(), formulas: vec![false; r.len()] }).collect(),
            encoding: "t".into(),
        }
    }

    #[test]
    fn exact_matching_and_checks() {
        let files = vec![fe(1, "Ngày 1\\IMG_001.jpg"), fe(2, "Ngày 2\\IMG_001.jpg"), fe(3, "IMG_002.jpg"), fe(4, "IMG_003.jpg")];
        let t = table(&[
            &["Ngày 1/IMG_001.jpg", "SP-0001", "0001"],
            &["ngày 2\\img_001.JPG", "SP-0002", "0002"],
            &["IMG_002.jpg", "SP-0001", "x"],
            &["IMG_404.jpg", "A", "x"],
            &["IMG_003.jpg", "", "x"],
            &["", "Z", "x"],
        ]);
        let out = run(&files, &t, &MappingConfig::default(), &HashMap::new(), TimePolicy::AsRecorded);
        assert_eq!(out.rows[0].status, RowStatus::Ok);
        assert_eq!(out.rows[0].proposed.as_deref(), Some("SP-0001.jpg"));
        assert_eq!(out.rows[1].status, RowStatus::Ok, "case-insensitive path match");
        // row 0 and row 2 both → SP-0001.jpg but in different folders: not a duplicate
        assert_eq!(out.rows[2].status, RowStatus::Ok);
        assert_eq!(out.rows[3].status, RowStatus::NotFound);
        assert_eq!(out.rows[4].status, RowStatus::EmptyTarget);
        assert_eq!(out.rows[5].status, RowStatus::EmptyKey);
        assert_eq!(out.targets.len(), 3);
    }

    #[test]
    fn same_name_in_two_folders_by_file_name_is_ambiguous() {
        let files = vec![fe(1, "a\\IMG_001.jpg"), fe(2, "b\\IMG_001.jpg")];
        let t = table(&[&["IMG_001.jpg", "X", ""]]);
        let cfg = MappingConfig { match_by: MatchBy::FileName, ..Default::default() };
        let out = run(&files, &t, &cfg, &HashMap::new(), TimePolicy::AsRecorded);
        assert_eq!(out.rows[0].status, RowStatus::MultipleFiles);
        assert!(out.targets.is_empty());
        assert_eq!(out.file_errors.len(), 2);
    }

    #[test]
    fn duplicate_key_and_target_and_formula() {
        let files = vec![fe(1, "a.jpg"), fe(2, "b.jpg"), fe(3, "c.jpg")];
        let mut t = table(&[&["a.jpg", "X", ""], &["a.jpg", "Y", ""], &["b.jpg", "Same", ""], &["c.jpg", "same", ""]]);
        let out = run(&files, &t, &MappingConfig::default(), &HashMap::new(), TimePolicy::AsRecorded);
        assert_eq!(out.rows[0].status, RowStatus::DuplicateKey);
        assert_eq!(out.rows[1].status, RowStatus::DuplicateKey);
        assert_eq!(out.rows[2].status, RowStatus::DuplicateTarget);
        assert_eq!(out.rows[3].status, RowStatus::DuplicateTarget);
        t.rows[2].formulas[1] = true;
        let out = run(&files, &t, &MappingConfig::default(), &HashMap::new(), TimePolicy::AsRecorded);
        assert_eq!(out.rows[2].status, RowStatus::Formula);
        let out = run(&files, &t, &MappingConfig { allow_formulas: true, ..Default::default() }, &HashMap::new(), TimePolicy::AsRecorded);
        assert_eq!(out.rows[2].status, RowStatus::DuplicateTarget);
    }

    #[test]
    fn template_target_keeps_leading_zeros() {
        let files = vec![fe(1, "IMG_0420.JPG")];
        let t = table(&[&["IMG_0420.JPG", "", "0007"]]);
        let cfg = MappingConfig { target: TargetBy::Template("SP-{Table.Ma}_{File.BaseName}".into()), ..Default::default() };
        let out = run(&files, &t, &cfg, &HashMap::new(), TimePolicy::AsRecorded);
        assert_eq!(out.rows[0].proposed.as_deref(), Some("SP-0007_IMG_0420.JPG"));
    }

    #[test]
    fn csv_encodings_and_delimiters() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.csv");
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend("Mã;Tên\n0001;Nón lá\n0002;\"Áo; dài\"\n".as_bytes());
        std::fs::write(&p, bytes).unwrap();
        let t = read_csv(&p, CsvOptions::default()).unwrap();
        assert_eq!(t.headers, vec!["Mã", "Tên"]);
        assert_eq!(t.rows[0].cells, vec!["0001", "Nón lá"]);
        assert_eq!(t.rows[1].cells[1], "Áo; dài");
        assert_eq!(t.encoding, "UTF-8 (BOM)");
        let p2 = d.path().join("b.csv");
        let (enc, _, _) = encoding_rs::WINDOWS_1258.encode("Ma,Ten\n1,Huê\n");
        std::fs::write(&p2, &enc).unwrap();
        let t2 = read_csv(&p2, CsvOptions::default()).unwrap();
        assert!(t2.encoding.contains("1258"));
        assert_eq!(t2.rows[0].cells[1], "Huê");
    }

    #[test]
    fn xlsx_roundtrip_text_codes_and_formulas() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("t.xlsx");
        let mut wb = rust_xlsxwriter::Workbook::new();
        let ws = wb.add_worksheet().set_name("Sản phẩm").unwrap();
        ws.write_string(0, 0, "Ma").unwrap();
        ws.write_string(0, 1, "Ten").unwrap();
        ws.write_string(1, 0, "0001").unwrap();
        ws.write_string(1, 1, "Nón").unwrap();
        ws.write_number(2, 0, 2.0).unwrap();
        ws.write_formula(2, 1, "=A3&\"x\"").unwrap();
        wb.save(&p).unwrap();
        assert_eq!(sheet_names(&p).unwrap(), vec!["Sản phẩm"]);
        let t = read_sheet(&p, "Sản phẩm", 1).unwrap();
        assert_eq!(t.headers, vec!["Ma", "Ten"]);
        assert_eq!(t.rows[0].cells[0], "0001");
        assert_eq!(t.rows[1].cells[0], "2");
        assert!(t.rows[1].formulas[1]);
        assert!(!t.rows[0].formulas[0]);
        assert_eq!(t.rows[0].number, 2);
    }

    #[test]
    fn reports() {
        let d = tempfile::tempdir().unwrap();
        let rows = vec![ReportRow { original_path: "C:\\a.jpg".into(), original_name: "a.jpg".into(), proposed_path: "C:\\b.jpg".into(), proposed_name: "b.jpg".into(), source_row: Some(2), status: "Hợp lệ".into(), error_code: String::new(), reason: String::new() }];
        write_report_csv(&d.path().join("r.csv"), &rows).unwrap();
        write_report_xlsx(&d.path().join("r.xlsx"), &rows).unwrap();
        let t = read_csv(&d.path().join("r.csv"), CsvOptions::default()).unwrap();
        assert_eq!(t.headers[0], "OriginalPath");
        assert_eq!(t.rows[0].cells[5], "Hợp lệ");
        assert_eq!(read_sheet(&d.path().join("r.xlsx"), "Sheet1", 1).unwrap().rows.len(), 1);
    }
}
