use std::sync::Arc;

use eframe::egui;

use crate::ui::colors::{DARK, LIGHT, Palette};

pub const FORM_WIDTH: f32 = 380.0;

pub struct Theme {
    pub corner_radius: f32,
    pub stroke: egui::Stroke,
}

pub fn app_theme(palette: &Palette) -> Theme {
    Theme {
        corner_radius: 20.0,
        stroke: egui::Stroke::new(1.0_f32, palette.stroke),
    }
}

/// Loads the bundled fonts. The CJK subset is optional so the common path stays
/// small and fast; it is added only when a CJK language is selected.
pub fn configure_fonts(ctx: &egui::Context, include_cjk: bool) {
    let mut fonts = egui::FontDefinitions::default();
    let font_name = "Lato".to_owned();

    fonts.font_data.insert(
        font_name.clone(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../../assets/fonts/Lato-Regular.ttf"
        ))),
    );

    let proportional = fonts
        .families
        .get_mut(&egui::FontFamily::Proportional)
        .expect("the default proportional family must exist");
    proportional.insert(0, font_name.clone());

    let monospace = fonts
        .families
        .get_mut(&egui::FontFamily::Monospace)
        .expect("the default monospace family must exist");
    monospace.insert(0, font_name);

    if include_cjk {
        let cjk_name = "OpenConnect CJK Subset".to_owned();
        fonts.font_data.insert(
            cjk_name.clone(),
            Arc::new(egui::FontData::from_static(include_bytes!(
                "../../assets/fonts/NotoSansCJK-Subset.otf"
            ))),
        );
        fonts
            .families
            .get_mut(&egui::FontFamily::Proportional)
            .expect("the default proportional family must exist")
            .push(cjk_name.clone());
        fonts
            .families
            .get_mut(&egui::FontFamily::Monospace)
            .expect("the default monospace family must exist")
            .push(cjk_name);
    }

    ctx.set_fonts(fonts);
}

pub fn configure_visuals(ctx: &egui::Context) {
    apply_theme(ctx, egui::Theme::Light, &LIGHT);
    apply_theme(ctx, egui::Theme::Dark, &DARK);
    ctx.set_theme(egui::ThemePreference::System);
}

fn apply_theme(ctx: &egui::Context, theme: egui::Theme, palette: &Palette) {
    let mut visuals = match theme {
        egui::Theme::Light => egui::Visuals::light(),
        egui::Theme::Dark => egui::Visuals::dark(),
    };

    visuals.panel_fill = palette.background;
    visuals.window_fill = palette.card;
    visuals.extreme_bg_color = palette.input;
    visuals.faint_bg_color = palette.input_hover;
    visuals.override_text_color = Some(palette.text_primary);
    visuals.selection.bg_fill = palette.focus;
    visuals.selection.stroke.color = palette.on_accent;
    visuals.window_stroke = egui::Stroke::new(1.0_f32, palette.stroke);

    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = palette.input;
    widgets.noninteractive.fg_stroke.color = palette.text_secondary;
    widgets.noninteractive.bg_stroke.color = palette.input_border;
    widgets.inactive.bg_fill = palette.input;
    widgets.inactive.fg_stroke.color = palette.text_primary;
    widgets.inactive.bg_stroke.color = palette.input_border;
    widgets.inactive.weak_bg_fill = palette.disabled;
    widgets.hovered.bg_fill = palette.input_hover;
    widgets.hovered.fg_stroke.color = palette.text_primary;
    widgets.hovered.bg_stroke.color = palette.focus;
    widgets.active.bg_fill = palette.input_active;
    widgets.active.fg_stroke.color = palette.text_primary;
    widgets.active.bg_stroke.color = palette.focus;
    widgets.hovered.expansion = 1.0;
    widgets.active.expansion = 1.0;
    widgets.open.expansion = 1.0;

    ctx.style_mut_of(theme, |style| {
        style.visuals = visuals;
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 7.0);
        style.spacing.interact_size.y = 30.0;
        style.spacing.combo_height = 320.0;
        style.text_styles.insert(
            egui::TextStyle::Button,
            egui::FontId::new(15.0, egui::FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Heading,
            egui::FontId::new(26.0, egui::FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Body,
            egui::FontId::new(15.0, egui::FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Small,
            egui::FontId::new(12.0, egui::FontFamily::Proportional),
        );
    });
}
