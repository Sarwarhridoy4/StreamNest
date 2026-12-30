use eframe::egui::{self, Color32};

pub const PRIMARY: Color32 = Color32::from_rgb(0x63, 0x66, 0xf1);
pub const PRIMARY_DARK: Color32 = Color32::from_rgb(0x4f, 0x46, 0xe5);
pub const SECONDARY: Color32 = Color32::from_rgb(0x8b, 0x5c, 0xf6);
pub const SECONDARY_DARK: Color32 = Color32::from_rgb(0x7c, 0x3a, 0xed);

pub const SUCCESS: Color32 = Color32::from_rgb(0x10, 0xb9, 0x81);
pub const ERROR: Color32 = Color32::from_rgb(0xef, 0x44, 0x44);
pub const WARNING: Color32 = Color32::from_rgb(0xf5, 0x9e, 0x0b);
pub const INFO: Color32 = Color32::from_rgb(0x3b, 0x82, 0xf6);

const BORDER_ALPHA: u8 = 0x48;

pub fn background(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0x0b, 0x0b, 0x0d)
    } else {
        Color32::from_rgb(0xff, 0xf7, 0xf5)
    }
}

pub fn card(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0x16, 0x16, 0x1a)
    } else {
        Color32::from_rgb(0xff, 0xff, 0xff)
    }
}

pub fn input(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0x20, 0x20, 0x24)
    } else {
        Color32::from_rgb(0xff, 0xff, 0xff)
    }
}

pub fn text_primary(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0xec, 0xec, 0xf1)
    } else {
        Color32::from_rgb(0x1c, 0x1c, 0x22)
    }
}

pub fn text_muted(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0x9a, 0x9a, 0xa8)
    } else {
        Color32::from_rgb(0x5f, 0x63, 0x74)
    }
}

pub fn divider(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgba_unmultiplied(0x9a, 0x9a, 0xa8, 0x40)
    } else {
        Color32::from_rgba_unmultiplied(0x1c, 0x1c, 0x22, 0x28)
    }
}

pub fn border(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgba_unmultiplied(PRIMARY.r(), PRIMARY.g(), PRIMARY.b(), BORDER_ALPHA)
    } else {
        Color32::from_rgba_unmultiplied(PRIMARY.r(), PRIMARY.g(), PRIMARY.b(), 0x38)
    }
}

pub fn chip_bg(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgba_unmultiplied(PRIMARY.r(), PRIMARY.g(), PRIMARY.b(), 0x30)
    } else {
        Color32::from_rgba_unmultiplied(PRIMARY.r(), PRIMARY.g(), PRIMARY.b(), 0x18)
    }
}

pub fn success_or_error(is_error: bool) -> Color32 {
    if is_error {
        ERROR
    } else {
        SUCCESS
    }
}

/// Applies the app palette to the whole egui context.
pub fn apply(ctx: &egui::Context, dark: bool) {
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.panel_fill = background(dark);
    visuals.window_fill = card(dark);
    visuals.extreme_bg_color = input(dark);
    visuals.faint_bg_color = if dark {
        Color32::from_rgb(0x1e, 0x1e, 0x24)
    } else {
        Color32::from_rgb(0xf3, 0xf4, 0xf8)
    };
    visuals.override_text_color = Some(text_primary(dark));
    visuals.selection.bg_fill = PRIMARY;
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, Color32::WHITE);
    visuals.hyperlink_color = PRIMARY;
    visuals.window_stroke = egui::Stroke::new(1.0_f32, border(dark));
    visuals.window_rounding = egui::Rounding::same(14.0);
    visuals.menu_rounding = egui::Rounding::same(10.0);

    visuals.widgets.noninteractive.bg_fill = card(dark);
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, divider(dark));
    visuals.widgets.inactive.bg_fill = if dark {
        Color32::from_rgb(0x26, 0x26, 0x2c)
    } else {
        Color32::from_rgb(0xf1, 0xf1, 0xf6)
    };
    visuals.widgets.inactive.weak_bg_fill = visuals.widgets.inactive.bg_fill;
    visuals.widgets.hovered.bg_fill = if dark {
        Color32::from_rgb(0x32, 0x32, 0x3a)
    } else {
        Color32::from_rgb(0xe5, 0xe6, 0xef)
    };
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, PRIMARY);
    visuals.widgets.active.bg_fill = PRIMARY;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, PRIMARY_DARK);

    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 7.0);
        style.spacing.interact_size.y = 28.0;
    });
}

pub fn card_frame(dark: bool) -> egui::Frame {
    egui::Frame::none()
        .fill(card(dark))
        .stroke(egui::Stroke::new(1.0_f32, border(dark)))
        .rounding(egui::Rounding::same(16.0))
        .inner_margin(egui::Margin::same(18.0))
        .shadow(egui::epaint::Shadow {
            offset: egui::vec2(0.0, 10.0),
            blur: 26.0,
            spread: 0.0,
            color: Color32::from_black_alpha(if dark { 70 } else { 26 }),
        })
}
