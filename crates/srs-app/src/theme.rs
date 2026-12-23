//! Visual language from the Figma file "Smart Rename Studio" (mode "Sáng · tươi"):
//! soft indigo canvas, white cards, violet accent, colourful icon tiles, round
//! corners. Fonts come from Windows itself (Segoe UI, Segoe Fluent Icons,
//! Consolas), so nothing is downloaded or bundled.

use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, Response, RichText, Sense, Shadow, Stroke, Ui,
};
use std::sync::RwLock;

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

pub fn install_fonts(ctx: &egui::Context) {
    use std::sync::Arc;
    let mut f = egui::FontDefinitions::default();
    let mut add = |key: &str, files: &[&str]| -> bool {
        match read_font(files) {
            Some(b) => {
                f.font_data.insert(key.to_string(), Arc::new(egui::FontData::from_owned(b)));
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
        s.spacing.interact_size = vec2(36.0, 30.0);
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
        let r = CornerRadius::same(8);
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
    pub const SHIELD: char = '\u{EA18}';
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
        .corner_radius(CornerRadius::same(10))
        .min_size(vec2(0.0, 36.0))
}

pub fn primary_icon(c: char, text: &str) -> egui::Button<'static> {
    let p = pal();
    let mut job = egui::text::LayoutJob::default();
    job.append(&c.to_string(), 0.0, egui::TextFormat { font_id: FontId::new(14.0, icons()), color: Color32::WHITE, valign: egui::Align::Center, ..Default::default() });
    job.append(text, 8.0, egui::TextFormat { font_id: FontId::new(14.0, sb()), color: Color32::WHITE, valign: egui::Align::Center, ..Default::default() });
    egui::Button::new(job).fill(p.accent).stroke(Stroke::NONE).corner_radius(CornerRadius::same(10)).min_size(vec2(0.0, 36.0))
}

pub fn secondary(text: &str) -> egui::Button<'static> {
    let p = pal();
    egui::Button::new(RichText::new(text.to_string()).family(sb()).size(13.5).color(p.text))
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.border_strong))
        .corner_radius(CornerRadius::same(10))
        .min_size(vec2(0.0, 34.0))
}

/// Secondary button with a leading icon glyph.
pub fn icon_text(c: char, text: &str) -> egui::Button<'static> {
    let p = pal();
    let mut job = egui::text::LayoutJob::default();
    job.append(&c.to_string(), 0.0, egui::TextFormat { font_id: FontId::new(13.0, icons()), color: p.accent, valign: egui::Align::Center, ..Default::default() });
    job.append(text, 7.0, egui::TextFormat { font_id: FontId::new(13.5, sb()), color: p.text, valign: egui::Align::Center, ..Default::default() });
    egui::Button::new(job).fill(p.surface).stroke(Stroke::new(1.0_f32, p.border_strong)).corner_radius(CornerRadius::same(10)).min_size(vec2(0.0, 34.0))
}

pub fn danger(text: &str) -> egui::Button<'static> {
    let (bg, fg) = Tone::Err.colors();
    egui::Button::new(RichText::new(text.to_string()).family(sb()).size(13.5).color(fg)).fill(bg).stroke(Stroke::NONE).corner_radius(CornerRadius::same(10)).min_size(vec2(0.0, 34.0))
}

/// Small square icon button.
pub fn icon_button(ui: &mut Ui, c: char, tip: &str) -> Response {
    let p = pal();
    ui.add(egui::Button::new(icon(c, 12.0, p.text2)).fill(Color32::TRANSPARENT).stroke(Stroke::NONE).corner_radius(CornerRadius::same(8)).min_size(vec2(26.0, 26.0)))
        .on_hover_text(tip)
}

pub fn chip(ui: &mut Ui, text: &str, selected: bool) -> Response {
    let p = pal();
    let (fill, stroke, color) = if selected { (p.accent_soft, p.accent, p.accent_dark) } else { (p.surface, p.border_strong, p.text2) };
    ui.add(
        egui::Button::new(RichText::new(text.to_string()).family(sb()).size(12.5).color(color))
            .fill(fill)
            .stroke(Stroke::new(1.0_f32, stroke))
            .corner_radius(CornerRadius::same(99))
            .min_size(vec2(0.0, 28.0)),
    )
}

pub fn badge(ui: &mut Ui, text: &str, tone: Tone) -> Response {
    let (bg, fg) = tone.colors();
    Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(99))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| ui.label(RichText::new(text.to_string()).family(sb()).size(11.5).color(fg)))
        .response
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
            let r = ui.add(egui::Button::new(RichText::new(txt).family(fam).size(12.0).color(fg)).fill(bg).stroke(Stroke::NONE).corner_radius(CornerRadius::same(99)).min_size(vec2(24.0, 24.0)));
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
