use eframe::egui::{self, Color32};

/// YouTube-inspired accent red used for primary actions and active navigation.
pub const PRIMARY: Color32 = Color32::from_rgb(0xff, 0x00, 0x33);
pub const PRIMARY_DARK: Color32 = Color32::from_rgb(0xcc, 0x00, 0x29);
pub const SECONDARY: Color32 = Color32::from_rgb(0xff, 0x4d, 0x6d);

pub const SUCCESS: Color32 = Color32::from_rgb(0x2b, 0xc9, 0x7c);
pub const ERROR: Color32 = Color32::from_rgb(0xff, 0x4e, 0x4e);
pub const WARNING: Color32 = Color32::from_rgb(0xff, 0xb3, 0x2c);
pub const INFO: Color32 = Color32::from_rgb(0x62, 0xae, 0xff);

pub fn background(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0x0f, 0x0f, 0x0f)
    } else {
        Color32::from_rgb(0xf9, 0xf9, 0xf9)
    }
}

pub fn card(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0x1b, 0x1b, 0x1b)
    } else {
        Color32::from_rgb(0xff, 0xff, 0xff)
    }
}

pub fn input(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0x12, 0x12, 0x12)
    } else {
        Color32::from_rgb(0xf2, 0xf2, 0xf2)
    }
}

/// Raised neutral surface used by chips, inactive controls and placeholder art.
pub fn surface(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0x27, 0x27, 0x27)
    } else {
        Color32::from_rgb(0xf1, 0xf1, 0xf1)
    }
}

pub fn hover(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0x33, 0x33, 0x33)
    } else {
        Color32::from_rgb(0xe5, 0xe5, 0xe5)
    }
}

pub fn text_primary(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0xf1, 0xf1, 0xf1)
    } else {
        Color32::from_rgb(0x0f, 0x0f, 0x0f)
    }
}

pub fn text_muted(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0xaa, 0xaa, 0xaa)
    } else {
        Color32::from_rgb(0x60, 0x60, 0x60)
    }
}

pub fn divider(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 0x1c)
    } else {
        Color32::from_rgba_unmultiplied(0x0f, 0x0f, 0x0f, 0x20)
    }
}

pub fn border(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 0x1a)
    } else {
        Color32::from_rgba_unmultiplied(0x0f, 0x0f, 0x0f, 0x1c)
    }
}

pub fn chip_bg(dark: bool) -> Color32 {
    surface(dark)
}

/// Translucent red used for selected navigation and accent surfaces.
pub fn accent_soft(dark: bool) -> Color32 {
    Color32::from_rgba_unmultiplied(
        PRIMARY.r(),
        PRIMARY.g(),
        PRIMARY.b(),
        if dark { 0x36 } else { 0x1c },
    )
}

pub fn on_accent() -> Color32 {
    Color32::WHITE
}

pub fn success_or_error(is_error: bool) -> Color32 {
    if is_error {
        ERROR
    } else {
        SUCCESS
    }
}

/// Installs the bundled Inter typeface as the primary proportional font.
///
/// `FontPriority::Highest` keeps Inter ahead of egui's built-in fonts and the native system-font
/// provider, while those remain as fallbacks for scripts Inter does not cover (e.g. Bengali).
/// The static Inter 400 Regular TTF is SIL OFL 1.1; see `assets/Inter-OFL.txt`.
pub fn install_fonts(ctx: &egui::Context) {
    ctx.add_font(egui::FontInsert::new(
        "Inter",
        egui::FontData::from_static(include_bytes!("../assets/Inter-Regular.ttf")),
        vec![egui::InsertFontFamily {
            family: egui::FontFamily::Proportional,
            priority: egui::FontPriority::Highest,
        }],
    ));
}

/// Applies the app palette to the whole egui context.
pub fn apply(ctx: &egui::Context, dark: bool) {
    let theme = if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    let mut style = (*ctx.style_of(theme)).clone();

    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.panel_fill = background(dark);
    visuals.window_fill = card(dark);
    visuals.extreme_bg_color = input(dark);
    visuals.faint_bg_color = surface(dark);
    visuals.override_text_color = Some(text_primary(dark));
    visuals.selection.bg_fill = accent_soft(dark);
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, SECONDARY);
    visuals.hyperlink_color = PRIMARY;
    visuals.window_stroke = egui::Stroke::new(1.0_f32, border(dark));
    visuals.window_corner_radius = egui::CornerRadius::same(12);
    visuals.menu_corner_radius = egui::CornerRadius::same(10);

    visuals.widgets.noninteractive.bg_fill = card(dark);
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, divider(dark));
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, text_muted(dark));
    visuals.widgets.inactive.bg_fill = surface(dark);
    visuals.widgets.inactive.weak_bg_fill = surface(dark);
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, border(dark));
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, text_primary(dark));
    visuals.widgets.hovered.bg_fill = hover(dark);
    visuals.widgets.hovered.weak_bg_fill = hover(dark);
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, PRIMARY);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, text_primary(dark));
    visuals.widgets.active.bg_fill = PRIMARY;
    visuals.widgets.active.weak_bg_fill = PRIMARY;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, PRIMARY_DARK);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, on_accent());

    style.visuals = visuals;
    style.text_styles = [
        (
            egui::TextStyle::Heading,
            egui::FontId::new(22.0, egui::FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Body,
            egui::FontId::new(13.5, egui::FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Button,
            egui::FontId::new(13.0, egui::FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Small,
            egui::FontId::new(11.5, egui::FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Monospace,
            egui::FontId::new(12.0, egui::FontFamily::Monospace),
        ),
    ]
    .into();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(14.0, 8.0);
    style.spacing.interact_size.y = 30.0;

    ctx.set_theme(theme);
    ctx.set_style_of(theme, style);
}

pub fn card_frame(dark: bool) -> egui::Frame {
    egui::Frame::NONE
        .fill(card(dark))
        .stroke(egui::Stroke::new(1.0_f32, border(dark)))
        .corner_radius(egui::CornerRadius::same(12))
        .inner_margin(egui::Margin::same(18))
        .shadow(egui::epaint::Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(if dark { 60 } else { 18 }),
        })
}
