use std::path::PathBuf;

use eframe::egui::{self, RichText};

use crate::app::{LogKind, StreamNestApp};
use crate::services::ffmpeg;
use crate::theme;
use crate::ui;

pub fn draw(app: &mut StreamNestApp, ctx: &egui::Context) {
    result_dialog(app, ctx);
    history_details(app, ctx);
    confirm_erase(app, ctx);
    log_window(app, ctx);
    ffmpeg_confirm(app, ctx);
    ffmpeg_password(app, ctx);
    sudo_password(app, ctx);
    folder_picker(app, ctx);
}

fn window(title: &str) -> egui::Window<'static> {
    egui::Window::new(title.to_string())
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
}

fn result_dialog(app: &mut StreamNestApp, ctx: &egui::Context) {
    let Some(dialog) = app.view.result_dialog.clone() else {
        return;
    };
    let mut close = false;
    let mut fix = false;
    let mut settings = false;

    window(&dialog.title).default_width(470.0).show(ctx, |ui| {
        let success = dialog.title.contains("Completed");
        ui.label(
            RichText::new(if success {
                "DOWNLOAD COMPLETED"
            } else {
                "DOWNLOAD NOT COMPLETED"
            })
            .size(10.0)
            .strong()
            .color(theme::success_or_error(!success)),
        );
        ui.add_space(8.0);
        ui.label(RichText::new(dialog.message.clone()).size(12.5));
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            if ui::primary_button(ui, "OK", true) {
                close = true;
            }
            if dialog.fix_for.is_some() {
                if ui::secondary_button(ui, "Open settings", true) {
                    settings = true;
                }
                if ui::secondary_button(ui, "Fix automatically", !app.setup.running) {
                    fix = true;
                }
            }
        });
        if dialog.fix_for.is_some() {
            ui.add_space(4.0);
            ui.label(
                RichText::new("Fix automatically updates yt-dlp, installs a JS runtime if needed, enables cookies from your detected browser and retries.")
                    .size(11.0)
                    .color(theme::text_muted(ui.visuals().dark_mode)),
            );
        }
    });

    if let Some(context) = dialog.fix_for {
        if fix {
            app.fix_automatically(context);
        } else if settings {
            app.open_settings();
        }
    }
    if close {
        app.view.result_dialog = None;
    }
}

fn history_details(app: &mut StreamNestApp, ctx: &egui::Context) {
    let Some(entry) = app.view.history_details.clone() else {
        return;
    };
    let mut close = false;

    window("History details")
        .default_width(520.0)
        .show(ctx, |ui| {
            let rows = [
                ("Title", entry.title.clone()),
                ("Platform", entry.platform_label().to_string()),
                ("Timestamp", entry.timestamp.clone()),
                ("Context", entry.context.clone()),
                ("Mode", entry.mode.clone()),
                ("Quality", entry.quality.clone()),
                ("Save folder", entry.save_directory.clone()),
                (
                    "URL",
                    if entry.url.is_empty() {
                        "-".to_string()
                    } else {
                        entry.url.clone()
                    },
                ),
                ("Result", entry.message.clone()),
            ];
            for (label, value) in rows {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("{label}:")).size(11.5).strong());
                    ui.label(RichText::new(value).size(11.5).monospace());
                });
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui::primary_button(ui, "Close", true) {
                    close = true;
                }
            });
        });

    if close {
        app.view.history_details = None;
    }
}

fn confirm_erase(app: &mut StreamNestApp, ctx: &egui::Context) {
    if !app.view.confirm_erase {
        return;
    }

    let mut cancel = false;
    let mut erase = false;

    window("Erase download history")
        .default_width(460.0)
        .show(ctx, |ui| {
            ui.label("This will permanently remove all saved history entries.");
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui::secondary_button(ui, "Cancel", true) {
                    cancel = true;
                }
                if ui::primary_button(ui, "Erase", true) {
                    erase = true;
                }
            });
        });

    if cancel {
        app.view.confirm_erase = false;
    }
    if erase {
        app.erase_history();
    }
}

fn log_line_color(line: &str, dark: bool) -> egui::Color32 {
    let upper = line.to_ascii_uppercase();
    if upper.contains("ERROR") {
        theme::ERROR
    } else if upper.contains("WARNING") {
        theme::WARNING
    } else if upper.trim_start().starts_with("HINT") {
        theme::INFO
    } else if upper.starts_with("[DOWNLOAD]") || upper.starts_with("[INFO]") {
        theme::text_muted(dark)
    } else {
        theme::text_primary(dark)
    }
}

fn log_window(app: &mut StreamNestApp, ctx: &egui::Context) {
    let Some(kind) = app.view.log_window else {
        return;
    };

    let title = match kind {
        LogKind::Ffmpeg => "FFmpeg install log",
        LogKind::Ytdlp => "yt-dlp log",
    };
    let lines: Vec<String> = match kind {
        LogKind::Ffmpeg => app.logs.ffmpeg_install.clone(),
        LogKind::Ytdlp => app.logs.ytdlp.clone(),
    };

    let mut close = false;
    let mut copy = false;

    egui::Window::new(title)
        .collapsible(false)
        .resizable(true)
        .default_size([840.0, 540.0])
        .min_size([520.0, 320.0])
        .show(ctx, |ui| {
            let dark = ui.visuals().dark_mode;
            let errors = lines.iter().filter(|line| line.contains("ERROR")).count();
            let warnings = lines.iter().filter(|line| line.contains("WARNING")).count();

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{} lines", lines.len()))
                        .size(11.5)
                        .color(theme::text_muted(dark)),
                );
                if errors > 0 {
                    ui.label(
                        RichText::new(format!("{errors} errors"))
                            .size(11.5)
                            .color(theme::ERROR),
                    );
                }
                if warnings > 0 {
                    ui.label(
                        RichText::new(format!("{warnings} warnings"))
                            .size(11.5)
                            .color(theme::WARNING),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui::secondary_button(ui, "Copy all", !lines.is_empty()) {
                        copy = true;
                    }
                });
            });

            ui.add_space(6.0);

            egui::Frame::NONE
                .fill(theme::input(dark))
                .stroke(egui::Stroke::new(1.0_f32, theme::border(dark)))
                .corner_radius(egui::CornerRadius::same(10))
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::vertical()
                        .stick_to_bottom(true)
                        .max_height(360.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            if lines.is_empty() {
                                ui.label(
                                    RichText::new("Nothing has been logged yet.")
                                        .size(12.0)
                                        .color(theme::text_muted(dark)),
                                );
                            }
                            for line in &lines {
                                ui.label(
                                    RichText::new(line)
                                        .monospace()
                                        .size(11.5)
                                        .color(log_line_color(line, dark)),
                                );
                            }
                        });
                });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui::primary_button(ui, "Close", true) {
                    close = true;
                }
                ui.label(
                    RichText::new("Hints for common failures are added to the log automatically.")
                        .size(11.0)
                        .color(theme::text_muted(dark)),
                );
            });
        });

    if copy {
        let text = lines.join("\n");
        ctx.copy_text(text);
    }
    if close {
        app.view.log_window = None;
    }
}

fn ffmpeg_confirm(app: &mut StreamNestApp, ctx: &egui::Context) {
    let Some(plan) = app.view.ffmpeg_confirm.clone() else {
        return;
    };

    let mut cancel = false;
    let mut install = false;
    let needs_password = ffmpeg::plan_requires_password(&plan);

    window("Install FFmpeg")
        .default_width(560.0)
        .show(ctx, |ui| {
            ui.label("Run the following command(s) to install FFmpeg?");
            ui.add_space(8.0);
            for step in &plan {
                ui.label(RichText::new(step.display()).monospace().size(11.0));
            }
            if needs_password {
                ui.add_space(8.0);
                ui.label(
                    RichText::new("A password prompt will appear for privileged commands.")
                        .size(11.0)
                        .color(theme::WARNING),
                );
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui::secondary_button(ui, "Cancel", true) {
                    cancel = true;
                }
                if ui::primary_button(ui, "Install", true) {
                    install = true;
                }
            });
        });

    if cancel {
        app.view.ffmpeg_confirm = None;
    }
    if install {
        app.confirm_ffmpeg_install();
    }
}

fn ffmpeg_password(app: &mut StreamNestApp, ctx: &egui::Context) {
    if app.view.ffmpeg_password.is_none() {
        return;
    }

    let mut cancel = false;
    let mut submit = false;

    window("Administrator password required")
        .default_width(440.0)
        .show(ctx, |ui| {
            ui.label("Enter your password to run privileged install commands.");
            ui.add_space(6.0);
            if let Some(password) = app.view.ffmpeg_password.as_mut() {
                ui.add(
                    egui::TextEdit::singleline(password)
                        .password(true)
                        .desired_width(f32::INFINITY),
                );
            }
            if let Some(error) = app.view.password_error.clone() {
                ui.label(RichText::new(error).size(11.0).color(theme::ERROR));
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui::secondary_button(ui, "Cancel", true) {
                    cancel = true;
                }
                if ui::primary_button(ui, "Continue", true) {
                    submit = true;
                }
            });
        });

    if cancel {
        app.cancel_ffmpeg_password();
    }
    if submit {
        app.submit_ffmpeg_password();
    }
}

/// Linux system install of Python secretstorage: ask for the sudo password before running apt/pip.
fn sudo_password(app: &mut StreamNestApp, ctx: &egui::Context) {
    if app.view.sudo_password.is_none() {
        return;
    }

    let mut cancel = false;
    let mut submit = false;

    window("Administrator password required")
        .default_width(480.0)
        .show(ctx, |ui| {
            ui.label(
                "StreamNest needs to install Python's secretstorage module system-wide so                  yt-dlp can read Chromium cookies from the GNOME keyring.",
            );
            ui.add_space(6.0);
            ui.label(RichText::new("Commands that may run:").size(11.5).strong());
            ui.label(
                RichText::new("sudo apt-get install -y python3-secretstorage")
                    .monospace()
                    .size(11.0),
            );
            ui.label(
                RichText::new("sudo python3 -m pip install --break-system-packages secretstorage")
                    .monospace()
                    .size(11.0),
            );
            ui.add_space(8.0);
            ui.label("Enter your password to run privileged install commands.");
            if let Some(password) = app.view.sudo_password.as_mut() {
                ui.add(
                    egui::TextEdit::singleline(password)
                        .password(true)
                        .desired_width(f32::INFINITY),
                );
            }
            if let Some(error) = app.view.password_error.clone() {
                ui.label(RichText::new(error).size(11.0).color(theme::ERROR));
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui::secondary_button(ui, "Skip (use basictext)", true) {
                    cancel = true;
                }
                if ui::primary_button(ui, "Install system-wide", true) {
                    submit = true;
                }
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new("Skipping still works: yt-dlp uses the +basictext keyring or no browser cookies.")
                    .size(11.0)
                    .color(theme::text_muted(ui.visuals().dark_mode)),
            );
        });

    if cancel {
        app.cancel_sudo_password();
    }
    if submit {
        app.submit_sudo_password();
    }
}

fn folder_picker(app: &mut StreamNestApp, ctx: &egui::Context) {
    if app.view.folder_picker.is_none() {
        return;
    }

    let mut navigate: Option<PathBuf> = None;
    let mut apply = false;
    let mut cancel = false;

    egui::Window::new("Select download folder")
        .collapsible(false)
        .resizable(true)
        .default_size([580.0, 440.0])
        .show(ctx, |ui| {
            let Some(picker) = app.view.folder_picker.as_mut() else {
                return;
            };

            ui.horizontal(|ui| {
                if ui.button("Up").clicked() {
                    if let Some(parent) = picker.current.parent() {
                        navigate = Some(parent.to_path_buf());
                    }
                }
                ui.add(
                    egui::TextEdit::singleline(&mut picker.input)
                        .hint_text("Type a folder path")
                        .desired_width(f32::INFINITY),
                );
                if ui.button("Go").clicked() {
                    navigate = Some(PathBuf::from(picker.input.trim()));
                }
            });

            if let Some(error) = picker.error.clone() {
                ui.label(RichText::new(error).size(11.0).color(theme::ERROR));
            }

            ui.add_space(4.0);
            egui::ScrollArea::vertical()
                .max_height(260.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for entry in picker.entries.clone() {
                        let name = entry
                            .file_name()
                            .map(|name| name.to_string_lossy().to_string())
                            .unwrap_or_else(|| entry.to_string_lossy().to_string());
                        if ui.selectable_label(false, format!("> {name}")).clicked() {
                            navigate = Some(entry);
                        }
                    }
                });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui::secondary_button(ui, "Cancel", true) {
                    cancel = true;
                }
                if ui::primary_button(ui, "Use this folder", true) {
                    apply = true;
                }
            });
        });

    if cancel {
        app.close_folder_picker();
    } else if apply {
        app.apply_picked_folder();
    } else if let Some(target) = navigate {
        app.navigate_folder_picker(target);
    }
}
