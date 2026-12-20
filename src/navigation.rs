use eframe::egui::{self, Color32, Pos2, Shape, Stroke, Vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Library,
    Downloads,
    Activity,
    Settings,
    About,
}

impl Page {
    pub const ALL: [Self; 5] = [
        Self::Library,
        Self::Downloads,
        Self::Activity,
        Self::Settings,
        Self::About,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Library => "Library",
            Self::Downloads => "Downloads",
            Self::Activity => "Activity",
            Self::Settings => "Settings",
            Self::About => "About",
        }
    }
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|p| *p == self).unwrap_or(0)
    }
}

pub fn icon(ui: &mut egui::Ui, rect: egui::Rect, page: Page, color: Color32) {
    let p = ui.painter();
    let c = rect.center();
    let s = rect.width() / 24.0;
    let pos = |x: f32, y: f32| Pos2::new(c.x + (x - 12.0) * s, c.y + (y - 12.0) * s);
    let stroke = Stroke::new(1.65 * s, color);
    let line = |a: (f32, f32), b: (f32, f32)| {
        p.line_segment([pos(a.0, a.1), pos(b.0, b.1)], stroke);
    };
    match page {
        Page::Library => {
            for x in [4.0, 13.0] {
                for y in [4.0, 13.0] {
                    p.rect_stroke(
                        egui::Rect::from_min_max(pos(x, y), pos(x + 7.0, y + 7.0)),
                        1.5 * s,
                        stroke,
                        egui::StrokeKind::Inside,
                    );
                }
            }
        }
        Page::Downloads => {
            line((12., 3.), (12., 15.));
            line((7., 10.), (12., 15.));
            line((12., 15.), (17., 10.));
            line((4., 17.), (4., 20.));
            line((4., 20.), (20., 20.));
            line((20., 20.), (20., 17.));
        }
        Page::Activity => {
            let pts = vec![
                pos(2., 13.),
                pos(7., 13.),
                pos(10., 5.),
                pos(14., 19.),
                pos(17., 11.),
                pos(22., 11.),
            ];
            p.add(Shape::line(pts, stroke));
        }
        Page::Settings => {
            p.circle_stroke(c, 6.0 * s, stroke);
            p.circle_stroke(c, 2.3 * s, stroke);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.;
                line(
                    (12. + 6. * a.cos(), 12. + 6. * a.sin()),
                    (12. + 9. * a.cos(), 12. + 9. * a.sin()),
                );
            }
        }
        Page::About => {
            p.circle_stroke(c, 9.0 * s, stroke);
            line((12., 11.), (12., 17.));
            p.circle_filled(pos(12., 7.5), 1.1 * s, color);
        }
    }
}

pub fn sidebar(
    ui: &mut egui::Ui,
    current: &mut Page,
    palette: &crate::theme::Palette,
    compact: bool,
) {
    ui.add_space(25.0);
    ui.horizontal(|ui| {
        ui.add_space(18.0);
        let (r, _) = ui.allocate_exact_size(Vec2::splat(38.), egui::Sense::hover());
        ui.painter().rect_filled(r, 11, palette.accent);
        icon(ui, r.shrink(9.), Page::Library, Color32::WHITE);
        ui.add_space(8.);
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new("AIO GL")
                    .size(21.)
                    .strong()
                    .color(palette.text),
            );
            ui.label(
                egui::RichText::new("GAME LAUNCHER")
                    .size(9.)
                    .strong()
                    .color(palette.muted),
            );
        });
    });
    ui.add_space(39.);
    ui.add_space(12.);
    for page in Page::ALL {
        if page == Page::Settings {
            let row_height = if compact { 39. } else { 47. };
            let footer_height = row_height * 2. + 42.;
            ui.add_space((ui.max_rect().bottom() - ui.cursor().top() - footer_height).max(8.));
            ui.separator();
            ui.add_space(4.);
        }
        let h = if compact { 36. } else { 44. };
        let (r, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), h), egui::Sense::click());
        let active = *current == page;
        if active || response.hovered() {
            ui.painter().rect_filled(
                r.shrink2(Vec2::new(5., 2.)),
                8,
                if active {
                    palette.selected
                } else {
                    palette.hover
                },
            );
        }
        if active {
            ui.painter().rect_filled(
                egui::Rect::from_min_size(
                    Pos2::new(r.left() + 5., r.center().y - 10.),
                    Vec2::new(3., 20.),
                ),
                2,
                palette.accent,
            );
        }
        let ir =
            egui::Rect::from_center_size(Pos2::new(r.left() + 27., r.center().y), Vec2::splat(22.));
        let color = if active {
            palette.accent_text
        } else {
            palette.muted
        };
        icon(ui, ir, page, color);
        ui.painter().text(
            Pos2::new(r.left() + 47., r.center().y),
            egui::Align2::LEFT_CENTER,
            page.label(),
            egui::FontId::proportional(15.),
            if active { palette.text } else { palette.muted },
        );
        if response.clicked() {
            *current = page;
        }
        ui.add_space(3.);
        if page == Page::About {
            ui.add_space(4.);
            ui.label(
                egui::RichText::new(concat!("   v", env!("CARGO_PKG_VERSION")))
                    .size(12.)
                    .color(palette.muted),
            );
        }
    }
}
