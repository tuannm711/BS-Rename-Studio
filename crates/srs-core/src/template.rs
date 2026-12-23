//! Name template language.
//!
//! Syntax (product-defined, version 1):
//!
//! ```text
//! template := (literal | "{{" | "}}" | token)*
//! token    := "{" alt ("|" alt)* "}"
//! alt      := key [":" format] | '"' text '"' | bare-text
//! key      := Namespace "." Key | "Counter"
//! ```
//!
//! - `{Exif.DateTaken:yyyyMMdd}` formats a date;
//! - `{Exif.DateTaken:yyyyMMdd|File.Modified}` falls back to another field
//!   (which reuses the primary format when it has none);
//! - `{Audio.Track:00|"xx"}` falls back to a literal;
//! - `{{` and `}}` produce literal braces.
//!
//! The template is parsed into an AST once and evaluated per file; there is no
//! string substitution and nothing is ever executed.

use crate::lang::tr;
use crate::metadata::MetaValue;
use chrono::{DateTime, Datelike, FixedOffset, Local, NaiveDateTime, TimeZone, Timelike, Utc};
use serde::{Deserialize, Serialize};

pub const SYNTAX_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Lit(String),
    Tok(Token),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub alts: Vec<Alt>,
    /// Byte range of the token in the source, braces included.
    pub span: (usize, usize),
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Alt {
    Key { key: String, format: Option<String> },
    Lit(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    pub parts: Vec<Part>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateError {
    pub code: &'static str,
    pub pos: usize,
    pub vi: String,
    pub en: String,
}

impl std::fmt::Display for TemplateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} (vị trí {})", self.vi, self.pos)
    }
}

/// How dates that carry a time-zone offset are shown. Dates without an offset
/// are always shown exactly as recorded and flagged "không rõ múi giờ".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TimePolicy {
    #[default]
    AsRecorded,
    Local,
    Utc,
}

/// Every key the template language knows, with a short Vietnamese/English label.
/// `Table.*` keys are dynamic (column names) and are not listed here.
pub const KEYS: &[(&str, &str, &str)] = &[
    ("File.Name", "Tên đầy đủ", "Full name"),
    ("File.BaseName", "Tên không đuôi", "Base name"),
    ("File.Ext", "Phần mở rộng", "Extension"),
    ("File.Parent", "Thư mục cha", "Parent folder"),
    ("File.RelativeDir", "Thư mục tương đối", "Relative folder"),
    ("File.Size", "Kích thước (byte)", "Size (bytes)"),
    ("File.Modified", "Ngày sửa (giờ máy)", "Modified (local)"),
    ("File.ModifiedUtc", "Ngày sửa (UTC)", "Modified (UTC)"),
    ("File.Created", "Ngày tạo trên Windows", "Created (Windows)"),
    ("Exif.DateTaken", "Ngày chụp gốc", "Date taken (original)"),
    ("Exif.DateDigitized", "Ngày số hoá", "Date digitized"),
    ("Exif.DateModified", "Ngày sửa trong EXIF", "EXIF modify date"),
    ("Exif.CameraMake", "Hãng máy", "Camera make"),
    ("Exif.CameraModel", "Máy ảnh", "Camera model"),
    ("Exif.LensModel", "Ống kính", "Lens"),
    ("Exif.Iso", "ISO", "ISO"),
    ("Exif.FNumber", "Khẩu độ", "Aperture"),
    ("Exif.ExposureTime", "Tốc độ chụp", "Exposure time"),
    ("Exif.FocalLength", "Tiêu cự (mm)", "Focal length (mm)"),
    ("Exif.Orientation", "Hướng ảnh", "Orientation"),
    ("Exif.GpsLat", "Vĩ độ GPS", "GPS latitude"),
    ("Exif.GpsLon", "Kinh độ GPS", "GPS longitude"),
    ("Image.Width", "Chiều rộng ảnh", "Image width"),
    ("Image.Height", "Chiều cao ảnh", "Image height"),
    ("Audio.Artist", "Nghệ sĩ", "Artist"),
    ("Audio.AlbumArtist", "Nghệ sĩ album", "Album artist"),
    ("Audio.Album", "Album", "Album"),
    ("Audio.Title", "Tên bài", "Title"),
    ("Audio.Track", "Số bài", "Track"),
    ("Audio.Disc", "Số đĩa", "Disc"),
    ("Audio.Year", "Năm", "Year"),
    ("Audio.Genre", "Thể loại", "Genre"),
    ("Audio.Duration", "Thời lượng", "Duration"),
    ("Audio.Bitrate", "Bitrate (kbps)", "Bitrate (kbps)"),
    ("Audio.SampleRate", "Tần số mẫu (Hz)", "Sample rate (Hz)"),
    ("Video.Width", "Chiều rộng video", "Video width"),
    ("Video.Height", "Chiều cao video", "Video height"),
    ("Video.Duration", "Thời lượng video", "Video duration"),
    ("Video.Created", "Ngày tạo trong container", "Container creation date"),
    ("Video.Fps", "Số khung hình/giây", "Frame rate"),
    ("Pdf.Title", "Tiêu đề PDF", "PDF title"),
    ("Pdf.Author", "Tác giả PDF", "PDF author"),
    ("Pdf.Subject", "Chủ đề PDF", "PDF subject"),
    ("Pdf.Producer", "Phần mềm tạo PDF", "PDF producer"),
    ("Pdf.Pages", "Số trang", "Pages"),
    ("Pdf.Created", "Ngày tạo PDF", "PDF created"),
    ("Office.Title", "Tiêu đề", "Title"),
    ("Office.Author", "Tác giả", "Author"),
    ("Office.Subject", "Chủ đề", "Subject"),
    ("Office.Keywords", "Từ khoá", "Keywords"),
    ("Office.LastModifiedBy", "Người sửa cuối", "Last modified by"),
    ("Office.Company", "Công ty", "Company"),
    ("Office.Created", "Ngày tạo tài liệu", "Document created"),
    ("Office.Modified", "Ngày sửa tài liệu", "Document modified"),
    ("Office.Pages", "Số trang/slide", "Pages/slides"),
    ("Counter", "Số thứ tự", "Counter"),
];

pub fn is_known_key(key: &str) -> bool {
    key.starts_with("Table.") && key.len() > 6 || KEYS.iter().any(|(k, _, _)| *k == key)
}

fn looks_like_key(s: &str) -> bool {
    if s == "Counter" {
        return true;
    }
    match s.split_once('.') {
        Some((ns, k)) => {
            !k.is_empty()
                && matches!(ns, "File" | "Exif" | "Image" | "Audio" | "Video" | "Pdf" | "Office" | "Table")
                && k.chars().all(|c| c.is_alphanumeric() || c == '_' || c == ' ' || c == '-')
        }
        None => false,
    }
}

fn err(code: &'static str, pos: usize, vi: impl Into<String>, en: impl Into<String>) -> TemplateError {
    TemplateError { code, pos, vi: vi.into(), en: en.into() }
}

pub fn parse(src: &str) -> Result<Template, TemplateError> {
    let mut parts = Vec::new();
    let mut lit = String::new();
    let bytes: Vec<(usize, char)> = src.char_indices().collect();
    let mut i = 0;
    while i < bytes.len() {
        let (pos, c) = bytes[i];
        match c {
            '{' => {
                if i + 1 < bytes.len() && bytes[i + 1].1 == '{' {
                    lit.push('{');
                    i += 2;
                    continue;
                }
                // find closing brace
                let mut j = i + 1;
                let mut in_quote = false;
                while j < bytes.len() {
                    let cj = bytes[j].1;
                    if cj == '"' {
                        in_quote = !in_quote;
                    } else if !in_quote && cj == '{' {
                        return Err(err("TPL_NESTED_BRACE", bytes[j].0, "Không được lồng dấu { trong mã", "Nested '{' inside a token"));
                    } else if !in_quote && cj == '}' {
                        break;
                    }
                    j += 1;
                }
                if j >= bytes.len() {
                    return Err(err("TPL_UNCLOSED", pos, "Thiếu dấu } đóng mã", "Missing closing '}'"));
                }
                let end = bytes[j].0 + 1;
                let inner = &src[pos + 1..bytes[j].0];
                let tok = parse_token(inner, pos)?;
                if !lit.is_empty() {
                    parts.push(Part::Lit(std::mem::take(&mut lit)));
                }
                parts.push(Part::Tok(Token { alts: tok, span: (pos, end), text: src[pos..end].to_string() }));
                i = j + 1;
            }
            '}' => {
                if i + 1 < bytes.len() && bytes[i + 1].1 == '}' {
                    lit.push('}');
                    i += 2;
                    continue;
                }
                return Err(err("TPL_STRAY_CLOSE", pos, "Dấu } thừa — dùng }} để ghi dấu }", "Stray '}' — use }} for a literal brace"));
            }
            _ => {
                lit.push(c);
                i += 1;
            }
        }
    }
    if !lit.is_empty() {
        parts.push(Part::Lit(lit));
    }
    Ok(Template { parts, source: src.to_string() })
}

fn split_alts(inner: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut q = false;
    for c in inner.chars() {
        if c == '"' {
            q = !q;
            cur.push(c);
        } else if c == '|' && !q {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    out.push(cur);
    out
}

fn parse_token(inner: &str, pos: usize) -> Result<Vec<Alt>, TemplateError> {
    if inner.trim().is_empty() {
        return Err(err("TPL_EMPTY_TOKEN", pos, "Mã rỗng {}", "Empty token {}"));
    }
    let mut alts = Vec::new();
    for (n, seg) in split_alts(inner).into_iter().enumerate() {
        let s = seg.trim();
        if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
            if n == 0 {
                return Err(err("TPL_LITERAL_FIRST", pos, "Phần đầu của mã phải là tên trường", "The first part of a token must be a field"));
            }
            alts.push(Alt::Lit(s[1..s.len() - 1].to_string()));
            continue;
        }
        let (key, format) = match s.split_once(':') {
            Some((k, f)) => (k.trim(), Some(f.to_string())),
            None => (s, None),
        };
        if looks_like_key(key) {
            if !is_known_key(key) {
                return Err(err(
                    "RULE_UNKNOWN_TOKEN",
                    pos,
                    format!("Không có trường “{key}”"),
                    format!("Unknown field “{key}”"),
                ));
            }
            if let Some(f) = &format {
                if f.is_empty() {
                    return Err(err("TPL_EMPTY_FORMAT", pos, "Định dạng trống sau dấu :", "Empty format after ':'"));
                }
            }
            alts.push(Alt::Key { key: key.to_string(), format });
        } else if n == 0 {
            return Err(err(
                "RULE_UNKNOWN_TOKEN",
                pos,
                format!("Không có trường “{key}”"),
                format!("Unknown field “{key}”"),
            ));
        } else {
            alts.push(Alt::Lit(s.to_string()));
        }
    }
    Ok(alts)
}

/// Source of field values for one file.
pub trait Lookup {
    fn get(&self, key: &str) -> Option<MetaValue>;
}

impl<F: Fn(&str) -> Option<MetaValue>> Lookup for F {
    fn get(&self, key: &str) -> Option<MetaValue> {
        self(key)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TokenTrace {
    pub token: String,
    pub value: Option<String>,
    /// The key (or literal) that produced the value.
    pub used: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EvalError {
    Missing(Vec<String>),
    Format { key: String, format: String },
}

impl EvalError {
    pub fn message_vi(&self) -> String {
        match self {
            EvalError::Missing(k) => format!("Thiếu dữ liệu: {}", k.join(", ")),
            EvalError::Format { key, format } => format!("Định dạng “{format}” không dùng được cho {key}"),
        }
    }
    pub fn message_en(&self) -> String {
        match self {
            EvalError::Missing(k) => format!("Missing data: {}", k.join(", ")),
            EvalError::Format { key, format } => format!("Format “{format}” does not fit {key}"),
        }
    }
}

/// One piece of a rendered template: literal text or a value.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub literal: bool,
    pub text: String,
}

impl Template {
    pub fn keys(&self) -> Vec<String> {
        let mut v = Vec::new();
        for p in &self.parts {
            if let Part::Tok(t) = p {
                for a in &t.alts {
                    if let Alt::Key { key, .. } = a {
                        if !v.contains(key) {
                            v.push(key.clone());
                        }
                    }
                }
            }
        }
        v
    }

    pub fn uses_counter(&self) -> bool {
        self.keys().iter().any(|k| k == "Counter")
    }

    /// Evaluate. `counter` is the deterministic counter value for this file.
    pub fn render(&self, lookup: &dyn Lookup, counter: i64, policy: TimePolicy) -> (Result<String, EvalError>, Vec<TokenTrace>) {
        let (r, t) = self.render_pieces(lookup, counter, policy);
        (r.map(|p| p.into_iter().map(|p| p.text).collect()), t)
    }

    /// Like [`Template::render`], but keeps literal text and values apart, so a
    /// folder template can tell its own separators from characters in the data.
    pub fn render_pieces(&self, lookup: &dyn Lookup, counter: i64, policy: TimePolicy) -> (Result<Vec<Piece>, EvalError>, Vec<TokenTrace>) {
        let mut out = Vec::new();
        let mut traces = Vec::new();
        let mut missing = Vec::new();
        for p in &self.parts {
            match p {
                Part::Lit(s) => out.push(Piece { literal: true, text: s.clone() }),
                Part::Tok(t) => {
                    let primary_format = match t.alts.first() {
                        Some(Alt::Key { format, .. }) => format.clone(),
                        _ => None,
                    };
                    let mut produced = None;
                    for a in &t.alts {
                        match a {
                            Alt::Lit(s) => {
                                produced = Some((s.clone(), format!("\"{s}\""), None));
                                break;
                            }
                            Alt::Key { key, format } => {
                                let v = if key == "Counter" { Some(MetaValue::Int(counter)) } else { lookup.get(key) };
                                let v = match v {
                                    Some(MetaValue::Text(s)) if s.trim().is_empty() => None,
                                    other => other,
                                };
                                if let Some(v) = v {
                                    let fmt = format.clone().or_else(|| primary_format.clone());
                                    match format_value(&v, fmt.as_deref(), policy) {
                                        Some(s) => {
                                            let note = match &v {
                                                MetaValue::DateTime { offset_min: None, .. } => Some(tr("không rõ múi giờ", "unknown time zone").to_string()),
                                                _ => None,
                                            };
                                            produced = Some((s, key.clone(), note));
                                            break;
                                        }
                                        None => {
                                            traces.push(TokenTrace { token: t.text.clone(), value: None, used: Some(key.clone()), note: Some(tr("định dạng sai", "wrong format").into()) });
                                            return (Err(EvalError::Format { key: key.clone(), format: fmt.unwrap_or_default() }), traces);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    match produced {
                        Some((s, used, note)) => {
                            out.push(Piece { literal: false, text: s.clone() });
                            traces.push(TokenTrace { token: t.text.clone(), value: Some(s), used: Some(used), note });
                        }
                        None => {
                            let first = match t.alts.first() {
                                Some(Alt::Key { key, .. }) => key.clone(),
                                _ => t.text.clone(),
                            };
                            missing.push(first);
                            traces.push(TokenTrace { token: t.text.clone(), value: None, used: None, note: Some(tr("không có dữ liệu", "no data").into()) });
                        }
                    }
                }
            }
        }
        if missing.is_empty() {
            (Ok(out), traces)
        } else {
            (Err(EvalError::Missing(missing)), traces)
        }
    }
}

fn apply_policy(dt: NaiveDateTime, offset_min: Option<i32>, policy: TimePolicy) -> NaiveDateTime {
    let Some(off) = offset_min else { return dt };
    let Some(fo) = FixedOffset::east_opt(off * 60) else { return dt };
    let Some(aware) = fo.from_local_datetime(&dt).single() else { return dt };
    match policy {
        TimePolicy::AsRecorded => dt,
        TimePolicy::Utc => aware.with_timezone(&Utc).naive_utc(),
        TimePolicy::Local => aware.with_timezone(&Local).naive_local(),
    }
}

/// Format one value. `None` means the format does not apply to this value type.
pub fn format_value(v: &MetaValue, fmt: Option<&str>, policy: TimePolicy) -> Option<String> {
    match v {
        MetaValue::Text(s) => match fmt {
            None => Some(s.clone()),
            Some(f) => text_format(s, f).or_else(|| s.parse::<i64>().ok().and_then(|n| number_format(n as f64, f, true))),
        },
        MetaValue::Bool(b) => Some(if *b { "true".into() } else { "false".into() }),
        MetaValue::Int(n) => match fmt {
            None => Some(n.to_string()),
            Some(f) => number_format(*n as f64, f, true).or_else(|| text_format(&n.to_string(), f)),
        },
        MetaValue::Float(x) => match fmt {
            None => Some(trim_float(*x)),
            Some(f) => number_format(*x, f, false).or_else(|| text_format(&trim_float(*x), f)),
        },
        MetaValue::DateTime { dt, offset_min } => {
            let dt = apply_policy(*dt, *offset_min, policy);
            Some(date_format(&dt, fmt.unwrap_or("yyyyMMdd_HHmmss")))
        }
        MetaValue::Duration(secs) => Some(duration_format(*secs, fmt)),
    }
}

pub fn trim_float(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e15 {
        format!("{}", x as i64)
    } else {
        let s = format!("{x:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn text_format(s: &str, f: &str) -> Option<String> {
    match f.to_ascii_lowercase().as_str() {
        "upper" => Some(s.to_uppercase()),
        "lower" => Some(s.to_lowercase()),
        "title" => Some(crate::rules::title_case(s)),
        "trim" => Some(s.trim().to_string()),
        "ascii" => Some(crate::rules::strip_diacritics(s)),
        "slug" => Some(crate::rules::slug(s)),
        _ => None,
    }
}

/// "000" pads to width 3, "0.00" gives two decimals, "#" means no padding.
fn number_format(x: f64, f: &str, _integer: bool) -> Option<String> {
    if f.is_empty() || !f.chars().all(|c| c == '0' || c == '#' || c == '.') || f.matches('.').count() > 1 {
        return None;
    }
    let (int_part, dec_part) = match f.split_once('.') {
        Some((a, b)) => (a, b),
        None => (f, ""),
    };
    let width = int_part.chars().filter(|c| *c == '0').count();
    let decimals = dec_part.len();
    let neg = x < 0.0;
    let ax = x.abs();
    let body = if decimals > 0 { format!("{ax:.decimals$}") } else { format!("{}", ax.round() as i64) };
    let (ip, dp) = match body.split_once('.') {
        Some((a, b)) => (a.to_string(), Some(b.to_string())),
        None => (body.clone(), None),
    };
    let mut ip = ip;
    while ip.len() < width {
        ip.insert(0, '0');
    }
    let mut s = String::new();
    if neg {
        s.push('-');
    }
    s.push_str(&ip);
    if let Some(d) = dp {
        s.push('.');
        s.push_str(&d);
    }
    Some(s)
}

/// .NET-style date format: yyyy yy MM M dd d HH H hh h mm m ss s fff tt, 'literal'.
pub fn date_format(dt: &NaiveDateTime, f: &str) -> String {
    let chars: Vec<char> = f.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' {
            let mut j = i + 1;
            while j < chars.len() && chars[j] != '\'' {
                out.push(chars[j]);
                j += 1;
            }
            i = j + 1;
            continue;
        }
        let mut n = 1;
        while i + n < chars.len() && chars[i + n] == c {
            n += 1;
        }
        let s = match (c, n) {
            ('y', 2) => format!("{:02}", dt.year() % 100),
            ('y', _) => format!("{:04}", dt.year()),
            ('M', 1) => dt.month().to_string(),
            ('M', _) => format!("{:02}", dt.month()),
            ('d', 1) => dt.day().to_string(),
            ('d', _) => format!("{:02}", dt.day()),
            ('H', 1) => dt.hour().to_string(),
            ('H', _) => format!("{:02}", dt.hour()),
            ('h', k) => {
                let h = match dt.hour() % 12 {
                    0 => 12,
                    x => x,
                };
                if k == 1 { h.to_string() } else { format!("{h:02}") }
            }
            ('m', 1) => dt.minute().to_string(),
            ('m', _) => format!("{:02}", dt.minute()),
            ('s', 1) => dt.second().to_string(),
            ('s', _) => format!("{:02}", dt.second()),
            ('f', k) => {
                let ms = format!("{:09}", dt.nanosecond() % 1_000_000_000);
                ms[..k.min(9)].to_string()
            }
            ('t', _) => if dt.hour() < 12 { "AM".into() } else { "PM".into() },
            _ => std::iter::repeat_n(c, n).collect(),
        };
        out.push_str(&s);
        i += n;
    }
    out
}

fn duration_format(secs: f64, f: Option<&str>) -> String {
    let total = secs.max(0.0).round() as i64;
    let (h, m, s) = (total / 3600, (total % 3600) / 60, total % 60);
    match f {
        None => {
            if h > 0 {
                format!("{h}-{m:02}-{s:02}")
            } else {
                format!("{m:02}-{s:02}")
            }
        }
        Some(fmt) => {
            if fmt.eq_ignore_ascii_case("s") || fmt.eq_ignore_ascii_case("seconds") {
                return total.to_string();
            }
            let base = chrono::NaiveDate::from_ymd_opt(2000, 1, 1).unwrap().and_hms_opt(0, 0, 0).unwrap();
            if h >= 24 {
                return format!("{h}-{m:02}-{s:02}");
            }
            let dt = base + chrono::Duration::seconds(total);
            date_format(&dt, fmt)
        }
    }
}

/// Parse "YYYY:MM:DD HH:MM:SS", "YYYY-MM-DDTHH:MM:SS[Z|±hh:mm]" and PDF "D:YYYYMMDDHHmmSS+07'00'".
pub fn parse_datetime_loose(s: &str) -> Option<MetaValue> {
    let s = s.trim().trim_start_matches("D:");
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Some(MetaValue::DateTime { dt: dt.naive_local(), offset_min: Some(dt.offset().local_minus_utc() / 60) });
    }
    for f in ["%Y:%m:%d %H:%M:%S", "%Y-%m-%dT%H:%M:%S", "%Y-%m-%d %H:%M:%S", "%Y-%m-%dT%H:%M:%S%.f"] {
        if let Ok(dt) = NaiveDateTime::parse_from_str(s, f) {
            return Some(MetaValue::DateTime { dt, offset_min: None });
        }
    }
    // PDF style
    let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.len() >= 8 {
        let pad = format!("{:0<14}", &digits[..digits.len().min(14)]);
        let pad = if digits.len() < 14 {
            // missing parts default to month/day 01 and time 00
            let mut p = digits.clone();
            if p.len() < 10 {
                p.push_str(&"0000000000"[..10 - p.len()]);
            }
            format!("{:0<14}", p)
        } else {
            pad
        };
        if let Ok(dt) = NaiveDateTime::parse_from_str(&pad, "%Y%m%d%H%M%S") {
            let rest = &s[digits.len()..];
            let offset = if rest.starts_with('Z') {
                Some(0)
            } else if rest.starts_with('+') || rest.starts_with('-') {
                let sign = if rest.starts_with('-') { -1 } else { 1 };
                let nums: String = rest[1..].chars().filter(|c| c.is_ascii_digit()).collect();
                if nums.len() >= 2 {
                    let hh: i32 = nums[..2].parse().ok()?;
                    let mm: i32 = if nums.len() >= 4 { nums[2..4].parse().ok()? } else { 0 };
                    Some(sign * (hh * 60 + mm))
                } else {
                    None
                }
            } else {
                None
            };
            return Some(MetaValue::DateTime { dt, offset_min: offset });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn dt() -> MetaValue {
        MetaValue::DateTime { dt: NaiveDate::from_ymd_opt(2026, 4, 12).unwrap().and_hms_opt(7, 18, 22).unwrap(), offset_min: None }
    }

    fn lk(k: &str) -> Option<MetaValue> {
        match k {
            "Exif.DateTaken" => Some(dt()),
            "Exif.CameraModel" => Some(MetaValue::Text("ILCE-7M4".into())),
            "Audio.Track" => Some(MetaValue::Int(7)),
            "Audio.Title" => Some(MetaValue::Text("  ".into())),
            "File.BaseName" => Some(MetaValue::Text("IMG_0420".into())),
            "File.Modified" => Some(MetaValue::DateTime { dt: NaiveDate::from_ymd_opt(2026, 4, 13).unwrap().and_hms_opt(9, 0, 0).unwrap(), offset_min: Some(420) }),
            "Table.Ma" => Some(MetaValue::Text("0001".into())),
            _ => None,
        }
    }

    #[test]
    fn parse_and_render() {
        let t = parse("{Exif.DateTaken:yyyyMMdd}_{Exif.CameraModel}_{Counter:000}").unwrap();
        let (r, tr) = t.render(&lk, 5, TimePolicy::AsRecorded);
        assert_eq!(r.unwrap(), "20260412_ILCE-7M4_005");
        assert_eq!(tr.len(), 3);
        assert_eq!(tr[0].note.as_deref(), Some("không rõ múi giờ"));
    }

    #[test]
    fn escapes() {
        let t = parse("{{x}}_{File.BaseName}").unwrap();
        assert_eq!(t.render(&lk, 1, TimePolicy::AsRecorded).0.unwrap(), "{x}_IMG_0420");
    }

    #[test]
    fn fallback_chain() {
        let t = parse("{Exif.DateDigitized:yyyyMMdd|File.Modified}").unwrap();
        assert_eq!(t.render(&lk, 1, TimePolicy::AsRecorded).0.unwrap(), "20260413");
        let t = parse("{Audio.Title|\"Không tên\"}").unwrap();
        assert_eq!(t.render(&lk, 1, TimePolicy::AsRecorded).0.unwrap(), "Không tên");
        let t = parse("{Audio.Album|chưa rõ}").unwrap();
        assert_eq!(t.render(&lk, 1, TimePolicy::AsRecorded).0.unwrap(), "chưa rõ");
    }

    #[test]
    fn missing_is_error_not_null() {
        let t = parse("{Pdf.Author}_{Pdf.Title}").unwrap();
        let (r, _) = t.render(&lk, 1, TimePolicy::AsRecorded);
        assert_eq!(r, Err(EvalError::Missing(vec!["Pdf.Author".into(), "Pdf.Title".into()])));
    }

    #[test]
    fn errors() {
        assert_eq!(parse("{Exif.Nope}").unwrap_err().code, "RULE_UNKNOWN_TOKEN");
        assert_eq!(parse("{Foo}").unwrap_err().code, "RULE_UNKNOWN_TOKEN");
        assert_eq!(parse("{Exif.DateTaken").unwrap_err().code, "TPL_UNCLOSED");
        assert_eq!(parse("a}b").unwrap_err().code, "TPL_STRAY_CLOSE");
        assert_eq!(parse("{}").unwrap_err().code, "TPL_EMPTY_TOKEN");
        assert_eq!(parse("{a{b}}").unwrap_err().code, "TPL_NESTED_BRACE");
    }

    #[test]
    fn numbers_and_text() {
        let t = parse("{Audio.Track:00}-{Table.Ma}-{File.BaseName:lower}").unwrap();
        assert_eq!(t.render(&lk, 1, TimePolicy::AsRecorded).0.unwrap(), "07-0001-img_0420");
        assert_eq!(format_value(&MetaValue::Float(2.8), Some("0.0"), TimePolicy::AsRecorded).unwrap(), "2.8");
        assert_eq!(format_value(&MetaValue::Float(1.0 / 3.0), None, TimePolicy::AsRecorded).unwrap(), "0.33");
        assert_eq!(format_value(&MetaValue::Duration(3725.0), None, TimePolicy::AsRecorded).unwrap(), "1-02-05");
        assert_eq!(format_value(&MetaValue::Duration(205.0), Some("mm'm'ss"), TimePolicy::AsRecorded).unwrap(), "03m25");
        assert!(format_value(&MetaValue::Int(3), Some("bogus"), TimePolicy::AsRecorded).is_none());
    }

    #[test]
    fn time_policy() {
        let v = MetaValue::DateTime { dt: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap().and_hms_opt(7, 0, 0).unwrap(), offset_min: Some(420) };
        assert_eq!(format_value(&v, Some("HH"), TimePolicy::AsRecorded).unwrap(), "07");
        assert_eq!(format_value(&v, Some("HH"), TimePolicy::Utc).unwrap(), "00");
    }

    #[test]
    fn loose_dates() {
        assert!(matches!(parse_datetime_loose("2026:04:12 07:18:22"), Some(MetaValue::DateTime { offset_min: None, .. })));
        assert!(matches!(parse_datetime_loose("D:20230115103000+07'00'"), Some(MetaValue::DateTime { offset_min: Some(420), .. })));
        assert!(matches!(parse_datetime_loose("2024-05-01T10:00:00Z"), Some(MetaValue::DateTime { offset_min: Some(0), .. })));
        assert!(parse_datetime_loose("D:2023").is_none());
        assert!(matches!(parse_datetime_loose("D:20230115"), Some(MetaValue::DateTime { .. })));
    }
}
