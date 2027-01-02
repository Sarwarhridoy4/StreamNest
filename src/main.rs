// Pure GUI on Windows release builds: no console window behind the eframe window.
// Debug/test builds keep the console so `cargo test` output and local debugging still work.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod platform;
mod services;
mod state;
mod theme;
mod ui;
mod utils;

use eframe::egui;

/// Window/dock icon loaded from the embedded PNG so the OS shows StreamNest instead of a generic icon.
fn window_icon() -> Option<egui::IconData> {
    let image = image::load_from_memory(include_bytes!("../assets/icon-256.png")).ok()?;
    let rgba = image.to_rgba8();
    let (width, height) = (rgba.width(), rgba.height());
    Some(egui::IconData {
        rgba: rgba.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1180.0, 840.0])
        .with_min_inner_size([420.0, 620.0])
        .with_title("StreamNest Media Downloader")
        .with_app_id("streamnest");
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "StreamNest Media Downloader",
        options,
        Box::new(|cc| Ok(Box::new(app::StreamNestApp::new(cc)) as Box<dyn eframe::App>)),
    )
}
