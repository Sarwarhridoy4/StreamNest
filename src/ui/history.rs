use eframe::egui::{self, RichText};

use crate::app::StreamNestApp;
use crate::theme;
use crate::ui;

pub fn draw(app: &mut StreamNestApp, ui: &mut egui::Ui) {
    let dark = ui.visuals().dark_mode;

    ui.add_space(12.0);
    ui::centered(ui, ui::CONTENT_MAX_WIDTH, |ui| {
        ui::card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Download History").size(20.0).strong());
                    ui.label(
                        RichText::new("Encrypted local history of your completed downloads. Select an entry to view details.")
                            .size(11.5)
                            .color(theme::text_muted(dark)),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui::secondary_button(ui, "Erase History", !app.state.history.is_empty()) {
                        app.view.confirm_erase = true;
                    }
                });
            });

            ui.add_space(8.0);
            let summary = if app.state.history.is_empty() {
                "No downloads yet.".to_string()
            } else {
                format!("{} item(s) saved", app.state.history.len())
            };
            ui::muted(ui, &summary);
            ui.add_space(6.0);

            if app.state.history.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(24.0);
                    ui.label(RichText::new("No downloads yet").size(16.0).strong());
                    ui.label(
                        RichText::new("Your completed downloads will appear here.")
                            .size(12.0)
                            .color(theme::text_muted(dark)),
                    );
                    ui.add_space(24.0);
                });
                return;
            }

            let entries = app.state.history.clone();
            let mut selected = None;
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(520.0)
                .show(ui, |ui| {
                    for entry in &entries {
                        let fill = theme::chip_bg(dark);
                        egui::Frame::NONE
                            .fill(fill)
                            .stroke(egui::Stroke::new(1.0_f32, theme::border(dark)))
                            .corner_radius(egui::CornerRadius::same(12))
                            .inner_margin(egui::Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                let icon = if entry.is_playlist() {
                                    "Playlist"
                                } else {
                                    "Media"
                                };
                                let title = format!(
                                    "{icon} • {} • {}",
                                    entry.platform_label(),
                                    entry.title
                                );
                                let details = format!(
                                    "{} • {} • {}",
                                    entry.timestamp,
                                    entry.mode.to_uppercase(),
                                    entry.quality
                                );
                                if ui
                                    .add(
                                        egui::Label::new(RichText::new(title).size(12.5))
                                            .sense(egui::Sense::click()),
                                    )
                                    .clicked()
                                {
                                    selected = Some(entry.clone());
                                }
                                ui.label(
                                    RichText::new(details)
                                        .size(10.5)
                                        .color(theme::text_muted(dark)),
                                );
                            });
                        ui.add_space(6.0);
                    }
                });

            if let Some(entry) = selected {
                app.view.history_details = Some(entry);
            }
        });
    });
}
