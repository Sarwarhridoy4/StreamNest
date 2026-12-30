use eframe::egui::{self, RichText};

use crate::app::{StreamNestApp, Tab};
use crate::state::DownloadMode;
use crate::theme;
use crate::ui;
use crate::utils::file_manager::format_bytes;

pub fn draw(app: &mut StreamNestApp, ui: &mut egui::Ui) {
    ui.add_space(12.0);
    ui::centered(ui, ui::CONTENT_MAX_WIDTH, |ui| {
        header_card(app, ui);
        ui.add_space(12.0);
        source_card(app, ui);
        ui.add_space(12.0);
        options_card(app, ui);
        ui.add_space(12.0);
        progress_card(app, ui);
        if !app.state.history.is_empty() {
            ui.add_space(12.0);
            recent_card(app, ui);
        }
    });
}

fn header_card(app: &mut StreamNestApp, ui: &mut egui::Ui) {
    let dark = ui.visuals().dark_mode;
    ui::card(ui, |ui| {
        ui::header(
            ui,
            "StreamNest Downloader",
            "Load formats dynamically, then download video/audio or selected playlist items.",
        );
        ui.add_space(8.0);

        ui.horizontal_wrapped(|ui| {
            let color = theme::success_or_error(app.ffmpeg.missing);
            ui.label(RichText::new(&app.ffmpeg.hint).size(12.0).color(color));
            if app.ffmpeg.missing
                && app.ffmpeg.supported
                && ui::secondary_button(ui, "Install FFmpeg", !app.ffmpeg.running)
            {
                app.request_ffmpeg_install();
            }
            if ui::secondary_button(ui, "Re-check FFmpeg", !app.ffmpeg.running) {
                app.recheck_ffmpeg();
            }
            if ui::secondary_button(ui, "FFmpeg log", !app.logs.ffmpeg_install.is_empty()) {
                app.view.log_window = Some(crate::app::LogKind::Ffmpeg);
            }
            if ui::secondary_button(ui, "yt-dlp log", !app.logs.ytdlp.is_empty()) {
                app.view.log_window = Some(crate::app::LogKind::Ytdlp);
            }
        });

        if app.ffmpeg.missing {
            ui.add_space(4.0);
            ui.label(
                RichText::new("Merging, remuxing and MP3 extraction need FFmpeg.")
                    .size(11.0)
                    .color(theme::text_muted(dark)),
            );
        }
    });
}

fn source_card(app: &mut StreamNestApp, ui: &mut egui::Ui) {
    ui::card(ui, |ui| {
        ui::section(ui, "Source");
        ui::labeled(ui, "Media URL", |ui| {
            let response = ui::text_field(ui, &mut app.text.media_url, "Paste video/audio URL");
            if response.changed() {
                app.state.url = app.text.media_url.trim().to_string();
            }
        });
        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            if ui::secondary_button(ui, "Load Formats", !app.state.is_fetching_formats) {
                app.request_formats();
            }
            if app.state.is_fetching_formats {
                ui.add(egui::Spinner::new().size(15.0));
                ui::muted(ui, "Fetching formats...");
            }
            if ui::secondary_button(ui, "Open Playlist Tab", true) {
                app.playlist.url = app.text.media_url.clone();
                app.view.tab = Tab::Playlist;
            }
        });

        if !app.state.media_title.is_empty() {
            ui.add_space(10.0);
            ui::section(ui, "Preview");
            ui.label(RichText::new(&app.state.media_title).size(15.0).strong());
            if app.media.is_playlist {
                ui.label(
                    RichText::new(
                        "Detected a playlist. Use the Playlist tab to pick individual items.",
                    )
                    .size(11.0)
                    .color(theme::WARNING),
                );
            }
            if !app.state.thumbnail_url.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui::muted(ui, "Thumbnail URL:");
                    ui.label(
                        RichText::new(&app.state.thumbnail_url)
                            .size(11.0)
                            .monospace(),
                    );
                    let thumbnail = app.state.thumbnail_url.clone();
                    if ui.small_button("Open").clicked() {
                        crate::app::actions::open_url_logged(app, &thumbnail);
                    }
                });
            }
        }
    });
}

fn options_card(app: &mut StreamNestApp, ui: &mut egui::Ui) {
    ui::card(ui, |ui| {
        ui::section(ui, "Options");

        ui::labeled(ui, "Mode", |ui| {
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(app.state.mode == DownloadMode::Video, "Video (MP4)")
                    .clicked()
                {
                    app.state.mode = DownloadMode::Video;
                }
                if ui
                    .selectable_label(app.state.mode == DownloadMode::Audio, "Audio (MP3)")
                    .clicked()
                {
                    app.state.mode = DownloadMode::Audio;
                }
            });
        });
        ui.add_space(6.0);

        let options = app.media.quality_options.clone();
        let selected_label = options
            .iter()
            .find(|option| option.value == app.state.quality)
            .map(|option| option.label.clone())
            .unwrap_or_else(|| "Best".to_string());

        ui.horizontal_wrapped(|ui| {
            ui::labeled(ui, "Quality", |ui| {
                egui::ComboBox::from_id_salt("single-quality")
                    .selected_text(selected_label)
                    .width(200.0)
                    .show_ui(ui, |ui| {
                        for option in &options {
                            let label = match option.filesize {
                                Some(size) => {
                                    format!(
                                        "{} ({})",
                                        option.label,
                                        format_bytes(Some(size as f64))
                                    )
                                }
                                None => option.label.clone(),
                            };
                            if ui
                                .selectable_label(app.state.quality == option.value, label)
                                .clicked()
                            {
                                app.state.quality = option.value.clone();
                                app.update_estimated_size();
                            }
                        }
                    });
            });
            ui.add_space(8.0);
            ui::labeled(ui, "Estimated size", |ui| {
                let text = if app.state.estimated_size_text.is_empty() {
                    "Unknown"
                } else {
                    app.state.estimated_size_text.as_str()
                };
                ui::muted(ui, text);
            });
        });

        ui.add_space(6.0);
        ui::section(ui, "Save location");
        let response = ui::text_field(ui, &mut app.text.save_dir, "Download folder");
        if response.changed() {
            app.state.save_directory = app.text.save_dir.trim().to_string();
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if ui::secondary_button(ui, "Choose Folder", true) {
                app.open_folder_picker(false);
            }
            if ui::secondary_button(ui, "Open Folder", true) {
                app.open_save_folder(false);
            }
            ui::muted(ui, &app.state.save_directory);
        });
    });
}

fn progress_card(app: &mut StreamNestApp, ui: &mut egui::Ui) {
    let dark = ui.visuals().dark_mode;
    ui::card(ui, |ui| {
        ui::section(ui, "Progress");
        ui::progress(ui, app.state.progress);
        ui.add_space(4.0);

        ui.horizontal_wrapped(|ui| {
            let status_color = if app.state.is_downloading {
                theme::INFO
            } else {
                theme::text_muted(dark)
            };
            ui.label(
                RichText::new(&app.state.status_text)
                    .size(12.5)
                    .color(status_color),
            );
            if app.downloader.queue_size() > 0 {
                ui.label(
                    RichText::new(format!("({} queued)", app.downloader.queue_size()))
                        .size(11.0)
                        .color(theme::WARNING),
                );
            }
        });

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui::chip(ui, "Speed", &app.state.speed_text);
            ui::chip(ui, "ETA", &app.state.eta_text);
            ui::chip(ui, "Mode", app.state.mode.as_str());
        });

        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            let download_enabled = !app.state.is_downloading;
            let label = if app.state.is_downloading {
                "Downloading..."
            } else {
                "Download"
            };
            if ui::primary_button(ui, label, download_enabled) {
                app.start_single_download();
            }
            if ui::secondary_button(ui, "Cancel", app.state.is_downloading) {
                app.cancel_download();
            }
            if ui::secondary_button(ui, "yt-dlp log", !app.logs.ytdlp.is_empty()) {
                app.view.log_window = Some(crate::app::LogKind::Ytdlp);
            }
        });
    });
}

fn recent_card(app: &mut StreamNestApp, ui: &mut egui::Ui) {
    let dark = ui.visuals().dark_mode;
    ui::card(ui, |ui| {
        ui::section(ui, "Recent downloads");
        let entries: Vec<_> = app.state.history.iter().take(6).cloned().collect();
        for entry in entries {
            let label = format!("{} • {}", entry.platform_label(), entry.title);
            ui.horizontal(|ui| {
                ui.label(RichText::new(label).size(12.5));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(&entry.timestamp)
                            .size(10.5)
                            .color(theme::text_muted(dark)),
                    );
                });
            });
        }
    });
}
