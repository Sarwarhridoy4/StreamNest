use eframe::egui::{self, Color32, RichText};

use crate::theme;

pub mod about;
pub mod dialogs;
pub mod history;
pub mod playlist;
pub mod settings;
pub mod single;
pub mod welcome;

pub const CONTENT_MAX_WIDTH: f32 = 1000.0;

/// Centers content horizontally, capped at `max_width`.
pub fn centered(ui: &mut egui::Ui, max_width: f32, add: impl FnOnce(&mut egui::Ui)) {
    let available = ui.available_width();
    let width = available.min(max_width);
    let margin = ((available - width) * 0.5).max(0.0);
    ui.horizontal(|ui| {
        ui.add_space(margin);
        ui.vertical(|ui| {
            ui.set_width(width);
            add(ui);
        });
    });
}

pub fn logo(ui: &mut egui::Ui, texture: Option<&egui::TextureHandle>, size: f32) {
    match texture {
        Some(texture) => {
            ui.add(egui::Image::new(egui::load::SizedTexture::new(
                texture.id(),
                egui::vec2(size, size),
            )));
        }
        None => {
            ui.label(
                RichText::new("SN")
                    .size(size * 0.45)
                    .strong()
                    .color(theme::PRIMARY),
            );
        }
    }
}

pub fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let dark = ui.visuals().dark_mode;
    theme::card_frame(dark).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui);
    });
}

pub fn header(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    let dark = ui.visuals().dark_mode;
    ui.label(RichText::new(title).size(24.0).strong());
    ui.label(
        RichText::new(subtitle)
            .size(12.5)
            .color(theme::text_muted(dark)),
    );
}

pub fn muted(ui: &mut egui::Ui, text: &str) {
    let dark = ui.visuals().dark_mode;
    ui.label(
        RichText::new(text)
            .size(12.0)
            .color(theme::text_muted(dark)),
    );
}

pub fn section(ui: &mut egui::Ui, label: &str) {
    let dark = ui.visuals().dark_mode;
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label.to_uppercase())
                .size(10.0)
                .strong()
                .color(theme::text_muted(dark)),
        );
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width().max(1.0), 1.0),
            egui::Sense::hover(),
        );
        ui.painter().hline(
            rect.x_range(),
            rect.center().y,
            egui::Stroke::new(1.0_f32, theme::divider(dark)),
        );
    });
    ui.add_space(2.0);
}

pub fn labeled(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    let dark = ui.visuals().dark_mode;
    ui.vertical(|ui| {
        ui.label(
            RichText::new(label)
                .size(11.5)
                .color(theme::text_muted(dark)),
        );
        add(ui);
    });
}

pub fn chip(ui: &mut egui::Ui, label: &str, value: &str) {
    let dark = ui.visuals().dark_mode;
    let value = if value.trim().is_empty() { "-" } else { value };
    egui::Frame::NONE
        .fill(theme::chip_bg(dark))
        .stroke(egui::Stroke::new(1.0_f32, theme::border(dark)))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(label)
                        .size(9.5)
                        .color(theme::text_muted(dark)),
                );
                ui.label(RichText::new(value).size(12.5));
            });
        });
}

pub fn progress(ui: &mut egui::Ui, value: f32) {
    ui.add(
        egui::ProgressBar::new(value.clamp(0.0, 1.0))
            .desired_width(ui.available_width())
            .show_percentage(),
    );
}

pub fn primary_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> bool {
    let fill = if enabled {
        theme::PRIMARY
    } else {
        Color32::from_gray(120)
    };
    let button = egui::Button::new(RichText::new(label).size(13.5).color(Color32::WHITE))
        .fill(fill)
        .corner_radius(egui::CornerRadius::same(16))
        .min_size(egui::vec2(132.0, 34.0));
    ui.add_enabled(enabled, button).clicked()
}

pub fn secondary_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> bool {
    let color = if enabled {
        theme::SECONDARY
    } else {
        Color32::from_gray(120)
    };
    let button = egui::Button::new(RichText::new(label).size(12.5).color(color))
        .fill(Color32::TRANSPARENT)
        .stroke(egui::Stroke::new(1.5_f32, color))
        .corner_radius(egui::CornerRadius::same(16))
        .min_size(egui::vec2(110.0, 30.0));
    ui.add_enabled(enabled, button).clicked()
}

pub fn text_field(ui: &mut egui::Ui, value: &mut String, hint: &str) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    egui::Frame::NONE
        .fill(theme::input(dark))
        .stroke(egui::Stroke::new(1.0_f32, theme::border(dark)))
        .corner_radius(egui::CornerRadius::same(9))
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(
                egui::TextEdit::singleline(value)
                    .hint_text(hint)
                    .desired_width(f32::INFINITY),
            )
        })
        .inner
}

/// Pill shaped tab used by the bottom navigation bar.
pub fn nav_item(ui: &mut egui::Ui, label: &str, selected: bool) -> bool {
    let dark = ui.visuals().dark_mode;
    let (fill, text_color, stroke) = if selected {
        (
            theme::PRIMARY,
            egui::Color32::WHITE,
            egui::Stroke::new(1.0_f32, theme::PRIMARY),
        )
    } else {
        (
            egui::Color32::TRANSPARENT,
            theme::text_muted(dark),
            egui::Stroke::new(1.0_f32, theme::border(dark)),
        )
    };
    let button = egui::Button::new(RichText::new(label).size(13.5).color(text_color))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(egui::CornerRadius::same(18))
        .min_size(egui::vec2(108.0, 32.0));
    ui.add(button).clicked()
}
