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

/// Red rounded play mark used in the header and empty preview states.
pub fn play_badge(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size * 1.42, size), egui::Sense::hover());
    let center = rect.center();
    let half_height = size * 0.24;
    let half_width = half_height * 0.92;
    ui.painter().rect_filled(
        rect,
        egui::CornerRadius::same((size * 0.22) as u8),
        theme::PRIMARY,
    );
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            egui::pos2(center.x - half_width, center.y - half_height),
            egui::pos2(center.x + half_width, center.y),
            egui::pos2(center.x - half_width, center.y + half_height),
        ],
        Color32::WHITE,
        egui::Stroke::NONE,
    ));
}

/// 16:9 preview with a rounded image, loading/empty states and an optional duration badge.
pub fn thumbnail(
    ui: &mut egui::Ui,
    texture: Option<&egui::TextureHandle>,
    width: f32,
    loading: bool,
    error: Option<&str>,
    badge: Option<&str>,
) {
    let dark = ui.visuals().dark_mode;
    let height = (width * 9.0 / 16.0).max(120.0);
    let radius = egui::CornerRadius::same(12);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());

    if let Some(texture) = texture {
        egui::Image::from_texture(egui::load::SizedTexture::new(texture.id(), rect.size()))
            .corner_radius(radius)
            .bg_fill(theme::surface(dark))
            .alt_text("Video thumbnail preview")
            .paint_at(ui, rect);
        if let Some(label) = badge {
            paint_badge(ui, rect, label);
        }
        return;
    }

    let painter = ui.painter();
    painter.rect_filled(rect, radius, theme::surface(dark));
    painter.rect_stroke(
        rect,
        radius,
        egui::Stroke::new(1.0_f32, theme::divider(dark)),
        egui::StrokeKind::Middle,
    );

    let mark = egui::Rect::from_center_size(rect.center(), egui::vec2(58.0, 38.0));
    painter.rect_filled(mark, egui::CornerRadius::same(9), theme::accent_soft(dark));
    let center = mark.center();
    painter.add(egui::Shape::convex_polygon(
        vec![
            egui::pos2(center.x - 7.0, center.y - 9.0),
            egui::pos2(center.x + 7.0, center.y),
            egui::pos2(center.x - 7.0, center.y + 9.0),
        ],
        theme::PRIMARY,
        egui::Stroke::NONE,
    ));

    let message = if loading {
        "Loading thumbnail..."
    } else if error.is_some() {
        "Preview unavailable"
    } else {
        "Paste a link and load formats to preview"
    };
    painter.text(
        egui::pos2(rect.center().x, rect.max.y - 22.0),
        egui::Align2::CENTER_CENTER,
        message,
        egui::FontId::proportional(12.0),
        theme::text_muted(dark),
    );
}

fn paint_badge(ui: &egui::Ui, rect: egui::Rect, label: &str) {
    let painter = ui.painter();
    let galley = painter.layout_no_wrap(
        label.to_string(),
        egui::FontId::proportional(11.0),
        Color32::WHITE,
    );
    let padding = egui::vec2(8.0, 5.0);
    let size = galley.size() + padding * 2.0;
    let badge = egui::Rect::from_min_size(
        egui::pos2(rect.max.x - size.x - 10.0, rect.max.y - size.y - 10.0),
        size,
    );
    painter.rect_filled(
        badge,
        egui::CornerRadius::same(4),
        Color32::from_black_alpha(190),
    );
    painter.galley(badge.min + padding, galley, Color32::WHITE);
}

pub fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let dark = ui.visuals().dark_mode;
    theme::card_frame(dark).show(ui, |ui| {
        add(ui);
    });
}

pub fn header(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    let dark = ui.visuals().dark_mode;
    ui.label(RichText::new(title).size(22.0).strong());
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
        .inner_margin(egui::Margin::symmetric(12, 7))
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
            .fill(theme::PRIMARY)
            .corner_radius(egui::CornerRadius::same(6))
            .show_percentage(),
    );
}

pub fn primary_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> bool {
    let dark = ui.visuals().dark_mode;
    let (fill, color, stroke) = if enabled {
        (
            theme::PRIMARY,
            Color32::WHITE,
            egui::Stroke::new(1.0_f32, theme::PRIMARY_DARK),
        )
    } else {
        (
            theme::surface(dark),
            theme::text_muted(dark),
            egui::Stroke::new(1.0_f32, theme::border(dark)),
        )
    };
    let button = egui::Button::new(RichText::new(label).size(13.0).strong().color(color))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(egui::CornerRadius::same(18))
        .min_size(egui::vec2(140.0, 36.0));
    ui.add_enabled(enabled, button).clicked()
}

pub fn secondary_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> bool {
    let dark = ui.visuals().dark_mode;
    let color = if enabled {
        theme::text_primary(dark)
    } else {
        theme::text_muted(dark)
    };
    let button = egui::Button::new(RichText::new(label).size(12.5).color(color))
        .fill(theme::surface(dark))
        .stroke(egui::Stroke::new(1.0_f32, theme::border(dark)))
        .corner_radius(egui::CornerRadius::same(18))
        .min_size(egui::vec2(100.0, 30.0));
    ui.add_enabled(enabled, button).clicked()
}

pub fn text_field(ui: &mut egui::Ui, value: &mut String, hint: &str) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    egui::Frame::NONE
        .fill(theme::input(dark))
        .stroke(egui::Stroke::new(1.0_f32, theme::border(dark)))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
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
            egui::Stroke::new(1.0_f32, egui::Color32::TRANSPARENT),
        )
    };
    let button = egui::Button::new(RichText::new(label).size(13.0).color(text_color))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(egui::CornerRadius::same(18))
        .min_size(egui::vec2(96.0, 32.0));
    ui.add(button).clicked()
}
