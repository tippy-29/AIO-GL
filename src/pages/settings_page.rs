use crate::{
    settings::{Settings, Theme},
    theme::Palette,
};
use eframe::egui::{self, RichText};

fn heading(ui: &mut egui::Ui, p: Palette, title: &str, subtitle: &str) {
    ui.label(RichText::new(title).size(34.).strong().color(p.text));
    ui.add_space(4.);
    ui.label(RichText::new(subtitle).size(16.).color(p.muted));
    ui.add_space(24.);
}

fn section(ui: &mut egui::Ui, p: Palette, title: &str, contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(p.panel)
        .stroke(egui::Stroke::new(1.0_f32, p.border))
        .corner_radius(12)
        .inner_margin(18)
        .show(ui, |ui| {
            ui.label(RichText::new(title).size(18.).strong().color(p.text));
            ui.add_space(7.);
            contents(ui);
        });
    ui.add_space(12.);
}

pub fn show(ui: &mut egui::Ui, s: &mut Settings, p: Palette) {
    heading(ui, p, "Settings", "Preferences for this device.");
    section(ui, p, "Appearance", |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Theme").color(p.muted));
            ui.add_space(8.);
            if ui
                .selectable_label(s.theme == Theme::Dark, RichText::new("Dark").color(p.text))
                .clicked()
            {
                s.theme = Theme::Dark;
            }
            if ui
                .selectable_label(
                    s.theme == Theme::Light,
                    RichText::new("Light").color(p.text),
                )
                .clicked()
            {
                s.theme = Theme::Light;
            }
        });
        ui.checkbox(
            &mut s.compact,
            RichText::new("Compact navigation").color(p.text),
        );
        ui.checkbox(
            &mut s.animations,
            RichText::new("Interface animations").color(p.text),
        );
    });
    section(ui, p, "Startup", |ui| {
        ui.checkbox(
            &mut s.remember_page,
            RichText::new("Remember the last open page").color(p.text),
        );
        ui.label(
            RichText::new("When disabled, AIO GL opens to Library.")
                .size(13.)
                .color(p.muted),
        );
    });
    section(ui, p, "Application behavior", |ui| {
        ui.checkbox(
            &mut s.confirm_exit,
            RichText::new("Confirm before closing AIO GL").color(p.text),
        );
        ui.label(
            RichText::new("Preferences are saved automatically on this device.")
                .size(14.)
                .color(p.muted),
        );
    });
}
