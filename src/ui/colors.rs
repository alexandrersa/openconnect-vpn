use eframe::egui::Color32;

/// Colors used by the custom widgets. Keeping both palettes in one place makes
/// light and dark mode symmetrical and avoids scattered colour decisions.
#[derive(Clone, Copy)]
pub struct Palette {
    pub background: Color32,
    pub card: Color32,
    pub stroke: Color32,
    pub input: Color32,
    pub input_hover: Color32,
    pub input_active: Color32,
    pub input_border: Color32,
    pub focus: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub success: Color32,
    pub danger: Color32,
    pub warning: Color32,
    pub disabled: Color32,
    pub on_accent: Color32,
    pub shadow: Color32,
    pub background_overlay: Color32,
}

pub const LIGHT: Palette = Palette {
    background: Color32::from_rgb(238, 242, 239),
    card: Color32::from_rgb(248, 251, 249),
    stroke: Color32::from_rgb(201, 214, 206),
    input: Color32::from_rgb(255, 255, 255),
    input_hover: Color32::from_rgb(250, 253, 251),
    input_active: Color32::from_rgb(242, 249, 245),
    input_border: Color32::from_rgb(211, 224, 216),
    focus: Color32::from_rgb(109, 168, 131),
    text_primary: Color32::from_rgb(25, 53, 37),
    text_secondary: Color32::from_rgb(76, 91, 82),
    success: Color32::from_rgb(14, 122, 68),
    danger: Color32::from_rgb(176, 41, 41),
    warning: Color32::from_rgb(217, 119, 6),
    disabled: Color32::from_rgb(208, 216, 211),
    on_accent: Color32::from_rgb(255, 255, 255),
    shadow: Color32::from_rgba_premultiplied(18, 32, 24, 66),
    background_overlay: Color32::TRANSPARENT,
};

pub const DARK: Palette = Palette {
    background: Color32::from_rgb(13, 22, 17),
    card: Color32::from_rgb(21, 36, 28),
    stroke: Color32::from_rgb(42, 64, 52),
    input: Color32::from_rgb(27, 44, 35),
    input_hover: Color32::from_rgb(33, 53, 42),
    input_active: Color32::from_rgb(38, 64, 47),
    input_border: Color32::from_rgb(51, 80, 63),
    focus: Color32::from_rgb(79, 175, 122),
    text_primary: Color32::from_rgb(232, 241, 236),
    text_secondary: Color32::from_rgb(167, 188, 175),
    success: Color32::from_rgb(79, 175, 122),
    danger: Color32::from_rgb(224, 108, 108),
    warning: Color32::from_rgb(224, 169, 79),
    disabled: Color32::from_rgb(42, 58, 49),
    on_accent: Color32::from_rgb(255, 255, 255),
    shadow: Color32::from_rgba_premultiplied(0, 0, 0, 120),
    background_overlay: Color32::from_rgba_premultiplied(5, 10, 8, 170),
};

pub fn palette_for(dark: bool) -> &'static Palette {
    if dark { &DARK } else { &LIGHT }
}
