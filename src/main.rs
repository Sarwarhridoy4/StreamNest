mod app;
mod platform;
mod services;
mod state;
mod theme;
mod ui;
mod utils;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 840.0])
            .with_min_inner_size([420.0, 620.0])
            .with_title("StreamNest Media Downloader"),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "StreamNest Media Downloader",
        options,
        Box::new(|cc| Ok(Box::new(app::StreamNestApp::new(cc)) as Box<dyn eframe::App>)),
    )
}
