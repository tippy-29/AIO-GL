use eframe::egui::{self, Color32};

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub side: Color32,
    pub panel: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub selected: Color32,
    pub hover: Color32,
}

pub fn palette(theme: crate::settings::Theme) -> Palette {
    let rgb = Color32::from_rgb;
    match theme {
        crate::settings::Theme::Dark => Palette {
            bg: rgb(19, 22, 30),
            side: rgb(24, 28, 38),
            panel: rgb(27, 32, 43),
            border: rgb(46, 53, 69),
            text: rgb(235, 238, 247),
            muted: rgb(151, 161, 182),
            accent: rgb(105, 91, 226),
            accent_text: rgb(174, 164, 255),
            selected: rgb(48, 43, 79),
            hover: rgb(35, 41, 55),
        },
        crate::settings::Theme::Light => Palette {
            bg: rgb(244, 246, 251),
            side: rgb(235, 238, 246),
            panel: rgb(255, 255, 255),
            border: rgb(171, 180, 199),
            text: rgb(32, 37, 53),
            muted: rgb(73, 83, 104),
            accent: rgb(91, 73, 205),
            accent_text: rgb(77, 57, 180),
            selected: rgb(211, 203, 248),
            hover: rgb(223, 228, 239),
        },
    }
}

pub fn apply(ctx: &egui::Context, theme: crate::settings::Theme, animations: bool) {
    let p = palette(theme);
    let mut v = match theme {
        crate::settings::Theme::Dark => egui::Visuals::dark(),
        crate::settings::Theme::Light => egui::Visuals::light(),
    };
    v.panel_fill = p.bg;
    v.window_fill = p.panel;
    v.override_text_color = None;
    v.selection.bg_fill = p.selected;
    v.selection.stroke = egui::Stroke::new(1.0_f32, p.accent_text);
    v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    v.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    v.widgets.active.fg_stroke = egui::Stroke::new(
        1.0_f32,
        if theme == crate::settings::Theme::Light {
            Color32::WHITE
        } else {
            p.text
        },
    );
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, p.border);
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, p.accent);
    v.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, p.accent);
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, p.border);

    for widget in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
    ] {
        widget.corner_radius = egui::CornerRadius::same(8);
    }
    v.widgets.active.bg_fill = p.accent;
    v.widgets.hovered.bg_fill = p.hover;
    v.widgets.inactive.bg_fill = p.panel;
    let mut style = (*ctx.style()).clone();
    style.visuals = v;
    style.spacing.item_spacing = egui::vec2(10., 10.);
    style.spacing.button_padding = egui::vec2(12., 7.);
    style.animation_time = if animations { 0.16 } else { 0.0 };
    ctx.set_style(style);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Theme;

    fn luminance(c: Color32) -> f32 {
        let linear = |v: u8| {
            let s = v as f32 / 255.0;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
    }

    #[test]
    fn text_contrast_on_surfaces() {
        for theme in [Theme::Light, Theme::Dark] {
            let p = palette(theme);
            for background in [p.bg, p.side, p.panel, p.hover, p.selected] {
                for foreground in [p.text, p.muted, p.accent_text] {
                    let a = luminance(background);
                    let b = luminance(foreground);
                    assert!((a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.5);
                }
            }
        }
    }
}
