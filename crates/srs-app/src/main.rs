#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Smart Rename Studio — Windows desktop app (egui).

mod app;
mod i18n;
mod jobs;
mod screens;
mod shot;
mod theme;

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
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Smart Rename Studio")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1100.0, 680.0])
            .with_drag_and_drop(true)
            .with_icon(icon()),
        centered: true,
        ..Default::default()
    };
    eframe::run_native("Smart Rename Studio", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}
