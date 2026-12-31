use eframe::egui::{self, RichText};

use crate::app::{StreamNestApp, Tab};
use crate::state::{detect_platform_label, DownloadMode};
use crate::theme;
use crate::ui;
use crate::utils::file_manager::{format_bytes, format_duration};

pub fn draw(app: &mut StreamNestApp, ui: &mut egui::Ui) {
    ui.add_space(12.0);
    ui::centered(ui, ui::CONTENT_MAX_WIDTH, |ui| {
        header_card(app, ui);
        ui.add_space(12.0);
        source_card(app, ui);
        ui.add_space(12.0);
        preview_card(app, ui);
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
    ui::card(ui, |ui| {
        ui::header(
            ui,
            "Downloader",
            "Paste a link, load formats, check the preview and download.",
        );
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            let engine = if app.ytdlp_version.is_empty() {
                "not detected".to_string()
            } else {
                app.ytdlp_version.clone()
            };
            ui::chip(ui, "yt-dlp", &engine);
            let ffmpeg = app
                .ffmpeg
                .version
                .clone()
                .unwrap_or_else(|| "not detected".to_string());
            ui::chip(ui, "FFmpeg", &ffmpeg);
            ui::chip(ui, "Mode", app.state.mode.as_str());
        });

        if app.ffmpeg.missing {
            ui.add_space(8.0);
            ui.label(
                RichText::new(&app.ffmpeg.hint)
                    .size(12.0)
                    .color(theme::WARNING),
            );
            ui::muted(ui, "Merging, remuxing and MP3 extraction need FFmpeg.");
        }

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
            if ui::secondary_button(ui, "FFmpeg log", !app.logs.ffmpeg_install.is_empty()) {
                app.view.log_window = Some(crate::app::LogKind::Ffmpeg);
            }
            if ui::secondary_button(ui, "yt-dlp log", !app.logs.ytdlp.is_empty()) {
                app.view.log_window = Some(crate::app::LogKind::Ytdlp);
            }
        });
    });
}

fn source_card(app: &mut StreamNestApp, ui: &mut egui::Ui) {
    ui::card(ui, |ui| {
        ui::section(ui, "Source");
        ui::labeled(ui, "Media URL", |ui| {
            let response =
                ui::text_field(ui, &mut app.text.media_url, "Paste a video or audio URL");
            if response.changed() {
                app.state.url = app.text.media_url.trim().to_string();
                app.reset_media_preview();
            }
            if response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                app.request_formats();
            }
        });
        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            if ui::primary_button(ui, "Load Formats", !app.state.is_fetching_formats) {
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
    });
}

fn preview_card(app: &mut StreamNestApp, ui: &mut egui::Ui) {
    ui::card(ui, |ui| {
        ui::section(ui, "Preview");
        ui.add_space(4.0);
        let width = ui.available_width();
        if width >= 640.0 {
            let image_width = (width * 0.46).min(420.0);
            let image_height = (image_width * 9.0 / 16.0).max(120.0);
            let detail_width = (width - image_width - 10.0).max(160.0);
            ui.horizontal(|ui| {
                draw_thumbnail(app, ui, image_width);
                ui.add_space(10.0);
                // `ui.horizontal` above is inherited by `allocate_ui`; a long title then used a
                // non-wrapping horizontal layout and pushed the Download / Save thumbnail /
                // Open image buttons off-screen. Give the details their own top-down layout.
                ui.allocate_ui_with_layout(
                    egui::vec2(detail_width, image_height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| preview_details(app, ui),
                );
            });
        } else {
            draw_thumbnail(app, ui, width);
            ui.add_space(8.0);
            preview_details(app, ui);
        }
    });
}

fn draw_thumbnail(app: &StreamNestApp, ui: &mut egui::Ui, width: f32) {
    let duration = format_duration(app.state.media_duration);
    let badge = if duration.is_empty() {
        None
    } else {
        Some(duration.as_str())
    };
    ui::thumbnail(
        ui,
        app.thumbnail.texture.as_ref(),
        width,
        app.thumbnail.loading,
        app.thumbnail.error.as_deref(),
        badge,
    );
}

fn preview_details(app: &mut StreamNestApp, ui: &mut egui::Ui) {
    let dark = ui.visuals().dark_mode;
    if app.state.media_title.is_empty() {
        ui.label(RichText::new("No media loaded").size(17.0).strong());
        ui::muted(
            ui,
            "Load formats to see the title, channel, duration and thumbnail.",
        );
    } else {
        ui.add(
            egui::Label::new(RichText::new(&app.state.media_title).size(17.0).strong())
                .wrap_mode(egui::TextWrapMode::Wrap),
        );
        ui.horizontal_wrapped(|ui| {
            ui::chip(
                ui,
                "Platform",
                detect_platform_label(&app.state.url).as_str(),
            );
            if !app.state.media_uploader.is_empty() {
                ui::chip(ui, "Channel", &app.state.media_uploader);
            }
        });
        if app.media.is_playlist {
            ui.add_space(4.0);
            ui.label(
                RichText::new("A playlist was detected. Use the Playlist tab to pick items.")
                    .size(11.0)
                    .color(theme::WARNING),
            );
        }
    }

    ui.add_space(10.0);
    ui.horizontal_wrapped(|ui| {
        let label = if app.state.mode.is_audio() {
            "Download audio"
        } else {
            "Download video"
        };
        if ui::primary_button(ui, label, !app.state.is_downloading) {
            app.start_single_download();
        }
        if ui::secondary_button(ui, "Save thumbnail", app.thumbnail.bytes.is_some()) {
            app.save_thumbnail();
        }
        if ui::secondary_button(ui, "Open image", !app.thumbnail.url.is_empty()) {
            app.open_thumbnail_in_browser();
        }
    });

    if let Some(error) = app.thumbnail.error.clone() {
        ui.add_space(6.0);
        ui.label(
            RichText::new(format!("Thumbnail: {error}"))
                .size(11.0)
                .color(theme::text_muted(dark)),
        );
    }
}

fn options_card(app: &mut StreamNestApp, ui: &mut egui::Ui) {
    ui::card(ui, |ui| {
        ui::section(ui, "Options");
        ui::labeled(ui, "Mode", |ui| {
            ui.horizontal_wrapped(|ui| {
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
            ui::labeled_width(ui, "Quality", 212.0, |ui| {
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
            let estimate = if app.state.estimated_size_text.is_empty() {
                "Unknown".to_string()
            } else {
                app.state.estimated_size_text.clone()
            };
            ui::chip(ui, "Estimated size", &estimate);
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
            let label = if app.state.is_downloading {
                "Downloading..."
            } else {
                "Download"
            };
            if ui::primary_button(ui, label, !app.state.is_downloading) {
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
