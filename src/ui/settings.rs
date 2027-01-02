use eframe::egui::{self, RichText};

use crate::app::StreamNestApp;
use crate::services::{bridge, runtime};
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
        quick_setup(app, ui);
        ui.add_space(12.0);
        extension_card(app, ui);
        ui.add_space(12.0);

        ui::card(ui, |ui| {
            ui::header(
                ui,
                "Advanced settings",
                "Optional yt-dlp engine options. These apply to both single and playlist downloads.",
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

/// One-card "ready to use" setup: detection status, one-click fix and the two settings
/// yt-dlp errors actually ask for (JS runtime and browser cookies).
fn quick_setup(app: &mut StreamNestApp, ui: &mut egui::Ui) {
    let dark = ui.visuals().dark_mode;
    let mut changed = false;
    let mut rerun = false;
    let mut update = false;

    ui::card(ui, |ui| {
        ui::header(
            ui,
            "Quick setup",
            "StreamNest detects and applies what yt-dlp needs automatically. Override anything below.",
        );
        ui.add_space(8.0);

        let runtime_label = match app.environment.best_runtime() {
            Some(runtime) => runtime.display(),
            None if app.setup.running => "installing...".to_string(),
            None => "not found".to_string(),
        };
        let cookie = runtime::cookie_setup(&app.state.settings);
        let browser_label = match &cookie.browser {
            Some(value) => value.clone(),
            None => "off".to_string(),
        };
        ui.horizontal_wrapped(|ui| {
            ui::chip(
                ui,
                "YT-DLP",
                if app.ytdlp_version.is_empty() {
                    "checking"
                } else {
                    app.ytdlp_version.as_str()
                },
            );
            ui::chip(ui, "JS RUNTIME", &runtime_label);
            ui::chip(ui, "BROWSER COOKIES", &browser_label);
            ui::chip(
                ui,
                "BROWSERS FOUND",
                &app.environment.browsers.len().to_string(),
            );
        });
        ui.add_space(10.0);

        ui.horizontal_wrapped(|ui| {
            if ui::primary_button(ui, "Detect & fix automatically", !app.setup.running) {
                rerun = true;
            }
            if ui::secondary_button(ui, "Install / update yt-dlp", true) {
                update = true;
            }
            if app.setup.running {
                ui.add(egui::Spinner::new().size(16.0));
            }
        });
        if !app.setup.status.is_empty() {
            ui.add_space(6.0);
            ui::muted(ui, &app.setup.status);
        }
        if !cookie.note.is_empty() {
            ui.label(
                RichText::new(format!("• {}", cookie.note))
                    .size(11.0)
                    .color(theme::WARNING),
            );
        }
        for action in app.setup.actions.iter().take(4) {
            ui::muted(ui, &format!("• {action}"));
        }
        for error in app.setup.errors.iter().take(2) {
            ui.label(
                RichText::new(format!("• {error}"))
                    .size(11.5)
                    .color(theme::WARNING),
            );
        }
        ui.add_space(10.0);

        let selected_runtime = if app.text.js_runtimes.trim().is_empty() {
            match app.environment.best_runtime() {
                Some(runtime) => format!("Automatic ({})", runtime.display()),
                None => "Automatic (detecting...)".to_string(),
            }
        } else {
            app.text.js_runtimes.clone()
        };
        let runtimes: Vec<runtime::JsRuntime> = app
            .environment
            .runtimes
            .iter()
            .filter(|item| item.is_usable())
            .cloned()
            .collect();
        ui::labeled_width(ui, "JavaScript runtime", 270.0, |ui| {
            egui::ComboBox::from_id_salt("js-runtime-choice")
                .selected_text(selected_runtime)
                .width(250.0)
                .show_ui(ui, |ui| {
                    changed |= ui
                        .selectable_value(
                            &mut app.text.js_runtimes,
                            String::new(),
                            "Automatic (detected)",
                        )
                        .changed();
                    for item in &runtimes {
                        changed |= ui
                            .selectable_value(
                                &mut app.text.js_runtimes,
                                item.yt_dlp_value(),
                                item.display(),
                            )
                            .changed();
                    }
                    for name in runtime::RUNTIME_NAMES {
                        if runtime::is_runtime_value_usable(name) {
                            changed |= ui
                                .selectable_value(
                                    &mut app.text.js_runtimes,
                                    name.to_string(),
                                    format!("{name} (from PATH)"),
                                )
                                .changed();
                        }
                    }
                });
        });
        changed |= text_row(
            ui,
            "Custom JS runtime value",
            "Optional: deno:/path/to/deno, node, quickjs (comma separated)",
            &mut app.text.js_runtimes,
        );

        let selected_browser = if app.state.settings.cookies_from_browser.is_empty() {
            "None".to_string()
        } else {
            app.state.settings.cookies_from_browser.clone()
        };
        let browsers: Vec<runtime::Browser> = app.environment.browsers.clone();
        ui::labeled_width(ui, "Cookies from browser", 270.0, |ui| {
            egui::ComboBox::from_id_salt("cookies-browser")
                .selected_text(selected_browser)
                .width(250.0)
                .show_ui(ui, |ui| {
                    changed |= ui
                        .selectable_value(
                            &mut app.state.settings.cookies_from_browser,
                            String::new(),
                            "None",
                        )
                        .changed();
                    for browser in &browsers {
                        changed |= ui
                            .selectable_value(
                                &mut app.state.settings.cookies_from_browser,
                                browser.key.clone(),
                                format!("{} (detected)", browser.label),
                            )
                            .changed();
                    }
                    for key in runtime::SUPPORTED_BROWSERS {
                        if !browsers.iter().any(|browser| browser.key == key) {
                            changed |= ui
                                .selectable_value(
                                    &mut app.state.settings.cookies_from_browser,
                                    key.to_string(),
                                    key,
                                )
                                .changed();
                        }
                    }
                });
        });
        for item in &app.environment.runtimes {
            if item.is_usable() {
                continue;
            }
            let reason = item
                .unsupported_reason
                .clone()
                .unwrap_or_else(|| "not usable by yt-dlp".to_string());
            ui.label(
                RichText::new(format!("• {} — {reason}", item.display()))
                    .size(11.0)
                    .color(theme::WARNING),
            );
        }

        let remote_label = match app.state.settings.remote_components.as_str() {
            "none" => "Off".to_string(),
            "npm" | "ejs:npm" => "npm (Deno)".to_string(),
            value if !value.is_empty() => value.to_string(),
            _ => "GitHub (automatic)".to_string(),
        };
        ui::labeled_width(ui, "EJS solver scripts", 270.0, |ui| {
            egui::ComboBox::from_id_salt("remote-components")
                .selected_text(remote_label)
                .width(250.0)
                .show_ui(ui, |ui| {
                    changed |= ui
                        .selectable_value(
                            &mut app.state.settings.remote_components,
                            String::new(),
                            "GitHub (automatic)",
                        )
                        .changed();
                    changed |= ui
                        .selectable_value(
                            &mut app.state.settings.remote_components,
                            "npm".to_string(),
                            "npm (Deno)",
                        )
                        .changed();
                    changed |= ui
                        .selectable_value(
                            &mut app.state.settings.remote_components,
                            "none".to_string(),
                            "Off (bundled yt-dlp)",
                        )
                        .changed();
                });
        });
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "Per the yt-dlp EJS wiki: --js-runtimes RUNTIME[:PATH], --no-js-runtimes, \
                 --remote-components ejs:github (EJS solver scripts) and \
                 --cookies-from-browser BROWSER[+KEYRING][:PROFILE][::CONTAINER] with the Linux \
                 keyrings basictext, gnomekeyring, kwallet, kwallet5 and kwallet6. Deno 2.3+ is \
                 recommended; yt-dlp deprecates bun, so StreamNest installs Deno for you and \
                 refreshes its managed build every 30 days. Chromium cookies on GNOME need \
                 Python's secretstorage module, which StreamNest installs system-wide with \
                 apt / pip --break-system-packages (asking for the sudo password on Linux) when \
                 needed, or uses the basictext keyring / no cookies. Detected \
                 runtimes are applied to downloads and format extraction; browser cookies are \
                 enabled when a 403/sign-in failure asks for the fix.",
            )
            .size(11.0)
            .color(theme::text_muted(dark)),
        );

        app.sync_settings_from_buffers();
        if changed {
            app.mark_settings_dirty(ui.ctx());
        }
    });

    if rerun {
        app.start_auto_setup();
    }
    if update {
        app.update_ytdlp();
    }
}

fn extension_card(app: &mut StreamNestApp, ui: &mut egui::Ui) {
    let dark = ui.visuals().dark_mode;
    let mut open_chromium = false;
    let mut open_firefox = false;
    let browsers: Vec<runtime::Browser> = app.environment.browsers.clone();

    ui::card(ui, |ui| {
        ui::header(
            ui,
            "Companion browser extension",
            "Send the site you are browsing, or any link on it, straight to StreamNest.",
        );
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui::chip(ui, "LOCAL BRIDGE", &format!("127.0.0.1:{}", bridge::port()));
            ui::chip(ui, "BROWSERS", "Chromium + Firefox");
        });
        ui.add_space(8.0);
        if browsers.is_empty() {
            ui::muted(
                ui,
                "No supported browser detected yet. Re-run Detect & fix automatically.",
            );
        } else {
            ui.horizontal_wrapped(|ui| {
                for browser in &browsers {
                    ui::chip(ui, &browser.label, &browser.location);
                }
            });
        }
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if ui::secondary_button(ui, "Open Chromium folder", true) {
                open_chromium = true;
            }
            if ui::secondary_button(ui, "Open Firefox folder", true) {
                open_firefox = true;
            }
        });
        ui.add_space(6.0);
        ui.label(
            RichText::new(
                "Chromium: chrome://extensions (or edge://, brave://, vivaldi://, opera://extensions) \
                 → Developer mode → Load unpacked → chromium folder.",
            )
            .size(11.0)
            .color(theme::text_muted(dark)),
        );
        ui.label(
            RichText::new(
                "Firefox: about:debugging#/runtime/this-firefox → Load Temporary Add-on → \
                 firefox/manifest.json.",
            )
            .size(11.0)
            .color(theme::text_muted(dark)),
        );
        ui::muted(
            ui,
            "Both folders ship with the app and are copied to the local state directory on startup.",
        );
    });

    if open_chromium {
        app.open_extension_folder(false);
    } else if open_firefox {
        app.open_extension_folder(true);
    }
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
    changed |= text_row(
        ui,
        "Languages",
        "e.g. en,es,fr (empty for all)",
        &mut app.text.subtitles_langs,
    );
    ui.add_space(6.0);
    ui::labeled_width(ui, "Convert subtitles", 170.0, |ui| {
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

    changed
}

fn cookies_section(app: &mut StreamNestApp, ui: &mut egui::Ui) -> bool {
    let mut changed = false;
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
    ui::labeled_width(ui, "Convert thumbnail", 170.0, |ui| {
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
