use crate::{
    navigation::{self, Page},
    theme::Palette,
};
use eframe::egui::{self, Color32, Pos2, RichText, Stroke, Vec2};

fn artwork(ui: &mut egui::Ui, rect: egui::Rect, p: Palette, page: Page) {
    let painter = ui.painter().with_clip_rect(rect);
    let center = rect.center();
    let radius = 64.0_f32.min(rect.height() * 0.37);
    let tint = p.accent;
    for i in (1..=5).rev() {
        painter.circle_filled(
            center,
            radius * (1.0 + i as f32 * 0.23),
            Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), 12),
        );
    }
    painter.circle_stroke(center, radius * 1.20, Stroke::new(1.0_f32, p.accent));
    painter.circle_filled(center, radius, p.panel);
    painter.circle_stroke(center, radius, Stroke::new(1.5_f32, p.accent));
    // Draw the page symbol in the center using a clipped child UI painter.
    let _ = painter;
    navigation::icon(
        ui,
        egui::Rect::from_center_size(center, Vec2::splat(radius * 0.87)),
        page,
        p.accent_text,
    );
}

pub fn show(ui: &mut egui::Ui, page: Page, p: Palette) {
    let (title, card_title, card_desc) = match page {
        Page::Library => (
            "Your library",
            "Your library is empty",
            "Your game collection will appear here when library features become available.",
        ),
        Page::Downloads => (
            "Downloads",
            "No downloads yet",
            "Download tasks will appear here when download management becomes available.",
        ),
        Page::Activity => (
            "Activity",
            "No activity yet",
            "Your launcher history will appear here as activity becomes available.",
        ),
        _ => return,
    };

    ui.label(RichText::new(title).size(34.).strong().color(p.text));
    ui.add_space(28.);
    let width = ui.available_width().min(940.);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 310.), egui::Sense::hover());
    ui.painter().rect_filled(rect, 14, p.panel);
    ui.painter().rect_stroke(
        rect,
        14,
        Stroke::new(1.0_f32, p.border),
        egui::StrokeKind::Inside,
    );
    let art = egui::Rect::from_min_max(
        Pos2::new(rect.center().x, rect.top() + 1.),
        Pos2::new(rect.right() - 1., rect.bottom() - 1.),
    );
    artwork(ui, art, p, page);
    let text_rect = egui::Rect::from_min_max(
        rect.min + Vec2::new(25., 0.),
        Pos2::new(rect.center().x - 12., rect.bottom()),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(text_rect), |ui| {
        ui.add_space(91.);

        ui.label(RichText::new(card_title).size(23.).strong().color(p.text));
        ui.add_space(6.);
        ui.label(RichText::new(card_desc).size(15.).color(p.muted));
    });
}
