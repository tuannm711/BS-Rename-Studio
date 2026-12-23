//! Preset library: built-in presets plus user presets stored as JSON
//! (`%APPDATA%\SmartRename\presets\*.json`). Choosing a preset only loads its
//! rules; it never renames anything by itself.

use crate::lang::{tr, trs};
use crate::model::FileKind;
use crate::rules::{CaseMode, Condition, ExtMode, MissingPolicy, MoveBase, NumPos, Rule, RuleKind, Target, UnicodeForm};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Category {
    Image,
    Audio,
    Video,
    Document,
    Excel,
    #[default]
    Folder,
}

impl Category {
    pub const ALL: [Category; 6] = [Category::Image, Category::Audio, Category::Video, Category::Document, Category::Excel, Category::Folder];
    pub fn label_vi(self) -> &'static str {
        match self {
            Category::Image => "Ảnh",
            Category::Audio => "Nhạc",
            Category::Video => "Video",
            Category::Document => "Tài liệu",
            Category::Excel => "Excel",
            Category::Folder => "Thư mục",
        }
    }
    pub fn label_en(self) -> &'static str {
        match self {
            Category::Image => "Images",
            Category::Audio => "Music",
            Category::Video => "Video",
            Category::Document => "Documents",
            Category::Excel => "Excel",
            Category::Folder => "Folders",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub category: Category,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub builtin: bool,
    pub rules: Vec<Rule>,
}

impl Preset {
    /// Metadata keys the preset needs (shown as "Cần có").
    pub fn requires(&self) -> Vec<String> {
        let mut v = Vec::new();
        for r in &self.rules {
            if let RuleKind::Template { expr, .. } | RuleKind::MoveTo { folder: expr, .. } = &r.kind {
                if let Ok(t) = crate::template::parse(expr) {
                    for k in t.keys() {
                        if !v.contains(&k) {
                            v.push(k);
                        }
                    }
                }
            }
            if !r.condition.requires_field.is_empty() && !v.contains(&r.condition.requires_field) {
                v.push(r.condition.requires_field.clone());
            }
        }
        v
    }

    pub fn summary(&self) -> String {
        for r in &self.rules {
            if let RuleKind::Template { expr, .. } | RuleKind::MoveTo { folder: expr, .. } = &r.kind {
                return expr.clone();
            }
        }
        self.rules.iter().map(|r| r.title()).collect::<Vec<_>>().join(" · ")
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(trs(format!("schemaVersion {} không được hỗ trợ (cần {SCHEMA_VERSION})", self.schema_version), format!("Preset format {} is not supported (needs {SCHEMA_VERSION})", self.schema_version)));
        }
        if self.name.trim().is_empty() {
            return Err(tr("Mẫu thiếu tên", "The preset has no name").into());
        }
        if self.rules.is_empty() {
            return Err(trs(format!("Mẫu “{}” không có quy tắc nào", self.name), format!("Preset “{}” has no rules", self.name)));
        }
        crate::rules::Compiled::new(&self.rules).map(|_| ()).map_err(|e| format!("Mẫu “{}”, quy tắc {}: {}", self.name, e.rule_index + 1, e.vi))
    }
}

fn tpl(expr: &str, missing: MissingPolicy) -> RuleKind {
    RuleKind::Template { expr: expr.into(), missing, counter_start: 1, counter_step: 1, reset_per_folder: false }
}

fn cond_kind(k: FileKind) -> Condition {
    Condition { kinds: vec![k], ..Default::default() }
}

/// Read a preset object. A newer format is refused by its version, before its
/// content can fail to parse for reasons nobody would understand.
fn from_value(v: serde_json::Value) -> Result<Preset, String> {
    if let Some(n) = v.get("schema_version").and_then(|n| n.as_u64()).filter(|n| *n > SCHEMA_VERSION as u64) {
        return Err(trs(format!("schemaVersion {n} không được hỗ trợ (cần {SCHEMA_VERSION}) — mẫu do phiên bản mới hơn tạo"), format!("Preset format {n} is not supported (needs {SCHEMA_VERSION}); it was made by a newer version")));
    }
    serde_json::from_value(v).map_err(|e| trs(format!("Sai cấu trúc mẫu: {e}"), format!("Not a valid preset: {e}")))
}

pub fn builtin() -> Vec<Preset> {
    let p = |id: &str, name: &str, cat: Category, desc: &str, rules: Vec<Rule>| Preset {
        schema_version: SCHEMA_VERSION,
        id: id.into(),
        name: name.into(),
        category: cat,
        description: desc.into(),
        favorite: false,
        builtin: true,
        rules,
    };
    vec![
        p(
            "sys.photo-date",
            tr("Ảnh theo ngày chụp", "Photos by date taken"),
            Category::Image,
            tr("Đặt tên ảnh theo ngày chụp trong EXIF, kèm số thứ tự. Ảnh thiếu EXIF dùng ngày sửa file.", "Names photos by the EXIF date taken, with a number. Photos without EXIF use the file date."),
            vec![
                Rule { condition: cond_kind(FileKind::Image), ..Rule::new(1, tpl("{Exif.DateTaken:yyyyMMdd|File.Modified}_{Counter:000}", MissingPolicy::Error)) },
                Rule::new(2, RuleKind::Extension { mode: ExtMode::Lower, value: String::new() }),
            ],
        ),
        p(
            "sys.photo-camera",
            tr("Ảnh: ngày + máy ảnh", "Photos: date + camera"),
            Category::Image,
            tr("Ngày chụp, giờ chụp và tên máy ảnh — hữu ích khi gộp ảnh từ nhiều máy.", "Date, time and camera model — useful when photos of several cameras come together."),
            vec![Rule { condition: cond_kind(FileKind::Image), ..Rule::new(1, tpl("{Exif.DateTaken:yyyyMMdd_HHmmss}_{Exif.CameraModel|\"NoCam\"}", MissingPolicy::KeepName)) }],
        ),
        p(
            "sys.photo-size",
            tr("Ảnh theo kích thước", "Photos by size"),
            Category::Image,
            tr("Thêm kích thước điểm ảnh vào sau tên gốc.", "Adds the size in pixels after the original name."),
            vec![Rule { condition: cond_kind(FileKind::Image), ..Rule::new(1, tpl("{File.BaseName}_{Image.Width}x{Image.Height}", MissingPolicy::KeepName)) }],
        ),
        p(
            "sys.photo-folders",
            tr("Xếp ảnh theo năm và tháng", "File photos by year and month"),
            Category::Image,
            tr("Chuyển ảnh vào thư mục Năm\\Tháng theo ngày chụp. Ảnh thiếu EXIF dùng ngày sửa file. Tên file giữ nguyên.", "Moves photos into Year\\Month by the date taken. Photos without EXIF use the file date. Names stay as they are."),
            vec![Rule { condition: cond_kind(FileKind::Image), ..Rule::new(1, RuleKind::default_move_to()) }],
        ),
        p(
            "sys.audio-folders",
            tr("Xếp nhạc theo nghệ sĩ và album", "File music by artist and album"),
            Category::Audio,
            tr("Chuyển bài hát vào thư mục Nghệ sĩ\\Album. Bài thiếu tag ở lại thư mục cũ.", "Moves songs into Artist\\Album. Songs without tags stay where they are."),
            vec![Rule {
                condition: cond_kind(FileKind::Audio),
                ..Rule::new(1, RuleKind::MoveTo { folder: r"{Audio.AlbumArtist|Audio.Artist}\{Audio.Album}".into(), base: MoveBase::ScanRoot, missing: MissingPolicy::KeepName })
            }],
        ),
        p(
            "sys.audio-artist",
            tr("Nhạc: Nghệ sĩ – Bài hát", "Music: Artist – Title"),
            Category::Audio,
            tr("Tên bài theo tag: nghệ sĩ và tên bài.", "Names from the tags: artist and title."),
            vec![Rule { condition: cond_kind(FileKind::Audio), ..Rule::new(1, tpl("{Audio.Artist} - {Audio.Title}", MissingPolicy::KeepName)) }],
        ),
        p(
            "sys.audio-track",
            tr("Nhạc: số bài + tên bài", "Music: track + title"),
            Category::Audio,
            tr("Số thứ tự trong album (2 chữ số) và tên bài.", "Track number (2 digits) and title."),
            vec![Rule { condition: cond_kind(FileKind::Audio), ..Rule::new(1, tpl("{Audio.Track:00} {Audio.Title}", MissingPolicy::KeepName)) }],
        ),
        p(
            "sys.video-res",
            tr("Video theo độ phân giải", "Videos by resolution"),
            Category::Video,
            tr("Độ phân giải đặt trước tên gốc.", "The resolution in front of the original name."),
            vec![Rule { condition: cond_kind(FileKind::Video), ..Rule::new(1, tpl("{Video.Width}x{Video.Height}_{File.BaseName}", MissingPolicy::KeepName)) }],
        ),
        p(
            "sys.video-date",
            tr("Video theo ngày quay", "Videos by recording date"),
            Category::Video,
            tr("Ngày tạo ghi trong container (UTC) hoặc ngày sửa file.", "The creation date in the container (UTC), or the file date."),
            vec![Rule { condition: cond_kind(FileKind::Video), ..Rule::new(1, tpl("{Video.Created:yyyyMMdd_HHmmss|File.Modified}", MissingPolicy::Error)) }],
        ),
        p(
            "sys.pdf-author",
            tr("PDF theo tác giả", "PDFs by author"),
            Category::Document,
            tr("Tác giả và tiêu đề từ thông tin tài liệu PDF.", "Author and title from the PDF document information."),
            vec![Rule { condition: cond_kind(FileKind::Pdf), ..Rule::new(1, tpl("{Pdf.Author}_{Pdf.Title}", MissingPolicy::KeepName)) }],
        ),
        p(
            "sys.office-title",
            tr("Office theo tiêu đề", "Office files by title"),
            Category::Document,
            tr("Tiêu đề tài liệu Word/Excel/PowerPoint, giữ tên gốc nếu trống.", "Title of the Word/Excel/PowerPoint document; keeps the name if it is empty."),
            vec![Rule { condition: cond_kind(FileKind::Office), ..Rule::new(1, tpl("{Office.Title}", MissingPolicy::KeepName)) }],
        ),
        p(
            "sys.excel-code",
            tr("Mã sản phẩm từ Excel", "Product codes from Excel"),
            Category::Excel,
            tr("Dùng cùng màn Ghép Excel/CSV: mã và tên từ bảng tính.", "For the Excel/CSV mapping screen: code and name from a table."),
            vec![Rule::new(1, tpl("{Table.Ma}_{Table.Ten}", MissingPolicy::Error))],
        ),
        p(
            "sys.clean-downloads",
            tr("Dọn tên file tải về", "Clean up downloads"),
            Category::Folder,
            tr("Bỏ dấu, chữ thường, khoảng trắng thành gạch nối.", "No accents, lower case, spaces become hyphens."),
            vec![
                Rule::new(1, RuleKind::Normalize { unicode: UnicodeForm::Nfc, strip_diacritics: true, collapse_spaces: true, trim: true, space_to: "-".into(), sanitize: true, replacement: "-".into() }),
                Rule::new(2, RuleKind::Case { mode: CaseMode::Lower, target: Target::Full }),
            ],
        ),
        p(
            "sys.number-folder",
            tr("Đánh số theo thư mục", "Number by folder"),
            Category::Folder,
            tr("Tên thư mục cha + số thứ tự, đếm lại trong mỗi thư mục.", "Parent folder name + number, counted anew in each folder."),
            vec![Rule::new(1, RuleKind::Template { expr: "{File.Parent}_{Counter:000}".into(), missing: MissingPolicy::Error, counter_start: 1, counter_step: 1, reset_per_folder: true })],
        ),
        p(
            "sys.prefix-number",
            tr("Số thứ tự đứng trước", "Number in front"),
            Category::Folder,
            tr("Thêm 001_, 002_… trước tên hiện có.", "Adds 001_, 002_… in front of the name."),
            vec![Rule::new(1, RuleKind::Numbering { start: 1, step: 1, width: 3, position: NumPos::Prefix, separator: "_".into(), reset_per_folder: false })],
        ),
        p(
            "sys.title-case",
            tr("Viết hoa chữ đầu", "Title case"),
            Category::Folder,
            tr("Chuẩn hoá khoảng trắng và viết hoa chữ cái đầu mỗi từ.", "Tidies spaces and capitalises every word."),
            vec![
                Rule::new(1, RuleKind::Normalize { unicode: UnicodeForm::Nfc, strip_diacritics: false, collapse_spaces: true, trim: true, space_to: String::new(), sanitize: true, replacement: "_".into() }),
                Rule::new(2, RuleKind::Case { mode: CaseMode::Title, target: Target::Stem }),
            ],
        ),
    ]
}

pub fn presets_dir() -> PathBuf {
    let d = crate::app_data_dir().join("presets");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn safe_file(id: &str) -> String {
    id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '.' { c } else { '_' }).collect()
}

/// Load user presets; broken files are reported, not fatal.
pub fn load_user(dir: &Path) -> (Vec<Preset>, Vec<String>) {
    let mut out = Vec::new();
    let mut errors = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some("json") {
                continue;
            }
            match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|s| serde_json::from_str(&s).map_err(|e| e.to_string())).and_then(from_value) {
                Ok(mut pr) => match pr.validate() {
                    Ok(()) => {
                        pr.builtin = false;
                        out.push(pr)
                    }
                    Err(e) => errors.push(format!("{}: {e}", p.display())),
                },
                Err(e) => errors.push(format!("{}: {e}", p.display())),
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    (out, errors)
}

pub fn save_user(dir: &Path, p: &Preset) -> Result<(), String> {
    p.validate()?;
    let mut p = p.clone();
    p.builtin = false;
    let json = serde_json::to_string_pretty(&p).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{}.json", safe_file(&p.id)));
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

pub fn delete_user(dir: &Path, id: &str) -> Result<(), String> {
    std::fs::remove_file(dir.join(format!("{}.json", safe_file(id)))).map_err(|e| e.to_string())
}

/// Import: accepts one preset object or an array. Every preset is validated.
pub fn import_json(text: &str) -> Result<Vec<Preset>, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| trs(format!("JSON không hợp lệ: {e}"), format!("Invalid JSON: {e}")))?;
    let list: Vec<Preset> = match v {
        serde_json::Value::Array(a) => a.into_iter().map(from_value).collect::<Result<_, _>>()?,
        one => vec![from_value(one)?],
    };
    for p in &list {
        p.validate()?;
    }
    Ok(list
        .into_iter()
        .map(|mut p| {
            p.builtin = false;
            if p.id.starts_with("sys.") {
                p.id = format!("user.{}", &p.id[4..]);
            }
            p
        })
        .collect())
}

pub fn export_json(presets: &[Preset]) -> String {
    if presets.len() == 1 {
        serde_json::to_string_pretty(&presets[0]).unwrap_or_default()
    } else {
        serde_json::to_string_pretty(presets).unwrap_or_default()
    }
}

pub fn new_id() -> String {
    format!("user.{}", chrono::Local::now().format("%Y%m%d%H%M%S%3f"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtins_are_valid() {
        for p in builtin() {
            p.validate().unwrap();
        }
        assert!(builtin().iter().find(|p| p.id == "sys.photo-date").unwrap().requires().contains(&"Exif.DateTaken".to_string()));
    }

    #[test]
    fn import_export_roundtrip() {
        let b = builtin();
        let json = export_json(&b[..2]);
        let back = import_json(&json).unwrap();
        assert_eq!(back.len(), 2);
        assert!(back[0].id.starts_with("user."));
        assert!(!back[0].builtin);
        assert!(import_json("{\"schema_version\":2}").is_err());
        let mut bad = b[0].clone();
        bad.schema_version = 9;
        assert!(import_json(&serde_json::to_string(&bad).unwrap()).unwrap_err().contains("schemaVersion"));
    }

    #[test]
    fn save_load_delete() {
        let d = tempfile::tempdir().unwrap();
        let mut p = builtin()[0].clone();
        p.id = new_id();
        p.name = "Của tôi".into();
        save_user(d.path(), &p).unwrap();
        std::fs::write(d.path().join("broken.json"), "{").unwrap();
        let (list, errs) = load_user(d.path());
        assert_eq!(list.len(), 1);
        assert_eq!(errs.len(), 1);
        delete_user(d.path(), &p.id).unwrap();
        assert!(load_user(d.path()).0.is_empty());
    }
}
