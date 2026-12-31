use eframe::egui::{self, RichText};

use crate::app::actions::open_url_logged;
use crate::app::StreamNestApp;
use crate::theme;
use crate::ui;

const WEBSITE: &str = "https://streamnest-puce.vercel.app";
const REPOSITORY: &str = "https://github.com/Sarwarhridoy4/StreamNest";
const PROFILE: &str = "https://github.com/Sarwarhridoy4";

const FEATURES: [&str; 8] = [
    "Single downloads",
    "Playlist support",
    "Live progress & ETA",
    "Encrypted history",
    "Thumbnail previews",
    "Secure URL validation",
    "Dark & light themes",
    "Sequential queue",
];

const LINKS: [(&str, &str, &str, &str); 3] = [
    ("Official website", WEBSITE, "Open website", WEBSITE),
    ("Source code", REPOSITORY, "View on GitHub", REPOSITORY),
    (
        "Developer",
        "Sarwar Hossain",
        "Open GitHub profile",
        PROFILE,
    ),
];

pub fn draw(app: &mut StreamNestApp, ui: &mut egui::Ui) {
    let dark = ui.visuals().dark_mode;

    ui.add_space(12.0);
    ui::centered(ui, 860.0, |ui| {
        ui::card(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(6.0);
                ui::logo(ui, app.logo.as_ref(), 56.0);
                ui.add_space(8.0);
                ui.label(RichText::new("StreamNest").size(26.0).strong());
                egui::Frame::NONE
                    .fill(theme::accent_soft(dark))
                    .corner_radius(egui::CornerRadius::same(12))
                    .inner_margin(egui::Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("v{} — Rust + egui", env!("CARGO_PKG_VERSION")))
                                .size(11.5)
                                .strong()
                                .color(theme::PRIMARY),
                        );
                    });
                ui.add_space(10.0);
                ui.label(
                    RichText::new("A cross-platform desktop media downloader powered by yt-dlp.")
                        .size(13.0),
                );
                ui.label(
                    RichText::new("Download videos and audio from your favourite platforms with a clean, tabbed interface.")
                        .size(12.0)
                        .color(theme::text_muted(dark)),
                );
            });

            ui.add_space(14.0);
            ui.separator();
            ui.add_space(8.0);

            ui.horizontal_wrapped(|ui| {
                for label in FEATURES {
                    ui::tag(ui, label);
                }
            });

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);

            ui::flow_rows(ui, &LINKS, 220.0, 104.0, 12.0, 3, |ui, link, _width| {
                let (title, value, action, url) = *link;
                ui.vertical(|ui| {
                    ui.label(RichText::new(title).size(12.5).strong());
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(value)
                            .size(10.5)
                            .color(theme::text_muted(dark)),
                    );
                    ui.add_space(6.0);
                    if ui::secondary_button(ui, action, true) {
                        open_url_logged(app, url);
                    }
                });
            });

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);

            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(
                        "Built with Rust, egui, yt-dlp and FFmpeg. Licensed under MIT. \
                         Use lawfully and in compliance with platform terms and local regulations.",
                    )
                    .size(11.0)
                    .color(theme::text_muted(dark)),
                );
            });
        });
    });
}
