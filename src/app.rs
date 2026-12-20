use crate::{
    navigation::{self, Page},
    pages,
    settings::Settings,
    theme,
};
use eframe::egui::{self, RichText};

pub struct Launcher {
    settings: Settings,
    discovery: crate::discovery::controller::Controller,
    library_view: crate::pages::library::LibraryView,
    handoff: crate::steam_handoff::Handoff,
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
            Page::ALL
                .get(settings.last_page)
                .copied()
                .unwrap_or(Page::Library)
        } else {
            Page::Library
        };
        theme::apply(&cc.egui_ctx, settings.theme, settings.animations);
        Self {
            settings,
            discovery: crate::discovery::controller::Controller::new(&cc.egui_ctx),
            library_view: crate::pages::library::LibraryView::load(),
            handoff: Default::default(),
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
        self.discovery.poll();
        self.handoff.poll(ctx);
        self.library_view.running = self.handoff.running().cloned().collect();
        if ctx.input(|i| i.viewport().close_requested())
            && self.settings.confirm_exit
            && !self.closing
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.confirm_close = true;
        }
        if self.applied.as_ref().map(|s| (s.theme, s.animations))
            != Some((self.settings.theme, self.settings.animations))
        {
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
                        ui.add_space(8.);
                        match self.page {
                            Page::Library => {
                                if pages::library::show(
                                    ui,
                                    &self.discovery.library,
                                    self.discovery.scanning(),
                                    &self.discovery.status,
                                    p,
                                    &mut self.library_view,
                                ) {
                                    self.discovery.start(ctx);
                                }
                                if std::mem::take(&mut self.library_view.custom_submit) {
                                    match self.discovery.add_custom(
                                        &self.library_view.custom_name,
                                        &self.library_view.custom_path,
                                        &self.library_view.custom_args,
                                        self.library_view.custom_cover.path.as_deref(),
                                    ) {
                                        Ok(()) => {
                                            self.library_view.custom_open = false;
                                            self.library_view.custom_name.clear();
                                            self.library_view.custom_path.clear();
                                            self.library_view.custom_args.clear();
                                            self.library_view.custom_cover.clear();
                                            self.library_view.custom_error = None;
                                        }
                                        Err(e) => self.library_view.custom_error = Some(e),
                                    }
                                }
                                if let Some(id) = self.library_view.pending.take() {
                                    let mut effective = self.discovery.library.clone();
                                    self.library_view.overrides.apply(&mut effective);
                                    let request = crate::platforms::request_for(&effective, &id);
                                    self.handoff.start(id, request, ctx);
                                }
                                if let Some(message) = &self.handoff.message {
                                    ui.label(RichText::new(message).color(p.muted));
                                }
                            }
                            Page::Downloads | Page::Activity => {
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
        if let Some(id) = self.library_view.quit_confirm.clone() {
            let modal = egui::Modal::new(egui::Id::new("quit-game-confirm")).show(ctx, |ui| {
                ui.heading("Quit game?");
                ui.label("This forcibly closes the directly launched game. Unsaved progress may be lost.");
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() { self.library_view.quit_confirm = None; }
                    if ui.button("Quit game").clicked() {
                        self.handoff.quit(&id);
                        self.library_view.quit_confirm = None;
                    }
                });
            });
            if modal.should_close() {
                self.library_view.quit_confirm = None;
            }
        }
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
