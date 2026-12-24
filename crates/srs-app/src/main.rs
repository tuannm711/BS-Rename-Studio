#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! BS Rename Studio — Windows desktop app (egui).

mod app;
mod explorer;
mod handover;
mod i18n;
mod jobs;
mod screens;
mod shot;
mod theme;
mod thumbs;
mod titlebar;
mod update;

use eframe::egui;

fn icon() -> egui::IconData {
    // 64×64 violet rounded square with a white "S" stroke drawn procedurally,
    // so no image file has to ship with the exe.
    let n = 64usize;
    let mut rgba = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let r = 14.0;
            let cx = fx.clamp(r, n as f32 - r);
            let cy = fy.clamp(r, n as f32 - r);
            let inside = (fx - cx).powi(2) + (fy - cy).powi(2) <= r * r;
            let i = (y * n + x) * 4;
            if inside {
                rgba[i..i + 4].copy_from_slice(&[0x5B, 0x47, 0xF5, 255]);
                // stylised "S": three bars + two sides
                let bar = |y0: usize| y >= y0 && y < y0 + 7 && (18..46).contains(&x);
                let left = (18..25).contains(&x) && (18..34).contains(&y);
                let right = (39..46).contains(&x) && (30..46).contains(&y);
                if bar(16) || bar(29) || bar(42) || left || right {
                    rgba[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
                }
            }
        }
    }
    egui::IconData { rgba, width: n as u32, height: n as u32 }
}

fn main() -> eframe::Result<()> {
    let mut args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let first = args.first().map(|a| a.to_string_lossy().into_owned()).unwrap_or_default();
    // Used by the installer; no window.
    let menu = match first.as_str() {
        "--register-menu" => Some(explorer::register(args.get(1).is_some_and(|l| l == "en"))),
        "--refresh-menu" => Some(explorer::refresh()),
        "--unregister-menu" => Some(explorer::unregister(true)),
        _ => None,
    };
    if let Some(r) = menu {
        std::process::exit(r.is_err() as i32);
    }
    let updated = first == update::ARG;
    if updated {
        if let Some(pid) = args.get(1).and_then(|p| p.to_string_lossy().parse().ok()) {
            update::wait_for(pid);
        }
        args.clear();
    }
    update::clean_up(updated);
    std::thread::spawn(explorer::refresh);
    let from_menu = first == explorer::MENU_ARG;
    if from_menu {
        args.remove(0);
    }
    let paths = app::paths_from_args(args.into_iter());
    let listener = if from_menu && !paths.is_empty() {
        match handover::hand_over(&paths) {
            handover::Outcome::Sent => return Ok(()),
            handover::Outcome::Owner(l) => Some(l),
            handover::Outcome::Alone => None,
        }
    } else {
        handover::own()
    };
    let start = app::Start { paths, from_menu, listener, updated };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("BS Rename Studio")
            .with_decorations(false) // see titlebar.rs
            .with_inner_size([1440.0, 900.0 + titlebar::HEIGHT])
            .with_min_inner_size([1100.0, 680.0 + titlebar::HEIGHT])
            .with_drag_and_drop(true)
            .with_icon(icon()),
        centered: true,
        ..Default::default()
    };
    eframe::run_native("BS Rename Studio", options, Box::new(|cc| Ok(Box::new(app::App::new(cc, start)))))
}
