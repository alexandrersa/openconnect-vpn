use eframe::egui;

use crate::{domain::ConnectionState, ui::colors::Palette};

pub fn section_label(ui: &mut egui::Ui, palette: &Palette, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .size(12.0)
            .strong()
            .color(palette.text_secondary),
    );
}

pub fn field_error(ui: &mut egui::Ui, palette: &Palette, text: &str) {
    ui.add_space(2.0);
    ui.label(egui::RichText::new(text).size(11.5).color(palette.danger));
}

pub fn primary_button(
    ui: &mut egui::Ui,
    enabled: bool,
    width: f32,
    text: egui::RichText,
    fill: egui::Color32,
) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| {
        ui.add_sized(
            egui::vec2(width, 44.0),
            egui::Button::new(text).fill(fill).corner_radius(22.0),
        )
    })
    .inner
}

pub fn draw_status(
    ui: &mut egui::Ui,
    palette: &Palette,
    label: &str,
    state: ConnectionState,
    detail: &str,
    busy: bool,
    width: f32,
) {
    egui::Frame::new()
        .fill(palette.input)
        .stroke(egui::Stroke::new(1.0_f32, palette.input_border))
        .corner_radius(12.0)
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width((width - 24.0).max(0.0));

            ui.horizontal(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                ui.painter()
                    .circle_filled(rect.center(), 6.0, status_color(palette, state));
                ui.label(
                    egui::RichText::new(label)
                        .strong()
                        .color(palette.text_primary),
                );
                if busy {
                    ui.spinner();
                }
            });

            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(detail)
                    .size(12.0)
                    .color(palette.text_secondary),
            );
        });
}

fn status_color(palette: &Palette, state: ConnectionState) -> egui::Color32 {
    match state {
        ConnectionState::Connected => palette.success,
        ConnectionState::Connecting | ConnectionState::Disconnecting => palette.warning,
        ConnectionState::Error => palette.danger,
        ConnectionState::Disconnected => palette.text_secondary,
    }
}
