#![cfg_attr(all(not(debug_assertions), not(test)), windows_subsystem = "windows")]

mod app;
mod extensions;
mod icons;
mod library;
mod lyrics;
mod model;
mod player;
mod spotify;
mod storage;
mod theme;
mod ui;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let icon = window_icon();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Stash")
        .with_inner_size([1280.0, 840.0])
        .with_min_inner_size([1040.0, 680.0]);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        vsync: true,
        ..Default::default()
    };

    eframe::run_native(
        "Stash",
        options,
        Box::new(|cc| Ok(Box::new(app::StashApp::new(cc)))),
    )
}

fn window_icon() -> Option<egui::IconData> {
    let image = image::load_from_memory(include_bytes!("../assets/logo.png")).ok()?;
    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    Some(egui::IconData {
        rgba: rgba.into_raw(),
        width,
        height,
    })
}
