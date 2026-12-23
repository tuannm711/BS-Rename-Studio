//! The app's own title bar. The window has no Windows frame (`with_decorations(false)`
//! in main.rs), so moving, resizing, minimising, maximising and closing are done here.
//!
//! Windows still treats it as a normal window: snapping, Win+arrows and Alt+Space work.

use crate::i18n::tr;
use crate::theme::{self, ic, pal};
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Order, Pos2, Rect, ResizeDirection, Sense, Stroke, ViewportCommand};
use std::sync::atomic::{AtomicBool, Ordering};

pub const HEIGHT: f32 = 32.0;
const BUTTON_W: f32 = 44.0;
/// How far from the edge of the window the pointer resizes it.
const EDGE: f32 = 5.0;
/// The same along an edge near a corner, which is hard to hit otherwise.
const CORNER: f32 = 14.0;

/// Windows 11 draws the border, the shadow and the round corners.
static SYSTEM_BORDER: AtomicBool = AtomicBool::new(false);

fn maximized(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false))
}

/// The empty strip above the contents. The buttons are drawn by `controls`.
pub fn strip(ctx: &egui::Context, fill: Color32) {
    egui::TopBottomPanel::top("titlebar").exact_height(HEIGHT).show_separator_line(false).frame(egui::Frame::new().fill(fill)).show(ctx, |_| {});
}

/// Makes an area move the window, like a title bar.
pub fn drag_area(ctx: &egui::Context, r: &egui::Response) {
    if r.double_clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized(ctx)));
    } else if r.drag_started_by(egui::PointerButton::Primary) {
        // a press on the edge is already resizing the window
        let edge = !maximized(ctx) && ctx.input(|i| i.pointer.press_origin()).is_some_and(|p| resize_direction(ctx.screen_rect(), p).is_some());
        if !edge {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
    }
}

/// Moving area and window buttons. They live above everything, dialogs
/// included, so the window can always be moved, minimised and closed.
pub fn controls(ctx: &egui::Context) {
    let p = pal();
    let screen = ctx.screen_rect();
    egui::Area::new(Id::new("window-controls")).order(Order::Tooltip).fixed_pos(Pos2::ZERO).constrain(false).fade_in(false).show(ctx, |ui| {
        let bar = ui.allocate_rect(Rect::from_min_size(Pos2::ZERO, vec2(screen.width(), HEIGHT)), Sense::click_and_drag());
        drag_area(ctx, &bar);
        let max = maximized(ctx);
        let buttons = [
            (ic::WIN_CLOSE, tr("Đóng", "Close"), ViewportCommand::Close),
            if max {
                (ic::WIN_RESTORE, tr("Khôi phục", "Restore"), ViewportCommand::Maximized(false))
            } else {
                (ic::WIN_MAX, tr("Phóng to", "Maximize"), ViewportCommand::Maximized(true))
            },
            (ic::WIN_MIN, tr("Thu nhỏ", "Minimize"), ViewportCommand::Minimized(true)),
        ];
        for (i, (glyph, name, cmd)) in buttons.into_iter().enumerate() {
            // the click area reaches the corner of the screen; only the tile is inset
            let rect = Rect::from_min_size(pos2(screen.right() - BUTTON_W * (i + 1) as f32, 0.0), vec2(BUTTON_W, HEIGHT));
            let r = ui.interact(rect, Id::new(("window-button", i)), Sense::click());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
            let close = i == 0;
            let (bg, fg) = match (r.hovered(), close) {
                (true, true) => (Color32::from_rgb(0xE8, 0x11, 0x23), Color32::WHITE),
                (true, false) => (p.hover, p.text),
                _ => (Color32::TRANSPARENT, p.text2),
            };
            ui.painter().rect_filled(rect.shrink2(vec2(3.0, 3.0)), CornerRadius::same(6), bg);
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, FontId::new(10.0, theme::icons()), fg);
            if r.clicked() {
                ctx.send_viewport_cmd(cmd);
            }
        }
        if !max && !SYSTEM_BORDER.load(Ordering::Relaxed) {
            ui.painter().with_clip_rect(screen).rect_stroke(screen, CornerRadius::ZERO, Stroke::new(1.0_f32, p.border_strong), egui::StrokeKind::Inside);
        }
    });
}

fn resize_direction(window: Rect, at: Pos2) -> Option<ResizeDirection> {
    if !window.contains(at) {
        return None;
    }
    let (l, r, t, b) = (at.x - window.left(), window.right() - at.x, at.y - window.top(), window.bottom() - at.y);
    if l.min(r).min(t).min(b) > EDGE {
        return None;
    }
    use ResizeDirection as D;
    Some(match (t <= CORNER, b <= CORNER, l <= CORNER, r <= CORNER) {
        (true, _, true, _) => D::NorthWest,
        (true, _, _, true) => D::NorthEast,
        (_, true, true, _) => D::SouthWest,
        (_, true, _, true) => D::SouthEast,
        _ if t <= EDGE => D::North,
        _ if b <= EDGE => D::South,
        _ if l <= EDGE => D::West,
        _ => D::East,
    })
}

/// Lets the user resize the window by its edges. Call it last in the frame, so
/// that its cursor wins.
pub fn resize_edges(ctx: &egui::Context) {
    if maximized(ctx) {
        return;
    }
    let Some(d) = ctx.input(|i| i.pointer.latest_pos()).and_then(|p| resize_direction(ctx.screen_rect(), p)) else { return };
    // not while something else is being dragged past the edge
    if ctx.input(|i| i.pointer.any_down() && !i.pointer.any_pressed()) {
        return;
    }
    use ResizeDirection as D;
    ctx.set_cursor_icon(match d {
        D::North | D::South => CursorIcon::ResizeVertical,
        D::East | D::West => CursorIcon::ResizeHorizontal,
        D::NorthWest | D::SouthEast => CursorIcon::ResizeNwSe,
        D::NorthEast | D::SouthWest => CursorIcon::ResizeNeSw,
    });
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(d));
    }
}

/// Asks Windows 11 for the round corners and the shadow it gives to framed windows.
#[cfg(windows)]
pub fn round_corners(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
    let Ok(RawWindowHandle::Win32(h)) = cc.window_handle().map(|h| h.as_raw()) else { return };
    let round = DWMWCP_ROUND;
    // SAFETY: the handle belongs to the window being created, and the value is a
    // DWM_WINDOW_CORNER_PREFERENCE of the size passed. Windows 10 returns an error.
    let hr = unsafe { DwmSetWindowAttribute(h.hwnd.get() as _, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&raw const round).cast(), size_of_val(&round) as u32) };
    SYSTEM_BORDER.store(hr >= 0, Ordering::Relaxed);
}

#[cfg(not(windows))]
pub fn round_corners(_: &eframe::CreationContext<'_>) {}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Event, Modifiers, PointerButton, RawInput};

    const SCREEN: Rect = Rect { min: Pos2::ZERO, max: pos2(1100.0, 680.0) };

    fn commands(ctx: &egui::Context, events: Vec<Event>, dialog: bool) -> Vec<ViewportCommand> {
        let raw = RawInput { screen_rect: Some(SCREEN), events, ..Default::default() };
        let out = ctx.run(raw, |ctx| {
            strip(ctx, Color32::WHITE);
            egui::CentralPanel::default().show(ctx, |_| {});
            if dialog {
                egui::Modal::new(Id::new("dialog")).show(ctx, |ui| ui.label("?"));
            }
            controls(ctx);
            resize_edges(ctx);
        });
        out.viewport_output.into_values().flat_map(|v| v.commands).collect()
    }

    fn click(at: Pos2, dialog: bool) -> Vec<ViewportCommand> {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let button = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::default() };
        let frames = [vec![], vec![], vec![Event::PointerMoved(at)], vec![button(true)], vec![button(false)], vec![]];
        frames.into_iter().flat_map(|e| commands(&ctx, e, dialog)).collect()
    }

    #[test]
    fn the_three_buttons_work_even_behind_a_dialog() {
        for dialog in [false, true] {
            let at = |n: f32| pos2(SCREEN.right() - BUTTON_W * (n - 0.5), HEIGHT / 2.0);
            assert_eq!(click(at(1.0), dialog), [ViewportCommand::Close], "dialog: {dialog}");
            assert_eq!(click(at(2.0), dialog), [ViewportCommand::Maximized(true)], "dialog: {dialog}");
            assert_eq!(click(at(3.0), dialog), [ViewportCommand::Minimized(true)], "dialog: {dialog}");
        }
    }

    #[test]
    fn dragging_the_bar_moves_the_window() {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let at = pos2(500.0, 16.0);
        let press = Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::default() };
        let frames = [vec![], vec![], vec![Event::PointerMoved(at)], vec![press], vec![Event::PointerMoved(at + vec2(30.0, 10.0))], vec![]];
        let got: Vec<_> = frames.into_iter().flat_map(|e| commands(&ctx, e, false)).collect();
        assert_eq!(got, [ViewportCommand::StartDrag]);
    }

    #[test]
    fn edges_resize_and_the_inside_does_not() {
        use ResizeDirection as D;
        let d = |x, y| resize_direction(SCREEN, pos2(x, y));
        assert_eq!(d(2.0, 300.0), Some(D::West));
        assert_eq!(d(1098.0, 300.0), Some(D::East));
        assert_eq!(d(500.0, 1.0), Some(D::North));
        assert_eq!(d(500.0, 679.0), Some(D::South));
        assert_eq!(d(1.0, 10.0), Some(D::NorthWest));
        assert_eq!(d(1090.0, 678.0), Some(D::SouthEast));
        assert_eq!(d(500.0, 16.0), None);
        assert_eq!(d(10.0, 10.0), None);
        assert_eq!(click(pos2(2.0, 300.0), false), [ViewportCommand::BeginResize(D::West)]);
    }
}
