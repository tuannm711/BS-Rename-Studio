//! Rule definitions and the rule pipeline.
//!
//! A rule set is plain data (serde). [`Compiled`] validates it once (regexes,
//! templates) and evaluates files with a per-step trace. Counters are assigned
//! in list order before evaluation, so the result is deterministic and the same
//! for preview and execution.

use crate::lang::{tr, trs};
use crate::metadata::{MetaValue, MetadataRecord};
use crate::model::{FileEntry, FileKind, NameParts};
use crate::template::{self, Piece, Template, TimePolicy, TokenTrace};
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Target {
    #[default]
    Stem,
    Ext,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CaseMode {
    #[default]
    Lower,
    Upper,
    Title,
    Sentence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum UnicodeForm {
    #[default]
    Nfc,
    Nfd,
    Keep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum NumPos {
    Prefix,
    #[default]
    Suffix,
    Replace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ExtMode {
    #[default]
    Lower,
    Upper,
    Replace,
    Remove,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MissingPolicy {
    /// Fallbacks inside the template are tried; if still missing the file is an error.
    #[default]
    Error,
    /// The rule leaves the name unchanged and adds a warning.
    KeepName,
    /// The file is excluded from the run with a warning.
    SkipFile,
}

/// Where the folder template of [`RuleKind::MoveTo`] starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MoveBase {
    /// The folder that was added to the list.
    #[default]
    ScanRoot,
    /// The folder the file is in.
    CurrentFolder,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum RuleKind {
    FindReplace { find: String, replace: String, case_sensitive: bool, regex: bool, first_only: bool, target: Target },
    Affix { prefix: String, suffix: String },
    Insert { text: String, position: usize, from_end: bool },
    Remove { start: usize, count: usize, from_end: bool },
    Case { mode: CaseMode, target: Target },
    Normalize { unicode: UnicodeForm, strip_diacritics: bool, collapse_spaces: bool, trim: bool, space_to: String, sanitize: bool, replacement: String },
    Numbering { start: i64, step: i64, width: usize, position: NumPos, separator: String, reset_per_folder: bool },
    Extension { mode: ExtMode, value: String },
    Template { expr: String, missing: MissingPolicy, counter_start: i64, counter_step: i64, reset_per_folder: bool },
    /// Move the file into a folder made from a template; the name stays.
    MoveTo { folder: String, base: MoveBase, missing: MissingPolicy },
}

impl RuleKind {
    pub fn label_vi(&self) -> &'static str {
        match self {
            RuleKind::FindReplace { .. } => "Tìm & thay",
            RuleKind::Affix { .. } => "Tiền tố / hậu tố",
            RuleKind::Insert { .. } => "Chèn",
            RuleKind::Remove { .. } => "Xoá ký tự",
            RuleKind::Case { .. } => "Hoa / thường",
            RuleKind::Normalize { .. } => "Chuẩn hoá",
            RuleKind::Numbering { .. } => "Đánh số",
            RuleKind::Extension { .. } => "Phần mở rộng",
            RuleKind::Template { .. } => "Mẫu metadata",
            RuleKind::MoveTo { .. } => "Chuyển vào thư mục",
        }
    }
    pub fn label_en(&self) -> &'static str {
        match self {
            RuleKind::FindReplace { .. } => "Find & replace",
            RuleKind::Affix { .. } => "Prefix / suffix",
            RuleKind::Insert { .. } => "Insert",
            RuleKind::Remove { .. } => "Remove characters",
            RuleKind::Case { .. } => "Case",
            RuleKind::Normalize { .. } => "Normalize",
            RuleKind::Numbering { .. } => "Numbering",
            RuleKind::Extension { .. } => "Extension",
            RuleKind::Template { .. } => "Metadata template",
            RuleKind::MoveTo { .. } => "Move to folder",
        }
    }

    pub fn default_move_to() -> Self {
        RuleKind::MoveTo { folder: r"{Exif.DateTaken:yyyy|File.Modified}\{Exif.DateTaken:MM|File.Modified}".into(), base: MoveBase::ScanRoot, missing: MissingPolicy::Error }
    }

    pub fn default_find_replace() -> Self {
        RuleKind::FindReplace { find: String::new(), replace: String::new(), case_sensitive: false, regex: false, first_only: false, target: Target::Stem }
    }
    pub fn default_affix() -> Self {
        RuleKind::Affix { prefix: String::new(), suffix: String::new() }
    }
    pub fn default_insert() -> Self {
        RuleKind::Insert { text: String::new(), position: 0, from_end: false }
    }
    pub fn default_remove() -> Self {
        RuleKind::Remove { start: 0, count: 0, from_end: false }
    }
    pub fn default_case() -> Self {
        RuleKind::Case { mode: CaseMode::Lower, target: Target::Stem }
    }
    pub fn default_normalize() -> Self {
        RuleKind::Normalize { unicode: UnicodeForm::Nfc, strip_diacritics: false, collapse_spaces: true, trim: true, space_to: String::new(), sanitize: true, replacement: "_".into() }
    }
    pub fn default_numbering() -> Self {
        RuleKind::Numbering { start: 1, step: 1, width: 3, position: NumPos::Suffix, separator: "_".into(), reset_per_folder: false }
    }
    pub fn default_extension() -> Self {
        RuleKind::Extension { mode: ExtMode::Lower, value: String::new() }
    }
    pub fn default_template() -> Self {
        RuleKind::Template { expr: "{Exif.DateTaken:yyyyMMdd}_{Counter:000}".into(), missing: MissingPolicy::Error, counter_start: 1, counter_step: 1, reset_per_folder: false }
    }
}

/// When a rule applies. Empty fields mean "any".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Condition {
    #[serde(default)]
    pub kinds: Vec<FileKind>,
    /// Comma separated, case-insensitive, without dots: "jpg, heic".
    #[serde(default)]
    pub extensions: String,
    /// Glob on the current name: `*` and `?`.
    #[serde(default)]
    pub name_glob: String,
    /// Canonical metadata key that must have a value.
    #[serde(default)]
    pub requires_field: String,
}

impl Condition {
    pub fn is_always(&self) -> bool {
        self.kinds.is_empty() && self.extensions.trim().is_empty() && self.name_glob.trim().is_empty() && self.requires_field.trim().is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub id: u32,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub condition: Condition,
    pub kind: RuleKind,
}

fn yes() -> bool {
    true
}

impl Rule {
    pub fn new(id: u32, kind: RuleKind) -> Self {
        Rule { id, enabled: true, label: String::new(), condition: Condition::default(), kind }
    }
    pub fn title(&self) -> String {
        if crate::lang::is_en() { self.title_en() } else { self.title_vi() }
    }
    pub fn title_vi(&self) -> String {
        if self.label.trim().is_empty() { self.kind.label_vi().to_string() } else { self.label.clone() }
    }
    pub fn title_en(&self) -> String {
        if self.label.trim().is_empty() { self.kind.label_en().to_string() } else { self.label.clone() }
    }
}

// ------------------------------------------------------------------ helpers

pub fn strip_diacritics(s: &str) -> String {
    s.nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .map(|c| match c {
            'đ' => 'd',
            'Đ' => 'D',
            other => other,
        })
        .nfc()
        .collect()
}

fn is_word_sep(c: char) -> bool {
    c.is_whitespace() || matches!(c, '_' | '-' | '.' | '(' | '[' | ',')
}

pub fn title_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut start = true;
    for c in s.chars() {
        if is_word_sep(c) {
            start = true;
            out.push(c);
        } else if start {
            out.extend(c.to_uppercase());
            start = false;
        } else {
            out.extend(c.to_lowercase());
        }
    }
    out
}

pub fn sentence_case(s: &str) -> String {
    let lower = s.to_lowercase();
    let mut cs = lower.chars();
    let mut out = String::new();
    let mut done = false;
    for c in cs.by_ref() {
        if !done && c.is_alphabetic() {
            out.extend(c.to_uppercase());
            done = true;
        } else {
            out.push(c);
        }
    }
    out
}

pub fn slug(s: &str) -> String {
    let base = strip_diacritics(s).to_lowercase();
    let mut out = String::new();
    let mut dash = false;
    for c in base.chars() {
        if c.is_alphanumeric() {
            out.push(c);
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    out.trim_end_matches('-').to_string()
}

pub fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let (mut pi, mut ti, mut star, mut mark) = (0usize, 0usize, None::<usize>, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn char_split(s: &str, at: usize) -> (String, String) {
    let idx = s.char_indices().nth(at).map(|(i, _)| i).unwrap_or(s.len());
    (s[..idx].to_string(), s[idx..].to_string())
}

// ------------------------------------------------------------------ compile

#[derive(Debug, Clone, PartialEq)]
pub struct RuleError {
    pub rule_index: usize,
    pub vi: String,
    pub en: String,
}

enum Prepared {
    Regex(Regex),
    Template(Template),
    None,
}

struct CompiledRule {
    rule: Rule,
    prepared: Prepared,
    exts: Vec<String>,
}

pub struct Compiled {
    rules: Vec<CompiledRule>,
}

fn build_regex(pat: &str) -> Result<Regex, regex::Error> {
    RegexBuilder::new(pat).size_limit(2 * 1024 * 1024).dfa_size_limit(4 * 1024 * 1024).build()
}

/// Per-file inputs.
pub struct FileCtx<'a> {
    pub entry: &'a FileEntry,
    pub meta: Option<&'a MetadataRecord>,
    /// Values from a mapping row (`Table.<column>`), if any.
    pub table: Option<&'a HashMap<String, String>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepTrace {
    pub rule_index: usize,
    pub title_vi: String,
    pub title_en: String,
    pub before: String,
    pub after: String,
    pub applied: bool,
    pub note: Option<String>,
    pub tokens: Vec<TokenTrace>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Name(String),
    /// Metadata needed but not read yet.
    Pending,
    Skip { vi: String, en: String },
    Error { code: &'static str, vi: String, en: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvalResult {
    pub outcome: Outcome,
    /// Destination folder, when a "move to folder" rule applied.
    pub dest: Option<PathBuf>,
    pub steps: Vec<StepTrace>,
    pub warnings: Vec<(String, String)>,
}

/// Turn the rendered folder template into folder names.
///
/// Only `\\` and `/` typed in the template separate folders. In a value they are
/// replaced like any other forbidden character, so what a file contains can never
/// decide how deep, or where, the file goes.
fn folder_levels(pieces: &[Piece]) -> Result<Vec<String>, (String, String)> {
    let mut levels: Vec<(String, bool)> = vec![(String::new(), false)];
    for p in pieces {
        if !p.literal {
            let last = levels.last_mut().expect("never empty");
            last.0.extend(p.text.chars().map(|c| if (c as u32) < 32 || crate::names::INVALID_CHARS.contains(&c) { '_' } else { c }));
            last.1 = true;
            continue;
        }
        for (i, part) in p.text.split(['\\', '/']).enumerate() {
            if let Some(c) = part.chars().find(|c| (*c as u32) < 32 || crate::names::INVALID_CHARS.contains(c)) {
                return Err((format!("Thư mục không được chứa ký tự “{c}” (không dùng ổ đĩa hay đường dẫn tuyệt đối)"), format!("A folder cannot contain “{c}” (no drives or absolute paths)")));
            }
            if i > 0 {
                levels.push((String::new(), false));
            }
            levels.last_mut().expect("never empty").0.push_str(part);
        }
    }
    // One separator at the end is how people often write a folder.
    if levels.len() > 1 && levels.last().is_some_and(|l| l.0.is_empty() && !l.1) {
        levels.pop();
    }
    levels
        .into_iter()
        .map(|(l, from_data)| {
            // "R.E.M." is a fine artist but not a folder name; what the user typed is not touched.
            let l = if from_data { crate::names::sanitize(&l, "_") } else { l };
            match crate::names::validate_component(&l) {
                Ok(()) => Ok(l),
                Err(crate::names::NameIssue::Empty) => Err(("Có một cấp thư mục trống".into(), "A folder level is empty".into())),
                Err(i) => Err((format!("Tên thư mục “{l}”: {}", i.message_vi()), format!("Folder name “{l}”: {}", i.message_en()))),
            }
        })
        .collect()
}

impl Compiled {
    pub fn new(rules: &[Rule]) -> Result<Compiled, RuleError> {
        let mut out = Vec::new();
        let mut moves = 0;
        for (i, r) in rules.iter().enumerate() {
            let prepared = if !r.enabled {
                Prepared::None
            } else {
                match &r.kind {
                    RuleKind::FindReplace { find, case_sensitive, regex, .. } if !find.is_empty() => {
                        let pat = if *regex { find.clone() } else { regex::escape(find) };
                        let pat = if *case_sensitive { pat } else { format!("(?i){pat}") };
                        match build_regex(&pat) {
                            Ok(re) => Prepared::Regex(re),
                            Err(e) => {
                                return Err(RuleError {
                                    rule_index: i,
                                    vi: format!("Biểu thức chính quy không hợp lệ: {e}"),
                                    en: format!("Invalid regular expression: {e}"),
                                })
                            }
                        }
                    }
                    RuleKind::Template { expr, .. } => match template::parse(expr) {
                        Ok(t) => Prepared::Template(t),
                        Err(e) => return Err(RuleError { rule_index: i, vi: format!("{} (vị trí {})", e.vi, e.pos), en: format!("{} (position {})", e.en, e.pos) }),
                    },
                    RuleKind::MoveTo { folder, .. } => {
                        moves += 1;
                        if moves > 1 {
                            return Err(RuleError { rule_index: i, vi: "Chỉ dùng được một bước “Chuyển vào thư mục”".into(), en: "Only one “Move to folder” step can be used".into() });
                        }
                        match template::parse(folder) {
                            Ok(t) if t.uses_counter() => {
                                return Err(RuleError { rule_index: i, vi: "Không dùng {Counter} cho tên thư mục".into(), en: "{Counter} cannot be used for a folder".into() })
                            }
                            Ok(t) => Prepared::Template(t),
                            Err(e) => return Err(RuleError { rule_index: i, vi: format!("{} (vị trí {})", e.vi, e.pos), en: format!("{} (position {})", e.en, e.pos) }),
                        }
                    }
                    _ => Prepared::None,
                }
            };
            let exts = r
                .condition
                .extensions
                .split([',', ';', ' '])
                .map(|e| e.trim().trim_start_matches('.').to_lowercase())
                .filter(|e| !e.is_empty())
                .collect();
            out.push(CompiledRule { rule: r.clone(), prepared, exts });
        }
        Ok(Compiled { rules: out })
    }

    /// Does an enabled step move files to other folders?
    pub fn moves_files(&self) -> bool {
        self.rules.iter().any(|r| r.rule.enabled && matches!(r.rule.kind, RuleKind::MoveTo { .. }))
    }

    pub fn needs_metadata(&self) -> bool {
        self.rules.iter().any(|r| {
            r.rule.enabled
                && (matches!(r.prepared, Prepared::Template(ref t) if t.keys().iter().any(|k| !k.starts_with("File.") && k != "Counter" && !k.starts_with("Table.")))
                    || !r.rule.condition.requires_field.trim().is_empty())
        })
    }

    fn applies(&self, cr: &CompiledRule, ctx: &FileCtx, current: &NameParts) -> bool {
        let c = &cr.rule.condition;
        if !c.kinds.is_empty() && !c.kinds.contains(&ctx.entry.kind) {
            return false;
        }
        if !cr.exts.is_empty() {
            let e = ctx.entry.parts().ext.unwrap_or_default().to_lowercase();
            if !cr.exts.contains(&e) {
                return false;
            }
        }
        if !c.name_glob.trim().is_empty() && !glob_match(c.name_glob.trim(), &current.join()) {
            return false;
        }
        if !c.requires_field.trim().is_empty() {
            let key = c.requires_field.trim();
            let has = lookup(ctx, key).is_some();
            if !has {
                return false;
            }
        }
        true
    }

    /// Evaluate all files in the given (already sorted) order. Counters are
    /// handed out while walking the list, so they follow the list order exactly
    /// and only count files that actually reach the numbering step.
    pub fn eval_all(&self, files: &[FileCtx], policy: TimePolicy) -> Vec<EvalResult> {
        let mut counters = Counters::default();
        files.iter().map(|f| self.eval_one(f, &mut counters, policy)).collect()
    }

    fn eval_one(&self, ctx: &FileCtx, counters: &mut Counters, policy: TimePolicy) -> EvalResult {
        let mut cur = ctx.entry.parts();
        let is_dir = ctx.entry.is_dir;
        let mut steps = Vec::new();
        let mut warnings = Vec::new();
        let mut dest: Option<PathBuf> = None;
        for (ri, cr) in self.rules.iter().enumerate() {
            let r = &cr.rule;
            if !r.enabled {
                continue;
            }
            let before = cur.join();
            if !self.applies(cr, ctx, &cur) {
                steps.push(StepTrace { rule_index: ri, title_vi: r.title_vi(), title_en: r.title_en(), before: before.clone(), after: before, applied: false, note: Some(tr("không áp dụng", "does not apply").into()), tokens: vec![] });
                continue;
            }
            let mut tokens = Vec::new();
            let mut note = None;
            // After a move step, "restart in each folder" means the new folder.
            let folder = dest.clone().unwrap_or_else(|| ctx.entry.parent().to_path_buf());
            match (&r.kind, &cr.prepared) {
                (RuleKind::FindReplace { replace, first_only, target, .. }, Prepared::Regex(re)) => {
                    let f = |s: &str| -> String {
                        if *first_only { re.replace(s, replace.as_str()).into_owned() } else { re.replace_all(s, replace.as_str()).into_owned() }
                    };
                    apply_target(&mut cur, *target, is_dir, f);
                }
                (RuleKind::FindReplace { .. }, _) => {}
                (RuleKind::Affix { prefix, suffix }, _) => {
                    cur.stem = format!("{prefix}{}{suffix}", cur.stem);
                }
                (RuleKind::Insert { text, position, from_end }, _) => {
                    let len = cur.stem.chars().count();
                    let at = if *from_end { len.saturating_sub(*position) } else { (*position).min(len) };
                    let (a, b) = char_split(&cur.stem, at);
                    cur.stem = format!("{a}{text}{b}");
                }
                (RuleKind::Remove { start, count, from_end }, _) => {
                    let chars: Vec<char> = cur.stem.chars().collect();
                    let len = chars.len();
                    let (s, e) = if *from_end {
                        let e = len.saturating_sub(*start);
                        (e.saturating_sub(*count), e)
                    } else {
                        ((*start).min(len), (*start + *count).min(len))
                    };
                    cur.stem = chars[..s].iter().chain(chars[e..].iter()).collect();
                }
                (RuleKind::Case { mode, target }, _) => {
                    let m = *mode;
                    apply_target(&mut cur, *target, is_dir, move |s: &str| match m {
                        CaseMode::Lower => s.to_lowercase(),
                        CaseMode::Upper => s.to_uppercase(),
                        CaseMode::Title => title_case(s),
                        CaseMode::Sentence => sentence_case(s),
                    });
                }
                (RuleKind::Normalize { unicode, strip_diacritics: strip, collapse_spaces, trim, space_to, sanitize, replacement }, _) => {
                    let mut s = cur.stem.clone();
                    if *strip {
                        s = strip_diacritics(&s);
                    }
                    s = match unicode {
                        UnicodeForm::Nfc => s.nfc().collect(),
                        UnicodeForm::Nfd => s.nfd().collect(),
                        UnicodeForm::Keep => s,
                    };
                    if *collapse_spaces {
                        let mut o = String::with_capacity(s.len());
                        let mut prev = false;
                        for c in s.chars() {
                            let ws = c.is_whitespace();
                            if ws {
                                if !prev {
                                    o.push(' ');
                                }
                            } else {
                                o.push(c);
                            }
                            prev = ws;
                        }
                        s = o;
                    }
                    if *trim {
                        s = s.trim().to_string();
                    }
                    if !space_to.is_empty() {
                        s = s.replace(' ', space_to);
                    }
                    if *sanitize {
                        let cleaned = crate::names::sanitize(&s, replacement);
                        if cleaned != s {
                            note = Some(tr("đã thay ký tự không hợp lệ", "invalid characters replaced").into());
                        }
                        s = cleaned;
                    }
                    cur.stem = s;
                    if let (Some(e), UnicodeForm::Nfc) = (&cur.ext, unicode) {
                        cur.ext = Some(e.nfc().collect());
                    }
                }
                (RuleKind::Numbering { start, step, width, position, separator, reset_per_folder }, _) => {
                    let n = counters.peek(ri, &folder, *start, *reset_per_folder);
                    counters.commit(ri, &folder, *start, *step, *reset_per_folder);
                    let num = if n < 0 { format!("-{:0w$}", -n, w = *width) } else { format!("{:0w$}", n, w = *width) };
                    cur.stem = match position {
                        NumPos::Prefix => format!("{num}{separator}{}", cur.stem),
                        NumPos::Suffix => format!("{}{separator}{num}", cur.stem),
                        NumPos::Replace => num,
                    };
                }
                (RuleKind::Extension { mode, value }, _) => {
                    if !is_dir {
                        match mode {
                            ExtMode::Lower => cur.ext = cur.ext.as_ref().map(|e| e.to_lowercase()),
                            ExtMode::Upper => cur.ext = cur.ext.as_ref().map(|e| e.to_uppercase()),
                            ExtMode::Replace => {
                                let v = value.trim().trim_start_matches('.');
                                cur.ext = if v.is_empty() { None } else { Some(v.to_string()) };
                            }
                            ExtMode::Remove => cur.ext = None,
                        }
                    }
                }
                (RuleKind::Template { missing, counter_start, counter_step, reset_per_folder, .. }, Prepared::Template(t)) => {
                    let needs_meta = t.keys().iter().any(|k| !k.starts_with("File.") && k != "Counter" && !k.starts_with("Table."));
                    if needs_meta && ctx.meta.is_none() {
                        return EvalResult { outcome: Outcome::Pending, dest: None, steps, warnings };
                    }
                    let counter = counters.peek(ri, &folder, *counter_start, *reset_per_folder);
                    let lk = |k: &str| lookup(ctx, k);
                    let (res, traces) = t.render(&lk, counter, policy);
                    tokens = traces;
                    match res {
                        Ok(s) => {
                            cur.stem = s;
                            if t.uses_counter() {
                                counters.commit(ri, &folder, *counter_start, *counter_step, *reset_per_folder);
                            }
                        }
                        Err(e) => match missing {
                            MissingPolicy::Error => {
                                steps.push(StepTrace { rule_index: ri, title_vi: r.title_vi(), title_en: r.title_en(), before: before.clone(), after: before, applied: false, note: Some(trs(e.message_vi(), e.message_en())), tokens });
                                return EvalResult { outcome: Outcome::Error { code: "META_MISSING", vi: e.message_vi(), en: e.message_en() }, dest: None, steps, warnings };
                            }
                            MissingPolicy::KeepName => {
                                warnings.push((format!("Giữ tên: {}", e.message_vi()), format!("Name kept: {}", e.message_en())));
                                note = Some(tr("giữ nguyên vì thiếu dữ liệu", "kept, data is missing").into());
                            }
                            MissingPolicy::SkipFile => {
                                steps.push(StepTrace { rule_index: ri, title_vi: r.title_vi(), title_en: r.title_en(), before: before.clone(), after: before, applied: false, note: Some(tr("bỏ qua file", "file skipped").into()), tokens });
                                return EvalResult { outcome: Outcome::Skip { vi: format!("Bỏ qua: {}", e.message_vi()), en: format!("Skipped: {}", e.message_en()) }, dest: None, steps, warnings };
                            }
                        },
                    }
                }
                (RuleKind::Template { .. }, _) => {}
                (RuleKind::MoveTo { base, missing, .. }, Prepared::Template(t)) if !is_dir => {
                    let needs_meta = t.keys().iter().any(|k| !k.starts_with("File.") && !k.starts_with("Table."));
                    if needs_meta && ctx.meta.is_none() {
                        return EvalResult { outcome: Outcome::Pending, dest: None, steps, warnings };
                    }
                    let (res, traces) = t.render_pieces(&|k: &str| lookup(ctx, k), 0, policy);
                    tokens = traces;
                    let stop = |steps: &mut Vec<StepTrace>, tokens: Vec<TokenTrace>, note: String| {
                        steps.push(StepTrace { rule_index: ri, title_vi: r.title_vi(), title_en: r.title_en(), before: before.clone(), after: before.clone(), applied: false, note: Some(note), tokens });
                    };
                    match (res, missing) {
                        (Ok(pieces), _) => match folder_levels(&pieces) {
                            Ok(levels) => {
                                let base = match base {
                                    MoveBase::ScanRoot => ctx.entry.root.as_path(),
                                    MoveBase::CurrentFolder => ctx.entry.parent(),
                                };
                                note = Some(format!("→ {}", levels.join("\\")));
                                dest = Some(levels.iter().fold(base.to_path_buf(), |d, l| d.join(l)));
                            }
                            Err((vi, en)) => {
                                stop(&mut steps, tokens, vi.clone());
                                return EvalResult { outcome: Outcome::Error { code: "BAD_FOLDER", vi, en }, dest: None, steps, warnings };
                            }
                        },
                        (Err(e), MissingPolicy::Error) => {
                            stop(&mut steps, tokens, e.message_vi());
                            return EvalResult { outcome: Outcome::Error { code: "META_MISSING", vi: e.message_vi(), en: e.message_en() }, dest: None, steps, warnings };
                        }
                        (Err(e), MissingPolicy::KeepName) => {
                            warnings.push((format!("Giữ thư mục: {}", e.message_vi()), format!("Folder kept: {}", e.message_en())));
                            note = Some(tr("ở lại thư mục cũ vì thiếu dữ liệu", "stays in its folder, data is missing").into());
                        }
                        (Err(e), MissingPolicy::SkipFile) => {
                            stop(&mut steps, tokens, tr("bỏ qua file", "file skipped").into());
                            return EvalResult { outcome: Outcome::Skip { vi: format!("Bỏ qua: {}", e.message_vi()), en: format!("Skipped: {}", e.message_en()) }, dest: None, steps, warnings };
                        }
                    }
                }
                (RuleKind::MoveTo { .. }, _) => {}
            }
            let after = cur.join();
            let applied = after != before || (matches!(r.kind, RuleKind::MoveTo { .. }) && dest.as_deref().is_some_and(|d| d != ctx.entry.parent()));
            steps.push(StepTrace { rule_index: ri, title_vi: r.title_vi(), title_en: r.title_en(), before, after, applied, note, tokens });
        }
        EvalResult { outcome: Outcome::Name(cur.join()), dest, steps, warnings }
    }
}

#[derive(Default)]
struct Counters {
    next: HashMap<(usize, String), i64>,
}

impl Counters {
    fn group(folder: &Path, reset: bool) -> String {
        if reset { crate::names::fold_path(folder) } else { String::new() }
    }
    fn peek(&self, rule: usize, folder: &Path, start: i64, reset: bool) -> i64 {
        self.next.get(&(rule, Self::group(folder, reset))).copied().unwrap_or(start)
    }
    fn commit(&mut self, rule: usize, folder: &Path, start: i64, step: i64, reset: bool) {
        let v = self.next.entry((rule, Self::group(folder, reset))).or_insert(start);
        *v += step;
    }
}

fn apply_target(cur: &mut NameParts, target: Target, is_dir: bool, f: impl Fn(&str) -> String) {
    match target {
        Target::Stem => cur.stem = f(&cur.stem),
        Target::Ext => {
            if let Some(e) = &cur.ext {
                let v = f(e);
                cur.ext = if v.is_empty() { None } else { Some(v) };
            }
        }
        Target::Full => {
            let whole = f(&cur.join());
            *cur = NameParts::split(&whole, is_dir);
        }
    }
}

/// Resolve a key for a file: Table values first, then metadata, then file fields.
pub fn lookup(ctx: &FileCtx, key: &str) -> Option<MetaValue> {
    if let Some(col) = key.strip_prefix("Table.") {
        return ctx.table.and_then(|t| t.get(col)).filter(|v| !v.trim().is_empty()).map(|v| MetaValue::Text(v.clone()));
    }
    if let Some(m) = ctx.meta {
        if let Some(v) = m.get(key) {
            return Some(v.clone());
        }
    }
    if key.starts_with("File.") {
        return crate::metadata::file_fields(ctx.entry).into_iter().find(|f| f.key == key).map(|f| f.value);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fe(id: u64, p: &str) -> FileEntry {
        FileEntry::new(id, PathBuf::from(p), PathBuf::from("C:\\root"), false, 10, None, None)
    }

    fn run(rules: Vec<Rule>, files: &[FileEntry]) -> Vec<String> {
        let c = Compiled::new(&rules).unwrap();
        let ctxs: Vec<FileCtx> = files.iter().map(|e| FileCtx { entry: e, meta: None, table: None }).collect();
        c.eval_all(&ctxs, TimePolicy::AsRecorded)
            .into_iter()
            .map(|r| match r.outcome {
                Outcome::Name(n) => n,
                o => format!("{o:?}"),
            })
            .collect()
    }

    #[test]
    fn find_replace_and_number() {
        let files = vec![fe(1, "C:\\root\\IMG_0412.JPG"), fe(2, "C:\\root\\img_0413.JPG"), fe(3, "C:\\root\\Ảnh bìa.jpg")];
        let rules = vec![
            Rule { condition: Condition { name_glob: "img_*".into(), ..Default::default() }, ..Rule::new(1, RuleKind::FindReplace { find: "IMG_\\d+".into(), replace: "Hue".into(), case_sensitive: false, regex: true, first_only: false, target: Target::Stem }) },
            Rule { condition: Condition { name_glob: "hue*".into(), ..Default::default() }, ..Rule::new(2, RuleKind::default_numbering()) },
            Rule::new(3, RuleKind::default_extension()),
        ];
        assert_eq!(run(rules, &files), vec!["Hue_001.jpg", "Hue_002.jpg", "Ảnh bìa.jpg"]);
    }

    #[test]
    fn literal_find_is_escaped_and_case_insensitive() {
        let files = vec![fe(1, "C:\\root\\a.b(1).txt")];
        let rules = vec![Rule::new(1, RuleKind::FindReplace { find: "B(1)".into(), replace: "x".into(), case_sensitive: false, regex: false, first_only: false, target: Target::Stem })];
        assert_eq!(run(rules, &files), vec!["a.x.txt"]);
    }

    #[test]
    fn insert_remove_case_affix() {
        let files = vec![fe(1, "C:\\root\\hello world.txt")];
        let rules = vec![
            Rule::new(1, RuleKind::Insert { text: "-".into(), position: 5, from_end: false }),
            Rule::new(2, RuleKind::Remove { start: 0, count: 2, from_end: true }),
            Rule::new(3, RuleKind::Case { mode: CaseMode::Title, target: Target::Stem }),
            Rule::new(4, RuleKind::Affix { prefix: "[".into(), suffix: "]".into() }),
        ];
        assert_eq!(run(rules, &files), vec!["[Hello- Wor].txt"]);
    }

    #[test]
    fn normalize_vietnamese() {
        let files = vec![fe(1, "C:\\root\\  Đường   phố Huế:1 .jpg")];
        let rules = vec![Rule::new(1, RuleKind::Normalize { unicode: UnicodeForm::Nfc, strip_diacritics: true, collapse_spaces: true, trim: true, space_to: "-".into(), sanitize: true, replacement: "_".into() })];
        assert_eq!(run(rules, &files), vec!["Duong-pho-Hue_1.jpg"]);
    }

    #[test]
    fn numbering_resets_per_folder() {
        let files = vec![fe(1, "C:\\root\\a\\x.jpg"), fe(2, "C:\\root\\b\\y.jpg"), fe(3, "C:\\root\\a\\z.jpg")];
        let rules = vec![Rule::new(1, RuleKind::Numbering { start: 1, step: 1, width: 2, position: NumPos::Replace, separator: String::new(), reset_per_folder: true })];
        assert_eq!(run(rules, &files), vec!["01.jpg", "01.jpg", "02.jpg"]);
    }

    #[test]
    fn template_pending_and_missing() {
        let files = vec![fe(1, "C:\\root\\a.jpg")];
        let rules = vec![Rule::new(1, RuleKind::default_template())];
        assert_eq!(run(rules.clone(), &files), vec!["Pending"]);
        let meta = crate::metadata::MetadataRecord { fields: vec![], status: crate::metadata::ReadStatus::Ok, parser: "t" };
        let c = Compiled::new(&rules).unwrap();
        let r = c.eval_all(&[FileCtx { entry: &files[0], meta: Some(&meta), table: None }], TimePolicy::AsRecorded);
        assert!(matches!(r[0].outcome, Outcome::Error { code: "META_MISSING", .. }));
        let rules = vec![Rule::new(1, RuleKind::Template { expr: "{Exif.DateTaken}".into(), missing: MissingPolicy::SkipFile, counter_start: 1, counter_step: 1, reset_per_folder: false })];
        let c = Compiled::new(&rules).unwrap();
        let r = c.eval_all(&[FileCtx { entry: &files[0], meta: Some(&meta), table: None }], TimePolicy::AsRecorded);
        assert!(matches!(r[0].outcome, Outcome::Skip { .. }));
    }

    #[test]
    fn table_template() {
        let files = [fe(1, "C:\\root\\IMG_0412.JPG")];
        let mut row = HashMap::new();
        row.insert("Ma".to_string(), "0001".to_string());
        row.insert("Ten".to_string(), "Nón lá".to_string());
        let rules = vec![Rule::new(1, RuleKind::Template { expr: "SP-{Table.Ma}_{Table.Ten:ascii}".into(), missing: MissingPolicy::Error, counter_start: 1, counter_step: 1, reset_per_folder: false })];
        let c = Compiled::new(&rules).unwrap();
        let r = c.eval_all(&[FileCtx { entry: &files[0], meta: None, table: Some(&row) }], TimePolicy::AsRecorded);
        assert_eq!(r[0].outcome, Outcome::Name("SP-0001_Non la.JPG".into()));
    }

    #[test]
    fn bad_regex_reported() {
        let e = Compiled::new(&[Rule::new(1, RuleKind::FindReplace { find: "(".into(), replace: String::new(), case_sensitive: true, regex: true, first_only: false, target: Target::Stem })]);
        assert!(e.is_err());
        assert_eq!(e.err().unwrap().rule_index, 0);
    }

    #[test]
    fn trace_records_each_step() {
        let files = [fe(1, "C:\\root\\IMG_1.jpg")];
        let c = Compiled::new(&[Rule::new(1, RuleKind::default_case()), Rule::new(2, RuleKind::Affix { prefix: "p_".into(), suffix: String::new() })]).unwrap();
        let r = c.eval_all(&[FileCtx { entry: &files[0], meta: None, table: None }], TimePolicy::AsRecorded);
        assert_eq!(r[0].steps.len(), 2);
        assert_eq!(r[0].steps[0].after, "img_1.jpg");
        assert_eq!(r[0].steps[1].after, "p_img_1.jpg");
    }

    fn moved(rules: Vec<Rule>, files: &[FileEntry], meta: Option<&MetadataRecord>) -> Vec<EvalResult> {
        let ctxs: Vec<FileCtx> = files.iter().map(|e| FileCtx { entry: e, meta, table: None }).collect();
        Compiled::new(&rules).unwrap().eval_all(&ctxs, TimePolicy::AsRecorded)
    }

    fn at(folder: &str, base: MoveBase, missing: MissingPolicy) -> Rule {
        Rule::new(1, RuleKind::MoveTo { folder: folder.into(), base, missing })
    }

    #[test]
    fn folder_templates_split_only_what_the_user_typed() {
        let lit = |s: &str| Piece { literal: true, text: s.into() };
        let val = |s: &str| Piece { literal: false, text: s.into() };
        let ok = |p: &[Piece]| folder_levels(p).unwrap();
        assert_eq!(ok(&[val("2024"), lit("\\"), val("05")]), ["2024", "05"]);
        assert_eq!(ok(&[lit("a/b\\")]), ["a", "b"]);
        assert_eq!(ok(&[lit("x\\"), val("AC/DC\\..\\up")]), ["x", "AC_DC_.._up"]);
        assert_eq!(ok(&[val("R.E.M.")]), ["R.E.M"]);
        assert_eq!(ok(&[val("con")]), ["_con"]);
        for bad in [vec![val("..")], vec![lit("..")], vec![lit("a\\..\\b")], vec![lit("\\a")], vec![lit("C:\\a")], vec![lit("a\\\\b")], vec![lit("")], vec![lit("a.\\b")], vec![lit("nul")]] {
            assert!(folder_levels(&bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn move_rule_policies_bases_and_counters() {
        let root = PathBuf::from("root");
        let entry = |id, sub: &str, name: &str| FileEntry::new(id, root.join(sub).join(name), root.clone(), false, 1, None, None);
        let files = [entry(1, "in", "a.jpg"), entry(2, "in", "b.png"), entry(3, "in", "c.jpg")];
        let r = moved(vec![at("{File.Ext}", MoveBase::ScanRoot, MissingPolicy::Error)], &files, None);
        assert_eq!(r[0].dest, Some(root.join("jpg")));
        assert_eq!(r[0].outcome, Outcome::Name("a.jpg".into()), "the name stays");
        assert!(r[0].steps[0].applied);
        let r = moved(vec![at("{File.Ext}", MoveBase::CurrentFolder, MissingPolicy::Error)], &files, None);
        assert_eq!(r[1].dest, Some(root.join("in").join("png")));

        // numbering after the move restarts in each new folder
        let num = Rule::new(2, RuleKind::Numbering { start: 1, step: 1, width: 1, position: NumPos::Replace, separator: String::new(), reset_per_folder: true });
        let names: Vec<Outcome> = moved(vec![at("{File.Ext}", MoveBase::ScanRoot, MissingPolicy::Error), num], &files, None).into_iter().map(|r| r.outcome).collect();
        assert_eq!(names, ["1.jpg", "1.png", "2.jpg"].map(|n| Outcome::Name(n.into())));

        let empty = MetadataRecord { fields: vec![], status: crate::metadata::ReadStatus::Ok, parser: "t" };
        let by = |m| moved(vec![at("{Exif.CameraModel}", MoveBase::ScanRoot, m)], &files[..1], Some(&empty)).remove(0);
        assert!(matches!(by(MissingPolicy::Error).outcome, Outcome::Error { code: "META_MISSING", .. }));
        assert!(matches!(by(MissingPolicy::SkipFile).outcome, Outcome::Skip { .. }));
        let keep = by(MissingPolicy::KeepName);
        assert_eq!((keep.dest, keep.warnings.len()), (None, 1));
        assert_eq!(moved(vec![at("{Exif.CameraModel|\"Khác\"}", MoveBase::ScanRoot, MissingPolicy::Error)], &files[..1], Some(&empty))[0].dest, Some(root.join("Khác")));
        assert_eq!(moved(vec![at("{Exif.CameraModel}", MoveBase::ScanRoot, MissingPolicy::Error)], &files[..1], None)[0].outcome, Outcome::Pending);

        assert!(Compiled::new(&[at("a", MoveBase::ScanRoot, MissingPolicy::Error), at("b", MoveBase::ScanRoot, MissingPolicy::Error)]).is_err(), "one per pipeline");
        assert!(Compiled::new(&[at("{Counter}", MoveBase::ScanRoot, MissingPolicy::Error)]).is_err());
    }

    #[test]
    fn globbing() {
        assert!(glob_match("IMG_*.jp?", "img_0001.jpg"));
        assert!(!glob_match("IMG_*.png", "img_0001.jpg"));
        assert!(glob_match("*", ""));
    }

    #[test]
    fn helpers() {
        assert_eq!(strip_diacritics("Đường phố Huế"), "Duong pho Hue");
        assert_eq!(title_case("hello WORLD-foo"), "Hello World-Foo");
        assert_eq!(sentence_case("HELLO World"), "Hello world");
        assert_eq!(slug("Dọn tên File tải về!!"), "don-ten-file-tai-ve");
    }
}
