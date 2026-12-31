use eframe::egui::{self, RichText};

use crate::app::actions::open_url_logged;
use crate::app::StreamNestApp;
use crate::theme;
use crate::ui;

const WEBSITE: &str = "https://streamnest-puce.vercel.app";
const REPOSITORY: &str = "https://github.com/Sarwarhridoy4/StreamNest";
const PROFILE: &str = "https://github.com/Sarwarhridoy4";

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
                for label in [
                    "Single downloads",
                    "Playlist support",
                    "Live progress & ETA",
                    "Encrypted history",
                    "Thumbnail previews",
                    "Secure URL validation",
                    "Dark & light themes",
                    "Sequential queue",
                ] {
                    egui::Frame::NONE
                        .fill(theme::chip_bg(dark))
                        .stroke(egui::Stroke::new(1.0_f32, theme::border(dark)))
                        .corner_radius(egui::CornerRadius::same(10))
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.label(RichText::new(label).size(11.5));
                        });
                }
            });

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);

            ui.columns(3, |columns| {
                for (index, (title, value, action)) in [
                    ("Official website", WEBSITE, "Open website"),
                    ("Source code", REPOSITORY, "View on GitHub"),
                    ("Developer", "Sarwar Hossain", "Open GitHub profile"),
                ]
                .into_iter()
                .enumerate()
                {
                    let column = &mut columns[index];
                    column.label(RichText::new(title).size(12.5).strong());
                    column.add_space(4.0);
                    column.label(
                        RichText::new(value)
                            .size(10.5)
                            .color(theme::text_muted(dark)),
                    );
                    column.add_space(6.0);
                    if ui::secondary_button(column, action, true) {
                        let url = match index {
                            0 => WEBSITE,
                            1 => REPOSITORY,
                            _ => PROFILE,
                        };
                        open_url_logged(app, url);
                    }
                }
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
