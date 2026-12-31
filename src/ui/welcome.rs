use eframe::egui::{self, RichText};

use crate::app::{StreamNestApp, Tab};
use crate::theme;
use crate::ui;

pub fn draw(app: &mut StreamNestApp, ui: &mut egui::Ui) {
    let dark = ui.visuals().dark_mode;

    ui.add_space(24.0);
    ui::centered(ui, 760.0, |ui| {
        ui::card(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(8.0);
                ui::logo(ui, app.logo.as_ref(), 76.0);
                ui.add_space(10.0);
                ui.label(RichText::new("Welcome to StreamNest").size(28.0).strong());
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "Download videos, audio, and playlist items with a clean tabbed workflow.",
                    )
                    .size(13.0)
                    .color(theme::text_muted(dark)),
                );
                ui.add_space(12.0);
                ui.label(
                    RichText::new(&app.ffmpeg.hint)
                        .size(12.5)
                        .color(theme::success_or_error(app.ffmpeg.missing)),
                );
                ui.add_space(8.0);

                ui.horizontal_wrapped(|ui| {
                    if app.ffmpeg.missing
                        && app.ffmpeg.supported
                        && ui::secondary_button(ui, "Install FFmpeg", !app.ffmpeg.running)
                    {
                        app.request_ffmpeg_install();
                    }
                    if ui::secondary_button(ui, "Re-check FFmpeg", !app.ffmpeg.running) {
                        app.recheck_ffmpeg();
                    }
                });

                ui.add_space(18.0);
                if ui::primary_button(ui, "Open StreamNest", true) {
                    app.view.show_welcome = false;
                    app.view.tab = Tab::Single;
                    if app.ffmpeg.missing && !app.ffmpeg.notice_shown {
                        let hint = app.ffmpeg.hint.clone();
                        app.show_toast(hint, theme::WARNING);
                        app.ffmpeg.notice_shown = true;
                    }
                }
                ui.add_space(8.0);
            });
        });

        ui.add_space(14.0);
        ui::centered(ui, 760.0, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (title, detail) in [
                    (
                        "Single downloads",
                        "Video (MP4) and audio (MP3) with quality selection",
                    ),
                    (
                        "Playlists",
                        "Range selection, per-item picking, sequential queue",
                    ),
                    (
                        "Encrypted local data",
                        "Fernet encrypted history and settings",
                    ),
                    ("Live previews", "Thumbnail, title, channel and duration"),
                ] {
                    let dark = ui.visuals().dark_mode;
                    egui::Frame::NONE
                        .fill(theme::chip_bg(dark))
                        .stroke(egui::Stroke::new(1.0_f32, theme::border(dark)))
                        .corner_radius(egui::CornerRadius::same(12))
                        .inner_margin(egui::Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(title).size(12.5).strong());
                                ui.label(
                                    RichText::new(detail)
                                        .size(11.0)
                                        .color(theme::text_muted(dark)),
                                );
                            });
                        });
                }
            });
        });
    });
}
