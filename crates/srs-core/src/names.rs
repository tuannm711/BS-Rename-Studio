//! Windows naming rules.
//!
//! Reference behaviour (NTFS / Win32 namespace):
//! - forbidden characters `< > : " / \ | ? *` and control characters 0–31;
//! - reserved device names (CON, PRN, AUX, NUL, COM1–9, LPT1–9, also with
//!   superscript digits and with any extension, e.g. `con.txt`);
//! - a name may not end with a dot or a space;
//! - one component is at most 255 UTF-16 code units;
//! - comparison is case-insensitive, so `a.jpg` and `A.JPG` collide.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameIssue {
    Empty,
    InvalidChar(char),
    ControlChar,
    Reserved(String),
    TrailingDotOrSpace,
    DotsOnly,
    TooLong(usize),
}

impl NameIssue {
    pub fn code(&self) -> &'static str {
        match self {
            NameIssue::Empty => "NAME_EMPTY",
            NameIssue::InvalidChar(_) => "NAME_INVALID_CHAR",
            NameIssue::ControlChar => "NAME_CONTROL_CHAR",
            NameIssue::Reserved(_) => "NAME_RESERVED",
            NameIssue::TrailingDotOrSpace => "NAME_TRAILING_DOT_SPACE",
            NameIssue::DotsOnly => "NAME_DOTS_ONLY",
            NameIssue::TooLong(_) => "NAME_TOO_LONG",
        }
    }

    pub fn message_vi(&self) -> String {
        match self {
            NameIssue::Empty => "Tên mới trống".into(),
            NameIssue::InvalidChar(c) => format!("Chứa ký tự không hợp lệ “{c}”"),
            NameIssue::ControlChar => "Chứa ký tự điều khiển".into(),
            NameIssue::Reserved(n) => format!("Tên dành riêng của Windows ({n})"),
            NameIssue::TrailingDotOrSpace => "Kết thúc bằng dấu chấm hoặc khoảng trắng".into(),
            NameIssue::DotsOnly => "Tên chỉ gồm dấu chấm".into(),
            NameIssue::TooLong(n) => format!("Tên dài {n} ký tự, vượt giới hạn 255"),
        }
    }

    pub fn message_en(&self) -> String {
        match self {
            NameIssue::Empty => "New name is empty".into(),
            NameIssue::InvalidChar(c) => format!("Contains invalid character “{c}”"),
            NameIssue::ControlChar => "Contains a control character".into(),
            NameIssue::Reserved(n) => format!("Reserved Windows name ({n})"),
            NameIssue::TrailingDotOrSpace => "Ends with a dot or a space".into(),
            NameIssue::DotsOnly => "Name is only dots".into(),
            NameIssue::TooLong(n) => format!("Name is {n} characters, over the 255 limit"),
        }
    }
}

impl fmt::Display for NameIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_vi())
    }
}

pub const INVALID_CHARS: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
pub const MAX_COMPONENT_UTF16: usize = 255;

const RESERVED: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];

fn reserved_base(name: &str) -> Option<String> {
    // Windows ignores everything after the first dot and trailing spaces when
    // checking device names: "nul.txt" and "COM1 .log" are both reserved.
    let base = name.split('.').next().unwrap_or("").trim_end_matches(' ');
    let up = base.to_uppercase();
    if RESERVED.contains(&up.as_str()) {
        return Some(up);
    }
    if up.len() >= 4 && (up.starts_with("COM") || up.starts_with("LPT")) {
        let tail = &up[3..];
        let digit_ok = matches!(tail, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³");
        if digit_ok {
            return Some(up);
        }
    }
    None
}

/// Validate one path component (a file or folder name, not a whole path).
pub fn validate_component(name: &str) -> Result<(), NameIssue> {
    if name.is_empty() {
        return Err(NameIssue::Empty);
    }
    if name.chars().all(|c| c == '.') {
        return Err(NameIssue::DotsOnly);
    }
    for c in name.chars() {
        if (c as u32) < 32 {
            return Err(NameIssue::ControlChar);
        }
        if INVALID_CHARS.contains(&c) {
            return Err(NameIssue::InvalidChar(c));
        }
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Err(NameIssue::TrailingDotOrSpace);
    }
    if let Some(r) = reserved_base(name) {
        return Err(NameIssue::Reserved(r));
    }
    let units = name.encode_utf16().count();
    if units > MAX_COMPONENT_UTF16 {
        return Err(NameIssue::TooLong(units));
    }
    Ok(())
}

/// Replace characters Windows does not accept, and clean the ends.
/// Used by the "Chuẩn hoá" rule when the user enables it; never applied silently.
pub fn sanitize(name: &str, replacement: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        if (c as u32) < 32 || INVALID_CHARS.contains(&c) {
            out.push_str(replacement);
        } else {
            out.push(c);
        }
    }
    while out.ends_with('.') || out.ends_with(' ') {
        out.pop();
    }
    if let Some(_r) = reserved_base(&out) {
        out.insert(0, '_');
    }
    out
}

/// Case folding used for every collision check. NTFS compares names with an
/// upper-case table; simple Unicode upper-casing matches it for practical names
/// (including Vietnamese letters).
pub fn fold(s: &str) -> String {
    s.chars().flat_map(|c| c.to_uppercase()).collect()
}

pub fn eq_fold(a: &str, b: &str) -> bool {
    a == b || fold(a) == fold(b)
}

/// Fold a whole path for use as a hash key.
pub fn fold_path(p: &std::path::Path) -> String {
    fold(&p.to_string_lossy())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid() {
        assert_eq!(validate_component(""), Err(NameIssue::Empty));
        assert_eq!(validate_component("a:b"), Err(NameIssue::InvalidChar(':')));
        assert_eq!(validate_component("a?"), Err(NameIssue::InvalidChar('?')));
        assert_eq!(validate_component("name."), Err(NameIssue::TrailingDotOrSpace));
        assert_eq!(validate_component("name "), Err(NameIssue::TrailingDotOrSpace));
        assert_eq!(validate_component(".."), Err(NameIssue::DotsOnly));
        assert!(matches!(validate_component("CON"), Err(NameIssue::Reserved(_))));
        assert!(matches!(validate_component("con.txt"), Err(NameIssue::Reserved(_))));
        assert!(matches!(validate_component("LPT1.log"), Err(NameIssue::Reserved(_))));
        assert!(matches!(validate_component("COM¹"), Err(NameIssue::Reserved(_))));
        assert!(validate_component("CONSOLE.txt").is_ok());
        assert!(validate_component("COM10").is_ok());
        assert!(validate_component("Ảnh bìa.jpg").is_ok());
        assert!(matches!(validate_component(&"a".repeat(256)), Err(NameIssue::TooLong(256))));
        assert!(validate_component(&"á".repeat(255)).is_ok());
    }

    #[test]
    fn sanitize_names() {
        assert_eq!(sanitize("a:b*c?.txt", "_"), "a_b_c_.txt");
        assert_eq!(sanitize("end. ", "_"), "end");
        assert_eq!(sanitize("nul", "_"), "_nul");
    }

    #[test]
    fn folding() {
        assert!(eq_fold("ảnh.JPG", "ẢNH.jpg"));
        assert!(!eq_fold("a.jpg", "b.jpg"));
    }
}
