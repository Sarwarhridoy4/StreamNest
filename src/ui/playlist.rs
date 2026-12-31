use eframe::egui::{self, RichText};

use crate::app::{parse_positive_int, StreamNestApp};
use crate::theme;
use crate::ui;
use crate::utils::file_manager::{format_bytes, format_duration};

pub fn draw(app: &mut StreamNestApp, ui: &mut egui::Ui) {
    ui.add_space(12.0);
    ui::centered(ui, ui::CONTENT_MAX_WIDTH, |ui| {
        ui::card(ui, |ui| {
            ui::header(
                ui,
                "Playlist Downloader",
                "Load a playlist, pick the items you want, then download them sequentially.",
            );
        });

        ui.add_space(12.0);
        setup_card(app, ui);
        ui.add_space(12.0);
        progress_card(app, ui);
        ui.add_space(12.0);
        items_card(app, ui);
    });
}

fn setup_card(app: &mut StreamNestApp, ui: &mut egui::Ui) {
    let dark = ui.visuals().dark_mode;
    ui::card(ui, |ui| {
        ui::section(ui, "Playlist");

        ui::labeled(ui, "Playlist URL", |ui| {
            let response = ui::text_field(ui, &mut app.playlist.url, "Paste playlist URL");
            if response.changed() {
                app.playlist.url = app.playlist.url.trim().to_string();
            }
        });
        ui.add_space(4.0);

        ui::labeled(ui, "Range", |ui| {
            ui::text_field(
                ui,
                &mut app.playlist.range,
                "Examples: 1-5 or 1,3,7-10 (leave empty for all)",
            );
        });
        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            if ui::secondary_button(ui, "Load Playlist", !app.playlist.loading) {
                app.request_playlist();
            }
            if app.playlist.loading {
                ui.add(egui::Spinner::new().size(15.0));
            }
            ui.label(
                RichText::new(&app.playlist.status)
                    .size(12.0)
                    .color(theme::text_muted(dark)),
            );
        });

        ui.add_space(6.0);
        ui::section(ui, "Quality and destination");

        let options = app.playlist.quality_options.clone();
        let selected_label = options
            .iter()
            .find(|option| option.value == app.playlist.quality)
            .map(|option| option.label.clone())
            .unwrap_or_else(|| "Best".to_string());

        ui.horizontal_wrapped(|ui| {
            ui::labeled_width(ui, "Quality", 212.0, |ui| {
                egui::ComboBox::from_id_salt("playlist-quality")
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
                                .selectable_label(app.playlist.quality == option.value, label)
                                .clicked()
                            {
                                app.playlist.quality = option.value.clone();
                            }
                        }
                    });
            });
        });

        ui.add_space(4.0);
        let response = ui::text_field(
            ui,
            &mut app.text.playlist_save_dir,
            "Playlist download folder",
        );
        if response.changed() {
            app.state.playlist_save_directory = app.text.playlist_save_dir.trim().to_string();
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if ui::secondary_button(ui, "Choose Folder", true) {
                app.open_folder_picker(true);
            }
            if ui::secondary_button(ui, "Open Folder", true) {
                app.open_save_folder(true);
            }
            ui::muted(ui, &app.state.playlist_save_directory);
        });

        ui.add_space(6.0);
        ui::section(ui, "Playlist options");
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui::labeled_width(ui, "Start index", 136.0, |ui| {
                let response = ui.add(
                    egui::TextEdit::singleline(&mut app.text.playlist_start)
                        .hint_text("Start at item N")
                        .desired_width(120.0),
                );
                changed |= response.changed();
            });
            ui::labeled_width(ui, "End index", 136.0, |ui| {
                let response = ui.add(
                    egui::TextEdit::singleline(&mut app.text.playlist_end)
                        .hint_text("Stop at item N")
                        .desired_width(120.0),
                );
                changed |= response.changed();
            });
        });
        ui.horizontal_wrapped(|ui| {
            changed |= ui
                .checkbox(&mut app.state.settings.skip_unavailable, "Skip unavailable")
                .changed();
            changed |= ui
                .checkbox(
                    &mut app.state.settings.no_abort_on_error,
                    "No abort on error",
                )
                .changed();
        });

        if changed {
            app.state.settings.playlist_start = parse_positive_int(&app.text.playlist_start);
            app.state.settings.playlist_end = parse_positive_int(&app.text.playlist_end);
            app.mark_settings_dirty(ui.ctx());
        }
    });
}

fn progress_card(app: &mut StreamNestApp, ui: &mut egui::Ui) {
    let dark = ui.visuals().dark_mode;
    ui::card(ui, |ui| {
        ui::section(ui, "Progress");
        ui::progress(ui, app.playlist.progress);
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(&app.playlist.live_status)
                    .size(12.5)
                    .color(theme::text_muted(dark)),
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
            ui::chip(ui, "Current file", &app.playlist.current_file);
            ui::chip(ui, "Speed", &app.playlist.speed);
            ui::chip(ui, "ETA", &app.playlist.eta);
        });

        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            if ui::primary_button(ui, "Download Selected", !app.playlist.selected.is_empty()) {
                app.start_playlist_download();
            }
            if ui::secondary_button(ui, "Select all", !app.playlist.entries.is_empty()) {
                app.select_all_playlist_items();
            }
            if ui::secondary_button(ui, "Clear", !app.playlist.selected.is_empty()) {
                app.clear_playlist_selection();
            }
            if ui::secondary_button(ui, "Cancel", app.state.is_downloading) {
                app.cancel_download();
            }
        });
    });
}

fn items_card(app: &mut StreamNestApp, ui: &mut egui::Ui) {
    let dark = ui.visuals().dark_mode;
    ui::card(ui, |ui| {
        ui::section(ui, "Items");
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!(
                    "{} selected of {} loaded",
                    app.playlist.selected.len(),
                    app.playlist.entries.len()
                ))
                .size(12.0)
                .color(theme::text_muted(dark)),
            );
        });
        ui.add_space(4.0);

        if app.playlist.entries.is_empty() {
            ui.label(
                RichText::new("No playlist items loaded yet.")
                    .size(12.0)
                    .color(theme::text_muted(dark)),
            );
            return;
        }

        let entries = app.playlist.entries.clone();
        let mut toggles: Vec<(u32, bool)> = Vec::new();

        egui::ScrollArea::vertical()
            .max_height(280.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for entry in &entries {
                    let mut checked = app.playlist.selected.contains(&entry.index);
                    let duration = format_duration(entry.duration);
                    let label = if duration.is_empty() {
                        format!("{}. {}", entry.index, entry.title)
                    } else {
                        format!("{}. {}  ({})", entry.index, entry.title, duration)
                    };
                    if ui.checkbox(&mut checked, label).changed() {
                        toggles.push((entry.index, checked));
                    }
                }
            });

        for (index, checked) in toggles {
            if checked {
                app.playlist.selected.insert(index);
            } else {
                app.playlist.selected.remove(&index);
            }
        }
    });
}
