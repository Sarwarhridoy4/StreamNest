use eframe::egui::{self, RichText};

use crate::app::StreamNestApp;
use crate::theme;
use crate::ui;

fn text_row(ui: &mut egui::Ui, label: &str, hint: &str, value: &mut String) -> bool {
    let mut changed = false;
    ui::labeled(ui, label, |ui| {
        let response = ui::text_field(ui, value, hint);
        changed = response.changed();
    });
    changed
}

pub fn draw(app: &mut StreamNestApp, ui: &mut egui::Ui) {
    let dark = ui.visuals().dark_mode;

    ui.add_space(12.0);
    ui::centered(ui, ui::CONTENT_MAX_WIDTH, |ui| {
        ui::card(ui, |ui| {
            ui::header(
                ui,
                "Settings",
                "Advanced yt-dlp engine options. These apply to both single and playlist downloads.",
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui::muted(
                    ui,
                    &format!(
                        "yt-dlp: {}",
                        if app.ytdlp_version.is_empty() {
                            "unknown".to_string()
                        } else {
                            app.ytdlp_version.clone()
                        }
                    ),
                );
                let ffmpeg_version = app
                    .ffmpeg
                    .version
                    .clone()
                    .unwrap_or_else(|| "not detected".to_string());
                ui::muted(ui, &format!("FFmpeg: {ffmpeg_version}"));
                if ui::secondary_button(ui, "Install / update yt-dlp", true) {
                    app.update_ytdlp();
                }
            });

            let mut changed = false;
            changed |= checkboxes_and_subs(app, ui);
            ui::section(ui, "Cookies / proxy");
            changed |= cookies_section(app, ui);
            ui::section(ui, "Thumbnails");
            changed |= thumbnails_section(app, ui);
            ui::section(ui, "Rate limit / sleep");
            changed |= text_row(
                ui,
                "Rate limit",
                "e.g. 50K, 2M (bytes/sec)",
                &mut app.text.rate_limit,
            );
            changed |= text_row(
                ui,
                "Sleep interval",
                "Seconds before each download",
                &mut app.text.sleep_interval,
            );
            changed |= text_row(
                ui,
                "Sleep requests",
                "Seconds between extraction requests",
                &mut app.text.sleep_requests,
            );
            ui::section(ui, "Download archive");
            changed |= text_row(
                ui,
                "Archive file",
                "Skip already-downloaded URLs",
                &mut app.text.download_archive,
            );
            ui::section(ui, "yt-dlp engine");
            changed |= text_row(
                ui,
                "Format sort",
                "e.g. res,ext:mp4:mime,fps",
                &mut app.text.format_sort,
            );
            changed |= ui
                .checkbox(&mut app.state.settings.verbose, "Verbose output")
                .changed();
            changed |= ui
                .checkbox(&mut app.state.settings.no_warnings, "No warnings")
                .changed();
            changed |= ui
                .checkbox(&mut app.state.settings.geobypass, "Geo bypass")
                .changed();
            changed |= text_row(
                ui,
                "Max downloads",
                "Max number of items to download",
                &mut app.text.max_downloads,
            );
            ui.horizontal_wrapped(|ui| {
                changed |= ui
                    .checkbox(
                        &mut app.state.settings.playlist_reverse,
                        "Reverse playlist order",
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut app.state.settings.playlist_random,
                        "Random playlist order",
                    )
                    .changed();
            });
            ui::section(ui, "Chapters and metadata");
            ui.horizontal_wrapped(|ui| {
                changed |= ui
                    .checkbox(&mut app.state.settings.embed_chapters, "Embed chapters")
                    .changed();
                changed |= ui
                    .checkbox(&mut app.state.settings.split_chapters, "Split by chapters")
                    .changed();
                changed |= ui
                    .checkbox(&mut app.state.settings.write_info_json, "Write info JSON")
                    .changed();
            });
            ui.horizontal_wrapped(|ui| {
                changed |= ui
                    .checkbox(
                        &mut app.state.settings.write_description,
                        "Write description",
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut app.state.settings.write_annotations,
                        "Write annotations",
                    )
                    .changed();
                changed |= ui
                    .checkbox(&mut app.state.settings.add_metadata, "Add metadata")
                    .changed();
            });
            ui::section(ui, "Network");
            changed |= text_row(
                ui,
                "User-Agent",
                "Custom User-Agent string",
                &mut app.text.user_agent,
            );
            changed |= text_row(ui, "Referer", "Referer URL", &mut app.text.referer);
            changed |= text_row(
                ui,
                "JS runtime",
                "Optional: deno, node, or deno:/path/to/deno (newer yt-dlp needs it for YouTube)",
                &mut app.text.js_runtimes,
            );
            changed |= text_row(
                ui,
                "Socket timeout",
                "Seconds before failing on unresponsive host",
                &mut app.text.socket_timeout,
            );
            ui::section(ui, "Overwrites");
            ui.horizontal_wrapped(|ui| {
                changed |= ui
                    .checkbox(&mut app.state.settings.no_overwrites, "No overwrites")
                    .changed();
                changed |= ui
                    .checkbox(&mut app.state.settings.force_overwrites, "Force overwrites")
                    .changed();
                changed |= ui
                    .checkbox(&mut app.state.settings.no_part, "No .part files")
                    .changed();
            });

            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                if ui::secondary_button(ui, "Reset settings", true) {
                    app.reset_settings();
                }
                ui.label(
                    RichText::new("Settings are stored encrypted in your local state directory.")
                        .size(11.0)
                        .color(theme::text_muted(dark)),
                );
            });

            app.sync_settings_from_buffers();
            if changed {
                app.mark_settings_dirty(ui.ctx());
            }
        });
    });
}

fn checkboxes_and_subs(app: &mut StreamNestApp, ui: &mut egui::Ui) -> bool {
    let mut changed = false;

    ui::section(ui, "Subtitles");
    ui.horizontal_wrapped(|ui| {
        changed |= ui
            .checkbox(
                &mut app.state.settings.subtitles_enabled,
                "Download subtitles",
            )
            .changed();
        changed |= ui
            .checkbox(
                &mut app.state.settings.embed_subtitles,
                "Embed subtitles in file",
            )
            .changed();
    });
    ui.horizontal_wrapped(|ui| {
        changed |= text_row(
            ui,
            "Languages",
            "e.g. en,es,fr (empty for all)",
            &mut app.text.subtitles_langs,
        );
        ui::labeled(ui, "Convert subtitles", |ui| {
            egui::ComboBox::from_id_salt("convert-subs")
                .selected_text(if app.state.settings.convert_subs.is_empty() {
                    "Keep original".to_string()
                } else {
                    app.state.settings.convert_subs.to_uppercase()
                })
                .width(150.0)
                .show_ui(ui, |ui| {
                    changed |= ui
                        .selectable_value(
                            &mut app.state.settings.convert_subs,
                            String::new(),
                            "Keep original",
                        )
                        .changed();
                    for value in ["srt", "vtt", "ttml"] {
                        changed |= ui
                            .selectable_value(
                                &mut app.state.settings.convert_subs,
                                value.to_string(),
                                value.to_uppercase(),
                            )
                            .changed();
                    }
                });
        });
    });

    changed
}

fn cookies_section(app: &mut StreamNestApp, ui: &mut egui::Ui) -> bool {
    let mut changed = false;

    ui.horizontal_wrapped(|ui| {
        ui::labeled(ui, "Cookies from browser", |ui| {
            let selected = if app.state.settings.cookies_from_browser.is_empty() {
                "None".to_string()
            } else {
                app.state.settings.cookies_from_browser.clone()
            };
            egui::ComboBox::from_id_salt("cookies-browser")
                .selected_text(selected)
                .width(150.0)
                .show_ui(ui, |ui| {
                    changed |= ui
                        .selectable_value(
                            &mut app.state.settings.cookies_from_browser,
                            String::new(),
                            "None",
                        )
                        .changed();
                    for browser in ["chrome", "firefox", "edge", "safari", "opera", "brave"] {
                        changed |= ui
                            .selectable_value(
                                &mut app.state.settings.cookies_from_browser,
                                browser.to_string(),
                                browser,
                            )
                            .changed();
                    }
                });
        });
    });

    changed |= text_row(
        ui,
        "Cookies file",
        "Path to cookies.txt",
        &mut app.text.cookies_file,
    );
    changed |= text_row(
        ui,
        "Proxy",
        "e.g. socks5://127.0.0.1:1080",
        &mut app.text.proxy,
    );

    changed
}

fn thumbnails_section(app: &mut StreamNestApp, ui: &mut egui::Ui) -> bool {
    let mut changed = false;

    ui.horizontal_wrapped(|ui| {
        changed |= ui
            .checkbox(
                &mut app.state.settings.thumbnails_enabled,
                "Download thumbnail",
            )
            .changed();
        changed |= ui
            .checkbox(
                &mut app.state.settings.embed_thumbnail,
                "Embed thumbnail in file",
            )
            .changed();
    });
    ui::labeled(ui, "Convert thumbnail", |ui| {
        egui::ComboBox::from_id_salt("convert-thumbnails")
            .selected_text(if app.state.settings.convert_thumbnails.is_empty() {
                "Keep original".to_string()
            } else {
                app.state.settings.convert_thumbnails.to_uppercase()
            })
            .width(150.0)
            .show_ui(ui, |ui| {
                changed |= ui
                    .selectable_value(
                        &mut app.state.settings.convert_thumbnails,
                        String::new(),
                        "Keep original",
                    )
                    .changed();
                for value in ["jpg", "png", "webp"] {
                    changed |= ui
                        .selectable_value(
                            &mut app.state.settings.convert_thumbnails,
                            value.to_string(),
                            value.to_uppercase(),
                        )
                        .changed();
                }
            });
    });

    changed
}
