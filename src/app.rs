use crate::{
    navigation::{self, Page},
    pages,
    settings::Settings,
    theme,
};
use eframe::egui::{self, RichText};

pub struct Launcher {
    settings: Settings,
    page: Page,
    applied: Option<Settings>,
    confirm_close: bool,
    closing: bool,
    save_error: Option<String>,
}

impl Launcher {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings = Settings::load();
        let page = if settings.remember_page {
            Page::ALL[settings.last_page.min(4)]
        } else {
            Page::Library
        };
        theme::apply(&cc.egui_ctx, settings.theme, settings.animations);
        Self {
            settings,
            page,
            applied: None,
            confirm_close: false,
            closing: false,
            save_error: None,
        }
    }
}

impl eframe::App for Launcher {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested())
            && self.settings.confirm_exit
            && !self.closing
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.confirm_close = true;
        }
        if self.applied.as_ref() != Some(&self.settings) {
            theme::apply(ctx, self.settings.theme, self.settings.animations);
        }
        let p = theme::palette(self.settings.theme);
        egui::SidePanel::left("navigation")
            .exact_width(215.)
            .frame(
                egui::Frame::new()
                    .fill(p.side)
                    .inner_margin(egui::Margin::symmetric(9, 0)),
            )
            .show(ctx, |ui| {
                navigation::sidebar(ui, &mut self.page, &p, self.settings.compact);
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(18.);
                    ui.label(
                        RichText::new("   v0.1.0  ·  Phase 0")
                            .size(12.)
                            .color(p.muted),
                    );
                    ui.separator();
                });
            });
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(p.bg)
                    .inner_margin(egui::Margin::symmetric(34, 24)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("AIO GL").size(12.).strong().color(p.muted));
                            ui.label(RichText::new("/").color(p.muted));
                            ui.label(RichText::new(self.page.label()).size(12.).color(p.text));
                        });
                        ui.add_space(9.);
                        ui.separator();
                        ui.add_space(23.);
                        match self.page {
                            Page::Library | Page::Downloads | Page::Activity => {
                                pages::empty::show(ui, self.page, p)
                            }
                            Page::Settings => pages::settings_page::show(ui, &mut self.settings, p),
                            Page::About => pages::about::show(ui, p),
                        }
                        if let Some(err) = &self.save_error {
                            ui.label(
                                RichText::new(format!("Could not save preferences: {err}"))
                                    .color(egui::Color32::LIGHT_RED),
                            );
                        }
                    });
            });
        if self.confirm_close {
            egui::Window::new("Close AIO GL?")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label("Your preferences will be saved.");
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            self.confirm_close = false;
                        }
                        if ui.button("Close").clicked() {
                            self.closing = true;
                            self.confirm_close = false;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                });
        }
        self.settings.last_page = self.page.index();
        if self.applied.as_ref() != Some(&self.settings) {
            self.save_error = self.settings.save().err().map(|e| e.to_string());
            self.applied = Some(self.settings.clone());
        }
    }
}
