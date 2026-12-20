use crate::theme::Palette;
use eframe::egui::{self, RichText};
pub fn show(ui: &mut egui::Ui, p: Palette) {
    ui.label(
        RichText::new("PROJECT")
            .size(11.)
            .strong()
            .color(p.accent_text),
    );
    ui.add_space(7.);
    ui.label(RichText::new("About").size(34.).strong().color(p.text));
    ui.add_space(24.);
    egui::Frame::new().fill(p.panel).stroke(egui::Stroke::new(1.0_f32,p.border))
        .corner_radius(12).inner_margin(22).show(ui,|ui| {
            ui.label(RichText::new("AIO GL").size(25.).strong().color(p.text));
            ui.label(RichText::new(concat!("Version ",env!("CARGO_PKG_VERSION"))).size(13.).color(p.accent_text));
            ui.add_space(10.);
            ui.label(RichText::new("All In One Game Launcher is a lightweight native desktop interface for a future unified game library.").color(p.muted));
            ui.add_space(12.);
            ui.separator();
            ui.label(RichText::new("Built with Rust, egui and eframe · Cargo").color(p.muted));
        });
}
