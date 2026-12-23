//! Visual language from the Figma file "Smart Rename Studio" (mode "Sáng · tươi"):
//! soft indigo canvas, white cards, violet accent, colourful icon tiles, round
//! corners. Fonts come from Windows itself (Segoe UI, Segoe Fluent Icons,
//! Consolas), so nothing is downloaded or bundled.

use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, Response, RichText, Sense, Shadow, Stroke, Ui,
};
use std::sync::RwLock;

/// Height of every field, drop-down, number box and button, so that whatever
/// stands on one line lines up.
pub const CONTROL_H: f32 = 32.0;
/// Chips and small helper buttons: a step below the controls.
const ICON_BUTTON: f32 = 28.0;
const BADGE_H: f32 = 20.0;
const NUMBER_W: f32 = 76.0;
const FIELD_PAD: Margin = Margin::symmetric(12, 4); // as the drop-downs
/// Corners of fields, drop-downs and buttons. Cards are rounder.
const RADIUS: u8 = 6;

#[derive(Clone, Copy)]
#[allow(dead_code)]
pub struct Pal {
    pub dark: bool,
    pub canvas: Color32,
    pub surface: Color32,
    pub subtle: Color32,
    pub hover: Color32,
    pub border: Color32,
    pub border_soft: Color32,
    pub border_strong: Color32,
    pub text: Color32,
    pub text2: Color32,
    pub text3: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub accent_dark: Color32,
    pub nav_bg: Color32,
    pub nav_active: Color32,
    pub nav_text: Color32,
}

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub const ACCENTS: [(u32, &str, &str); 5] =
    [(0x5B47F5, "Tím", "Violet"), (0x2563EB, "Xanh dương", "Blue"), (0x0F9488, "Xanh ngọc", "Teal"), (0xE11D48, "Hồng", "Rose"), (0xEA6A0C, "Cam", "Orange")];

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

impl Pal {
    pub fn new(dark: bool, accent: usize) -> Pal {
        let a = hex(ACCENTS[accent.min(ACCENTS.len() - 1)].0);
        if !dark {
            Pal {
                dark,
                canvas: hex(0xF4F6FF),
                surface: hex(0xFFFFFF),
                subtle: hex(0xF8F9FF),
                hover: hex(0xEEF0FF),
                border: hex(0xE3E6F5),
                border_soft: hex(0xEEF0FA),
                border_strong: hex(0xD2D7EE),
                text: hex(0x1A1C3B),
                text2: hex(0x575C7E),
                text3: hex(0x6B7094),
                accent: a,
                accent_soft: mix(a, Color32::WHITE, 0.88),
                accent_dark: mix(a, Color32::BLACK, 0.22),
                nav_bg: hex(0xFFFFFF),
                nav_active: mix(a, Color32::WHITE, 0.88),
                nav_text: hex(0x3B3F61),
            }
        } else {
            let a2 = mix(a, Color32::WHITE, 0.25);
            Pal {
                dark,
                canvas: hex(0x12131F),
                surface: hex(0x1B1C2B),
                subtle: hex(0x222336),
                hover: hex(0x2A2B42),
                border: hex(0x2F3149),
                border_soft: hex(0x26283C),
                border_strong: hex(0x3B3E5C),
                text: hex(0xECEDFA),
                text2: hex(0xB4B7D3),
                text3: hex(0x8B8FB0),
                accent: a2,
                accent_soft: mix(a, hex(0x1B1C2B), 0.78),
                accent_dark: mix(a, Color32::WHITE, 0.55),
                nav_bg: hex(0x171826),
                nav_active: mix(a, hex(0x171826), 0.75),
                nav_text: hex(0xC9CBE4),
            }
        }
    }
}

static PAL: RwLock<Option<Pal>> = RwLock::new(None);

pub fn pal() -> Pal {
    PAL.read().ok().and_then(|p| *p).unwrap_or_else(|| Pal::new(false, 0))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Ok,
    Warn,
    Err,
    Temp,
    Neutral,
    Accent,
}

impl Tone {
    /// (background, foreground)
    pub fn colors(self) -> (Color32, Color32) {
        let p = pal();
        if !p.dark {
            match self {
                Tone::Ok => (hex(0xDCF7E9), hex(0x0B7A47)),
                Tone::Warn => (hex(0xFFF0D4), hex(0x8F4E00)),
                Tone::Err => (hex(0xFFE3E7), hex(0xC0183A)),
                Tone::Temp => (hex(0xECE6FF), hex(0x5A2ED6)),
                Tone::Neutral => (hex(0xEFF1F8), hex(0x4B5072)),
                Tone::Accent => (p.accent_soft, p.accent_dark),
            }
        } else {
            match self {
                Tone::Ok => (hex(0x123A2A), hex(0x5FE0A0)),
                Tone::Warn => (hex(0x3D2E10), hex(0xFFC266)),
                Tone::Err => (hex(0x3F1622), hex(0xFF7A93)),
                Tone::Temp => (hex(0x2C2352), hex(0xB9A4FF)),
                Tone::Neutral => (hex(0x2A2C40), hex(0xB4B7D3)),
                Tone::Accent => (p.accent_soft, p.accent_dark),
            }
        }
    }
}

/// Colourful icon tiles of the sidebar (background, glyph), light mode values
/// from Figma; dark mode uses a translucent version of the glyph colour.
pub fn tile(kind: usize) -> (Color32, Color32) {
    const T: [(u32, u32); 8] = [
        (0xFFF2D6, 0xD98A00),
        (0xEEEAFF, 0x5B47F5),
        (0xDDF6F3, 0x0F9488),
        (0xDCF7E9, 0x15924F),
        (0xE1EDFF, 0x2563EB),
        (0xFFE6EA, 0xE11D48),
        (0xFFEBDD, 0xEA6A0C),
        (0xEEF0F6, 0x5B6283),
    ];
    let (bg, fg) = T[kind % T.len()];
    if pal().dark {
        let f = hex(fg);
        (mix(f, hex(0x171826), 0.78), mix(f, Color32::WHITE, 0.25))
    } else {
        (hex(bg), hex(fg))
    }
}

// ------------------------------------------------------------------ fonts

pub fn sb() -> FontFamily {
    FontFamily::Name("sb".into())
}
pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}
pub fn icons() -> FontFamily {
    FontFamily::Name("icons".into())
}

fn read_font(names: &[&str]) -> Option<Vec<u8>> {
    let dir = std::env::var_os("WINDIR").map(std::path::PathBuf::from).unwrap_or_else(|| "C:\\Windows".into()).join("Fonts");
    names.iter().find_map(|n| std::fs::read(dir.join(n)).ok())
}

const MONO_DROP: f32 = 0.12;

pub fn install_fonts(ctx: &egui::Context) {
    use std::sync::Arc;
    let mut f = egui::FontDefinitions::default();
    let mut add = |key: &str, files: &[&str]| -> bool {
        match read_font(files) {
            Some(b) => {
                // The monospace glyphs sit higher in their row than Segoe UI does.
                let tweak = egui::FontTweak { y_offset_factor: if key == "mono" { MONO_DROP } else { 0.0 }, ..Default::default() };
                f.font_data.insert(key.to_string(), Arc::new(egui::FontData::from_owned(b).tweak(tweak)));
                true
            }
            None => false,
        }
    };
    let regular = add("segoe", &["segoeui.ttf"]);
    let semibold = add("segoe_sb", &["seguisb.ttf", "segoeuib.ttf"]);
    let boldf = add("segoe_b", &["segoeuib.ttf", "seguisb.ttf"]);
    let icon = add("icons", &["SegoeIcons.ttf", "segmdl2.ttf"]);
    let mono = add("mono", &["CascadiaMono.ttf", "consola.ttf"]);
    let emoji = add("emoji_win", &["seguiemj.ttf"]);

    let prop = f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut p = Vec::new();
    if regular {
        p.push("segoe".to_string());
    }
    p.extend(prop.iter().cloned());
    if emoji {
        p.push("emoji_win".into());
    }
    f.families.insert(FontFamily::Proportional, p.clone());
    let with = |first: &str, ok: bool| -> Vec<String> {
        let mut v = Vec::new();
        if ok {
            v.push(first.to_string());
        }
        v.extend(p.iter().cloned());
        v
    };
    f.families.insert(sb(), with("segoe_sb", semibold));
    f.families.insert(bold(), with("segoe_b", boldf));
    f.families.insert(icons(), with("icons", icon));
    if mono {
        f.families.entry(FontFamily::Monospace).or_default().insert(0, "mono".into());
    }
    ctx.set_fonts(f);
}

// ------------------------------------------------------------------ style

pub fn apply(ctx: &egui::Context, dark: bool, accent: usize) {
    let p = Pal::new(dark, accent);
    if let Ok(mut g) = PAL.write() {
        *g = Some(p);
    }
    let theme = if dark { egui::Theme::Dark } else { egui::Theme::Light };
    ctx.set_theme(theme);
    ctx.style_mut_of(theme, |s| {
        use egui::TextStyle as T;
        s.text_styles.insert(T::Small, FontId::new(12.0, FontFamily::Proportional));
        s.text_styles.insert(T::Body, FontId::new(14.0, FontFamily::Proportional));
        s.text_styles.insert(T::Button, FontId::new(14.0, FontFamily::Proportional));
        s.text_styles.insert(T::Heading, FontId::new(24.0, bold()));
        s.text_styles.insert(T::Monospace, FontId::new(13.0, FontFamily::Monospace));
        s.spacing.item_spacing = vec2(8.0, 6.0);
        s.spacing.button_padding = vec2(12.0, 6.0);
        s.spacing.interact_size = vec2(36.0, CONTROL_H);
        s.spacing.combo_width = 160.0;
        s.spacing.text_edit_width = 220.0;
        s.spacing.scroll.bar_width = 8.0;
        s.spacing.scroll.floating = true;
        s.spacing.menu_margin = Margin::same(8);
        s.spacing.window_margin = Margin::same(20);
        s.interaction.selectable_labels = false;

        let v = &mut s.visuals;
        *v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = p.canvas;
        v.window_fill = p.surface;
        v.extreme_bg_color = if dark { hex(0x161726) } else { p.surface };
        v.faint_bg_color = p.subtle;
        v.code_bg_color = p.subtle;
        v.override_text_color = Some(p.text);
        v.hyperlink_color = p.accent;
        v.selection.bg_fill = p.accent_soft;
        v.selection.stroke = Stroke::new(1.0_f32, p.accent);
        v.window_corner_radius = CornerRadius::same(18);
        v.menu_corner_radius = CornerRadius::same(12);
        v.window_stroke = Stroke::new(1.0_f32, p.border);
        v.window_shadow = Shadow { offset: [0, 12], blur: 36, spread: 0, color: Color32::from_black_alpha(if dark { 120 } else { 40 }) };
        v.popup_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(if dark { 100 } else { 28 }) };
        v.text_cursor.stroke = Stroke::new(2.0_f32, p.accent);
        v.striped = false;
        v.slider_trailing_fill = true;
        v.indent_has_left_vline = false;
        v.interact_cursor = Some(egui::CursorIcon::PointingHand);
        let r = CornerRadius::same(RADIUS);
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = p.surface;
        w.noninteractive.weak_bg_fill = p.surface;
        w.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
        w.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
        w.noninteractive.corner_radius = r;
        w.inactive.bg_fill = p.subtle;
        w.inactive.weak_bg_fill = p.surface;
        w.inactive.bg_stroke = Stroke::new(1.0_f32, p.border_strong);
        w.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
        w.inactive.corner_radius = r;
        w.hovered.bg_fill = p.hover;
        w.hovered.weak_bg_fill = p.hover;
        w.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent);
        w.hovered.fg_stroke = Stroke::new(1.5_f32, p.text);
        w.hovered.corner_radius = r;
        w.hovered.expansion = 0.0;
        w.active.bg_fill = p.accent_soft;
        w.active.weak_bg_fill = p.accent_soft;
        w.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
        w.active.fg_stroke = Stroke::new(1.5_f32, p.accent_dark);
        w.active.corner_radius = r;
        w.active.expansion = 0.0;
        w.open = w.hovered;
    });
}

// ------------------------------------------------------------------ widgets

#[allow(dead_code)]
pub mod ic {
    pub const ADD: char = '\u{E710}';
    pub const CANCEL: char = '\u{E711}';
    pub const SETTINGS: char = '\u{E713}';
    pub const SEARCH: char = '\u{E721}';
    pub const REFRESH: char = '\u{E72C}';
    pub const STAR: char = '\u{E734}';
    pub const STAR_FILL: char = '\u{E735}';
    pub const CHECK: char = '\u{E73E}';
    pub const DELETE: char = '\u{E74D}';
    pub const SAVE: char = '\u{E74E}';
    pub const UP: char = '\u{E70E}';
    pub const DOWN: char = '\u{E70D}';
    pub const RIGHT: char = '\u{E76C}';
    pub const ARROW: char = '\u{E72A}';
    pub const UNDO: char = '\u{E7A7}';
    pub const WARN: char = '\u{E7BA}';
    pub const HISTORY: char = '\u{E81C}';
    pub const DOC: char = '\u{E8A5}';
    pub const FOLDER: char = '\u{E8B7}';
    pub const OPEN: char = '\u{E8E5}';
    pub const LIBRARY: char = '\u{E8F1}';
    pub const VIEW: char = '\u{E890}';
    pub const INFO: char = '\u{E946}';
    pub const BOLT: char = '\u{E945}';
    pub const LIST: char = '\u{E8FD}';
    pub const CHECKLIST: char = '\u{E9D5}';
    pub const TAG: char = '\u{E8EC}';
    pub const GRID: char = '\u{E80A}';
    pub const COPY: char = '\u{E8C8}';
    pub const PLAY: char = '\u{E768}';
    pub const STOP: char = '\u{E71A}';
    pub const IMPORT: char = '\u{E8B5}';
    pub const EXPORT: char = '\u{EDE1}';
    pub const FILTER: char = '\u{E71C}';
    pub const PHOTO: char = '\u{E91B}';
    pub const MUSIC: char = '\u{E8D6}';
    pub const VIDEO: char = '\u{E714}';
    pub const DOWNLOAD: char = '\u{E896}';
    pub const SHIELD: char = '\u{EA18}';
    pub const WIN_MIN: char = '\u{E921}';
    pub const WIN_MAX: char = '\u{E922}';
    pub const WIN_RESTORE: char = '\u{E923}';
    pub const WIN_CLOSE: char = '\u{E8BB}';
}

pub fn icon(c: char, size: f32, color: Color32) -> RichText {
    RichText::new(c.to_string()).family(icons()).size(size).color(color)
}

pub fn semi(text: impl Into<String>) -> RichText {
    RichText::new(text).family(sb())
}

pub fn h1(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).family(bold()).size(24.0).color(pal().text));
}

pub fn h2(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).family(sb()).size(16.0).color(pal().text));
}

pub fn muted(text: impl Into<String>) -> RichText {
    RichText::new(text).color(pal().text3).size(13.0)
}

pub fn caption(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text.to_uppercase()).family(sb()).size(11.0).color(pal().text3));
}

pub fn card() -> Frame {
    let p = pal();
    Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(16))
        .shadow(Shadow { offset: [0, 2], blur: 10, spread: 0, color: Color32::from_black_alpha(if p.dark { 60 } else { 8 }) })
}

/// A clickable card. Its click area is registered *before* its contents, so
/// buttons, stars and checkboxes inside the card keep their own clicks and
/// only clicks on the empty part of the card reach `response`.
/// (Calling `response.interact(Sense::click())` after `Frame::show` puts the
/// card on top of its children and swallows their clicks — see L-25.)
pub fn click_card<R>(ui: &mut egui::Ui, frame: Frame, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    ui.scope_builder(egui::UiBuilder::new().sense(egui::Sense::click()), |ui| frame.show(ui, add).inner)
}

pub fn soft_card(fill: Color32) -> Frame {
    Frame::new().fill(fill).corner_radius(CornerRadius::same(12)).inner_margin(Margin::same(12))
}

pub fn primary(text: &str) -> egui::Button<'static> {
    let p = pal();
    egui::Button::new(RichText::new(text.to_string()).family(sb()).size(14.0).color(Color32::WHITE))
        .fill(p.accent)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(RADIUS))
        .min_size(vec2(0.0, CONTROL_H))
}

pub fn primary_icon(c: char, text: &str) -> egui::Button<'static> {
    let p = pal();
    let mut job = egui::text::LayoutJob::default();
    job.append(&c.to_string(), 0.0, egui::TextFormat { font_id: FontId::new(14.0, icons()), color: Color32::WHITE, valign: egui::Align::Center, ..Default::default() });
    job.append(text, 8.0, egui::TextFormat { font_id: FontId::new(14.0, sb()), color: Color32::WHITE, valign: egui::Align::Center, ..Default::default() });
    egui::Button::new(job).fill(p.accent).stroke(Stroke::NONE).corner_radius(CornerRadius::same(RADIUS)).min_size(vec2(0.0, CONTROL_H))
}

pub fn secondary(text: &str) -> egui::Button<'static> {
    let p = pal();
    egui::Button::new(RichText::new(text.to_string()).family(sb()).size(13.5).color(p.text))
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.border_strong))
        .corner_radius(CornerRadius::same(RADIUS))
        .min_size(vec2(0.0, CONTROL_H))
}

/// An icon glyph followed by text, for buttons and menus.
pub fn icon_label(c: char, text: &str, color: Color32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.append(&c.to_string(), 0.0, egui::TextFormat { font_id: FontId::new(13.0, icons()), color: pal().accent, valign: egui::Align::Center, ..Default::default() });
    job.append(text, 7.0, egui::TextFormat { font_id: FontId::new(13.5, sb()), color, valign: egui::Align::Center, ..Default::default() });
    job
}

/// Secondary button with a leading icon glyph.
pub fn icon_text(c: char, text: &str) -> egui::Button<'static> {
    let p = pal();
    egui::Button::new(icon_label(c, text, p.text)).fill(p.surface).stroke(Stroke::new(1.0_f32, p.border_strong)).corner_radius(CornerRadius::same(RADIUS)).min_size(vec2(0.0, CONTROL_H))
}

pub fn danger(text: &str) -> egui::Button<'static> {
    let (bg, fg) = Tone::Err.colors();
    egui::Button::new(RichText::new(text.to_string()).family(sb()).size(13.5).color(fg)).fill(bg).stroke(Stroke::NONE).corner_radius(CornerRadius::same(RADIUS)).min_size(vec2(0.0, CONTROL_H))
}

/// A button as wide as its column, with its text in the middle.
pub fn wide(ui: &mut Ui, enabled: bool, button: egui::Button<'_>) -> Response {
    ui.vertical_centered_justified(|ui| ui.add_enabled(enabled, button.min_size(vec2(0.0, 36.0)))).inner
}

/// Small square icon button.
pub fn icon_button(ui: &mut Ui, c: char, tip: &str) -> Response {
    let p = pal();
    let b = egui::Button::new(icon(c, 12.0, p.text2)).fill(Color32::TRANSPARENT).stroke(Stroke::NONE).corner_radius(CornerRadius::same(RADIUS)).min_size(vec2(ICON_BUTTON, ICON_BUTTON));
    // egui makes every button at least `interact_size` high
    let old = (ui.spacing().interact_size, ui.spacing().button_padding);
    ui.spacing_mut().interact_size.y = ICON_BUTTON;
    ui.spacing_mut().button_padding = vec2(0.0, 0.0);
    let r = ui.add(b);
    (ui.spacing_mut().interact_size, ui.spacing_mut().button_padding) = old;
    r.on_hover_text(tip)
}

// ------------------------------------------------------------------ choices

/// Space between two choices, in both directions.
const CHOICE_GAP: f32 = 8.0;
/// Widest choice in a side panel; two of them fill it.
pub const CHOICE_MAX: f32 = 180.0;

fn choice(text: &str, selected: bool) -> egui::Button<'static> {
    let p = pal();
    let (fill, stroke, color) = if selected { (p.accent_soft, p.accent, p.accent_dark) } else { (p.surface, p.border_strong, p.text2) };
    egui::Button::new(RichText::new(text).family(sb()).size(12.5).color(color)).fill(fill).stroke(Stroke::new(1.0_f32, stroke)).corner_radius(CornerRadius::same(RADIUS)).truncate()
}

fn widest<'a>(ui: &Ui, family: FontFamily, texts: impl Iterator<Item = &'a str>) -> f32 {
    let font = FontId::new(12.5, family);
    texts.map(|t| ui.painter().layout_no_wrap(t.to_string(), font.clone(), Color32::BLACK).size().x).fold(0.0, f32::max).ceil()
}

/// As many columns as fit, but no more than the number of rows needs: four
/// cells that do not fit in one row become 2 + 2, not 3 + 1.
fn grid_columns(room: f32, cell: f32, count: usize) -> usize {
    let fit = (((room + CHOICE_GAP) / (cell + CHOICE_GAP)).floor() as usize).clamp(1, count.max(1));
    count.max(1).div_ceil(count.max(1).div_ceil(fit))
}

/// Equal cells that fill the width, as the fields below them do, unless that
/// makes them wider than `max`.
fn grid(ui: &mut Ui, count: usize, min: f32, max: f32, mut add: impl FnMut(&mut Ui, usize)) {
    let room = ui.available_width();
    let cols = grid_columns(room, min, count);
    let rows = count.div_ceil(cols);
    let step = ((room + CHOICE_GAP) / cols as f32).min(max.max(min) + CHOICE_GAP);
    let size = vec2(step * cols as f32 - CHOICE_GAP, rows as f32 * (CONTROL_H + CHOICE_GAP) - CHOICE_GAP);
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    for i in 0..count {
        let (col, row) = ((i % cols) as f32, (i / cols) as f32);
        // whole pixels keep the edges sharp and the last column at the edge
        let x = |n: f32| (area.left() + n * step).round();
        let top = area.top() + row * (CONTROL_H + CHOICE_GAP);
        let cell = egui::Rect::from_min_max(egui::pos2(x(col), top), egui::pos2(x(col + 1.0) - CHOICE_GAP, top + CONTROL_H));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(cell).layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)));
        child.spacing_mut().button_padding.x = 4.0;
        add(&mut child, i);
    }
}

/// A group of choices in equal cells. Returns the one that was clicked.
pub fn choices<T: Copy>(ui: &mut Ui, max: f32, items: &[(T, &str)], selected: impl Fn(T) -> bool) -> Option<T> {
    let min = widest(ui, sb(), items.iter().map(|x| x.1)) + 16.0;
    let mut clicked = None;
    grid(ui, items.len(), min, max, |ui, i| {
        if ui.add(choice(items[i].1, selected(items[i].0))).clicked() {
            clicked = Some(items[i].0);
        }
    });
    clicked
}

/// A few equally wide choices next to other things, in the order of the layout.
/// With `shrink`, each one gets only the width it needs where they do not fit.
/// A row that measures its contents must not use that: it would settle on the
/// smaller size and never offer more.
pub fn choice_row<T: Copy>(ui: &mut Ui, shrink: bool, items: &[(T, &str)], selected: impl Fn(T) -> bool) -> Option<T> {
    let same = (widest(ui, sb(), items.iter().map(|x| x.1)) + 24.0).max(72.0);
    let fits = !shrink || (same + CHOICE_GAP) * items.len() as f32 - CHOICE_GAP <= ui.available_width();
    let mut clicked = None;
    ui.spacing_mut().item_spacing.x = CHOICE_GAP;
    for (value, text) in items {
        let w = if fits { same } else { widest(ui, sb(), std::iter::once(*text)) + 24.0 };
        if ui.add_sized(vec2(w, CONTROL_H), choice(text, selected(*value))).clicked() {
            clicked = Some(*value);
        }
    }
    clicked
}

/// Buttons that insert a piece of text into a field: label and tooltip.
/// Returns the index of the one that was clicked.
pub fn tokens(ui: &mut Ui, items: &[(&str, &str)]) -> Option<usize> {
    let min = (widest(ui, FontFamily::Proportional, items.iter().map(|x| x.0)) + 16.0).min(CHOICE_MAX);
    let mut clicked = None;
    grid(ui, items.len(), min, CHOICE_MAX, |ui, i| {
        let (text, tip) = items[i];
        if ui.add(egui::Button::new(RichText::new(text).size(12.5)).fill(pal().subtle).truncate()).on_hover_text(tip).clicked() {
            clicked = Some(i);
        }
    });
    clicked
}

// ------------------------------------------------------------------ fields

/// Placeholder text. Its colour is set here because `override_text_color` would
/// otherwise paint it like a real value.
pub fn hint(text: &str) -> RichText {
    RichText::new(text).color(pal().text3)
}

/// A one-line text field: as high as the controls around it, text in the middle.
pub fn input<'a>(text: &'a mut String, placeholder: &str) -> egui::TextEdit<'a> {
    egui::TextEdit::singleline(text)
        .hint_text(hint(placeholder))
        .hint_text_font(egui::TextStyle::Body)
        .margin(FIELD_PAD)
        .min_size(vec2(0.0, CONTROL_H))
        .vertical_align(egui::Align::Center)
        .desired_width(f32::INFINITY)
}

/// `input` that shows its text and placeholder on `width` points in total.
pub fn input_sized<'a>(text: &'a mut String, placeholder: &str, width: f32) -> egui::TextEdit<'a> {
    input(text, placeholder).desired_width(width - FIELD_PAD.sum().x)
}

/// The whole box of an `input`: egui reports only the part inside its margin.
pub fn input_rect(r: &Response) -> egui::Rect {
    r.rect + FIELD_PAD
}

/// Width `input_sized` needs so that the placeholder is not cut off.
pub fn input_width(ui: &Ui, placeholder: &str) -> f32 {
    let g = ui.painter().layout_no_wrap(placeholder.to_string(), egui::TextStyle::Body.resolve(ui.style()), Color32::BLACK);
    g.size().x.ceil() + FIELD_PAD.sum().x + 2.0
}

/// A text field of several lines, with the same edges as `input`.
pub fn input_area(text: &mut String, rows: usize) -> egui::TextEdit<'_> {
    egui::TextEdit::multiline(text).margin(Margin { top: 7, bottom: 7, ..FIELD_PAD }).desired_rows(rows).desired_width(f32::INFINITY)
}

/// A number box. All of them have the same size.
pub fn number(ui: &mut Ui, value: egui::DragValue<'_>) -> Response {
    ui.add_sized(vec2(NUMBER_W, CONTROL_H), value)
}

/// Scrolling contents of a side panel. The scroll bar gets a strip of its own
/// (see `side_frame`) instead of covering the right edge of the cards.
pub fn side_scroll<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_max_width(ui.available_width() - SCROLL_STRIP as f32);
            add(ui)
        })
        .inner
}
pub const SCROLL_STRIP: i8 = 10;

/// `side_scroll` for the middle of the window, whose frame has an even margin:
/// the strip is taken from that margin, so the cards still line up with the header.
pub fn main_scroll<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut area = ui.available_rect_before_wrap();
    area.max.x += SCROLL_STRIP as f32;
    ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| side_scroll(ui, add)).inner
}

// ------------------------------------------------------------------ labels

fn badge_galley(ui: &Ui, text: &str, color: Color32) -> std::sync::Arc<egui::Galley> {
    ui.painter().layout_no_wrap(text.to_string(), FontId::new(11.5, sb()), color)
}

pub fn badge_width(ui: &Ui, text: &str) -> f32 {
    badge_galley(ui, text, Color32::BLACK).size().x + 16.0
}

/// Status pill. It is painted at a fixed height: a `Frame` would grow with the row.
pub fn badge(ui: &mut Ui, text: &str, tone: Tone) -> Response {
    let (bg, fg) = tone.colors();
    let galley = badge_galley(ui, text, fg);
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 16.0, BADGE_H), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, text));
    ui.painter().rect_filled(rect, CornerRadius::same(99), bg);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, fg);
    resp
}

/// Coloured square with an icon.
pub fn icon_tile(ui: &mut Ui, bg: Color32, fg: Color32, glyph: char, size: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::same(8), bg);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, glyph, FontId::new((size * 0.48).round(), icons()), fg);
}

/// Coloured square with the number of a step.
pub fn number_tile(ui: &mut Ui, n: usize, bg: Color32, fg: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::same(7), bg);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, n, FontId::new(12.0, sb()), fg);
}

pub fn stat(ui: &mut Ui, value: &str, label: &str, tone: Tone, width: f32) {
    let (bg, fg) = tone.colors();
    soft_card(bg).show(ui, |ui| {
        ui.set_width(width);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(RichText::new(value).family(bold()).size(24.0).color(fg));
            ui.add(egui::Label::new(RichText::new(label).size(12.5).color(fg)).truncate());
        });
    });
}

/// A row of equally wide statistics over the whole width; two rows where one is too narrow.
pub fn stats(ui: &mut Ui, items: &[(String, &str, Tone)]) {
    let gap = ui.spacing().item_spacing.x;
    let width = |n: usize| (ui.available_width() - (n - 1) as f32 * gap) / n as f32 - 24.0;
    let per_row = if width(items.len()) < 90.0 { items.len().div_ceil(2) } else { items.len() };
    let w = width(per_row).floor();
    for row in items.chunks(per_row) {
        ui.horizontal(|ui| {
            for (value, label, tone) in row {
                stat(ui, value, label, *tone, w);
            }
        });
    }
}

/// Whether the available width is another one than in the last frame. A table
/// with resizable columns keeps their widths, so it has to be reset then.
pub fn width_changed(ui: &Ui) -> bool {
    let (id, w) = (ui.id().with("last-width"), ui.available_width());
    let old = ui.data_mut(|d| std::mem::replace(d.get_temp_mut_or(id, w), w));
    (old - w).abs() > 0.5
}

pub fn nav_item(ui: &mut Ui, glyph: char, tile_ix: usize, label: &str, active: bool, badge: Option<(String, Tone)>) -> Response {
    let p = pal();
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 40.0), Sense::click());
    let painter = ui.painter();
    let bg = if active {
        p.nav_active
    } else if resp.hovered() {
        p.hover
    } else {
        Color32::TRANSPARENT
    };
    painter.rect_filled(rect, CornerRadius::same(10), bg);
    let (tb, tf) = tile(tile_ix);
    let t = egui::Rect::from_min_size(rect.min + vec2(7.0, 6.0), vec2(28.0, 28.0));
    painter.rect_filled(t, CornerRadius::same(8), tb);
    painter.text(t.center(), Align2::CENTER_CENTER, glyph.to_string(), FontId::new(14.0, icons()), tf);
    let fam = if active { sb() } else { FontFamily::Proportional };
    painter.text(pos2(t.right() + 11.0, rect.center().y), Align2::LEFT_CENTER, label, FontId::new(14.0, fam), if active { p.text } else { p.nav_text });
    if let Some((b, tone)) = badge {
        let (bb, bf) = tone.colors();
        let galley = painter.layout_no_wrap(b, FontId::new(11.0, sb()), bf);
        let bw = galley.size().x + 12.0;
        let br = egui::Rect::from_center_size(pos2(rect.right() - 8.0 - bw / 2.0, rect.center().y), vec2(bw, 18.0));
        painter.rect_filled(br, CornerRadius::same(9), bb);
        painter.galley(pos2(br.left() + 6.0, br.center().y - galley.size().y / 2.0), galley, bf);
    }
    if active {
        let bar = egui::Rect::from_min_size(pos2(rect.left() - 10.0, rect.top() + 10.0), vec2(3.0, 20.0));
        painter.rect_filled(bar, CornerRadius::same(2), p.accent);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Dashed rounded rectangle (drop zone).
pub fn dashed_rect(ui: &Ui, rect: egui::Rect, color: Color32) {
    let painter = ui.painter();
    let pts = [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom(), rect.left_top()];
    for w in pts.windows(2) {
        let shapes = egui::Shape::dashed_line(&[w[0], w[1]], Stroke::new(1.5_f32, color), 8.0, 6.0);
        painter.extend(shapes);
    }
}


/// Horizontal step indicator used by the mapping wizard.
pub fn steps(ui: &mut Ui, labels: &[&str], current: usize) -> Option<usize> {
    let p = pal();
    let mut clicked = None;
    ui.horizontal(|ui| {
        for (i, l) in labels.iter().enumerate() {
            let done = i < current;
            let on = i == current;
            let (bg, fg) = if on {
                (p.accent, Color32::WHITE)
            } else if done {
                (p.accent_soft, p.accent_dark)
            } else {
                (p.subtle, p.text3)
            };
            let txt = if done { ic::CHECK.to_string() } else { (i + 1).to_string() };
            let fam = if done { icons() } else { sb() };
            let (c, r) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
            ui.painter().circle_filled(c.center(), 13.0, bg);
            ui.painter().text(c.center(), Align2::CENTER_CENTER, txt, FontId::new(12.0, fam), fg);
            let r2 = ui.add(egui::Label::new(RichText::new(*l).family(if on { sb() } else { FontFamily::Proportional }).size(13.0).color(if on { p.text } else { p.text2 })).sense(Sense::click()));
            if r.clicked() || r2.clicked() {
                clicked = Some(i);
            }
            if i + 1 < labels.len() {
                ui.label(RichText::new("—").color(p.border_strong));
            }
        }
    });
    clicked
}

// ------------------------------------------------------------------ check box & switch

/// A clearly visible check box: rounded square, filled with the accent colour
/// and a white tick when on. Use `ui.add(theme::Check::new(&mut v, "label"))`.
pub struct Check<'a> {
    value: &'a mut bool,
    text: egui::WidgetText,
}

impl<'a> Check<'a> {
    pub fn new(value: &'a mut bool, text: impl Into<egui::WidgetText>) -> Self {
        Check { value, text: text.into() }
    }
}

impl egui::Widget for Check<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = pal();
        let bx = 18.0;
        let gap = 8.0;
        let galley = if self.text.is_empty() {
            None
        } else {
            let wrap = (ui.available_width() - bx - gap).max(40.0);
            Some(self.text.into_galley(ui, Some(egui::TextWrapMode::Wrap), wrap, egui::TextStyle::Body))
        };
        let w = bx + galley.as_ref().map(|g| gap + g.size().x).unwrap_or(0.0);
        let h = galley.as_ref().map(|g| g.size().y).unwrap_or(0.0).max(bx + 4.0);
        let (rect, mut resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
        if resp.clicked() {
            *self.value = !*self.value;
            resp.mark_changed();
        }
        let on = *self.value;
        let label = galley.as_ref().map(|g| g.text().to_string()).unwrap_or_default();
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), on, &label));
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let b = egui::Rect::from_center_size(pos2(rect.left() + bx / 2.0, rect.center().y), vec2(bx, bx));
            let cr = CornerRadius::same(5);
            if on {
                let fill = if resp.hovered() { p.accent_dark } else { p.accent };
                painter.rect_filled(b, cr, fill);
                let pts = vec![pos2(b.left() + 4.5, b.center().y + 0.5), pos2(b.left() + 7.5, b.bottom() - 5.0), pos2(b.right() - 4.0, b.top() + 5.0)];
                painter.add(egui::Shape::line(pts, Stroke::new(2.0_f32, Color32::WHITE)));
            } else {
                painter.rect_filled(b, cr, p.surface);
                let st = if resp.hovered() { p.accent } else { p.border_strong };
                painter.rect_stroke(b, cr, Stroke::new(1.5_f32, st), egui::StrokeKind::Inside);
            }
            if let Some(g) = galley {
                let pos = pos2(b.right() + gap, rect.center().y - g.size().y / 2.0);
                painter.galley(pos, g, p.text);
            }
        }
        resp
    }
}

/// An on/off switch used for settings rows.
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let p = pal();
    let size = vec2(40.0, 22.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let v = *on;
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), v, ""));
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool_responsive(resp.id, v);
        let off_col = if p.dark { p.border_strong } else { Color32::from_rgb(0xCB, 0xD0, 0xE0) };
        let bg = off_col.lerp_to_gamma(p.accent, t);
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(11), bg);
        let x = egui::lerp((rect.left() + 11.0)..=(rect.right() - 11.0), t);
        painter.circle_filled(pos2(x, rect.center().y), 8.0, Color32::WHITE);
    }
    resp
}

#[cfg(test)]
mod click_card_tests {
    use super::*;
    use eframe::egui::{pos2, Event, PointerButton, RawInput, Rect};

    /// Runs a few frames of a card with a button inside and clicks at `at`
    /// (a point inside the button, or inside the card but outside the button).
    fn click(on_button: bool) -> (bool, bool) {
        let ctx = egui::Context::default();
        let (mut button_clicked, mut card_clicked) = (false, false);
        let mut target = Rect::NOTHING;
        let mut run = |events: Vec<Event>, target: &mut Rect| {
            let raw = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))), events, ..Default::default() };
            let _ = ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let resp = click_card(ui, Frame::new().inner_margin(14.0), |ui| {
                        ui.set_width(300.0);
                        ui.set_height(100.0);
                        let b = ui.add(egui::Button::new("star"));
                        button_clicked |= b.clicked();
                        b.rect
                    });
                    card_clicked |= resp.response.clicked();
                    *target = if on_button { resp.inner } else { Rect::from_center_size(resp.response.rect.right_bottom() - vec2(20.0, 20.0), vec2(2.0, 2.0)) };
                });
            });
        };
        run(vec![], &mut target);
        let c = target.center();
        run(vec![Event::PointerMoved(c)], &mut target);
        run(vec![Event::PointerButton { pos: c, button: PointerButton::Primary, pressed: true, modifiers: Default::default() }], &mut target);
        run(vec![Event::PointerButton { pos: c, button: PointerButton::Primary, pressed: false, modifiers: Default::default() }], &mut target);
        run(vec![], &mut target);
        (button_clicked, card_clicked)
    }

    #[test]
    fn button_inside_a_card_gets_its_own_click() {
        assert_eq!(click(true), (true, false));
    }

    #[test]
    fn empty_part_of_a_card_selects_the_card() {
        assert_eq!(click(false), (false, true));
    }
}

#[cfg(test)]
mod size_tests {
    use super::*;
    use eframe::egui::{pos2, RawInput, Rect};

    /// Everything one can type into or choose from is equally high, also in a
    /// row that is higher, and badges do not grow with the row.
    #[test]
    fn controls_have_one_height() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        apply(&ctx, false, 0);
        let mut got: Vec<(&str, f32, f32)> = Vec::new();
        for _ in 0..2 {
            got.clear();
            let raw = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1400.0, 600.0))), ..Default::default() };
            let _ = ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.set_min_height(44.0);
                        let (mut a, mut b, mut n) = (String::new(), String::from("Ảnh"), 5);
                        got.push(("empty field", CONTROL_H, input_rect(&ui.add(input_sized(&mut a, "ví dụ: IMG_", 120.0))).height()));
                        got.push(("mono field", CONTROL_H, input_rect(&ui.add(input_sized(&mut b, "", 120.0).font(egui::TextStyle::Monospace))).height()));
                        let mut add = |name, want, r: Response| got.push((name, want, r.rect.height()));
                        add("number", CONTROL_H, number(ui, egui::DragValue::new(&mut n)));
                        add("drop-down", CONTROL_H, egui::ComboBox::from_id_salt("c").selected_text("Tên").show_ui(ui, |_| {}).response);
                        add("menu", CONTROL_H, ui.menu_button(icon_label(ic::ADD, "Thêm", Color32::BLACK), |_| {}).response);
                        add("primary", CONTROL_H, ui.add(primary("Tiếp tục")));
                        add("primary with icon", CONTROL_H, ui.add(primary_icon(ic::ADD, "Tiếp tục")));
                        add("secondary", CONTROL_H, ui.add(secondary("Quay lại")));
                        add("secondary with icon", CONTROL_H, ui.add(icon_text(ic::DOC, "Thêm file")));
                        add("danger", CONTROL_H, ui.add(danger("Xoá")));
                        add("choice", CONTROL_H, ui.add_sized(vec2(80.0, CONTROL_H), choice("Tất cả", true)));
                        add("icon button", ICON_BUTTON, icon_button(ui, ic::COPY, ""));
                        add("badge", BADGE_H, badge(ui, "Hợp lệ", Tone::Ok));
                    });
                });
            });
        }
        assert_eq!(got.len(), 13);
        for (name, want, height) in got {
            assert!((height - want).abs() < 0.01, "{name}: {height} instead of {want}");
        }
    }

    /// The choices of a group are equally wide and end where the fields end.
    #[test]
    fn choices_are_equal_and_fill_the_panel() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        apply(&ctx, false, 0);
        for (width, count, min) in [(324.0, 7, 91.0), (290.0, 3, 85.0), (290.0, 4, 95.0), (364.0, 8, 63.0), (354.0, 3, 145.0), (320.0, 2, 120.0), (320.0, 1, 60.0)] {
            let mut cells: Vec<Rect> = Vec::new();
            let mut area = Rect::NOTHING;
            let raw = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(width, 600.0))), ..Default::default() };
            let _ = ctx.run(raw, |ctx| {
                cells.clear();
                egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
                    grid(ui, count, min, CHOICE_MAX, |ui, _| cells.push(ui.add(choice("Đuôi file", false)).rect));
                    area = ui.min_rect();
                });
            });
            assert_eq!(cells.len(), count);
            for c in &cells {
                assert!((c.width() - cells[0].width()).abs() <= 1.0 && c.width() >= min - 1.0, "{width}/{count}: {cells:?}");
                assert_eq!(c.height(), CONTROL_H, "{width}/{count}");
            }
            let right = cells.iter().map(|c| c.right()).fold(0.0, f32::max);
            assert!(count == 1 || right == width, "{width}/{count}: ends at {right}");
            assert!(cells.iter().all(|c| area.contains_rect(*c)), "{width}/{count}: {area:?}");
        }
        assert_eq!(grid_columns(290.0, 95.0, 4), 2, "2 + 2 instead of 3 + 1");
    }
}
