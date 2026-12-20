use crate::{
    discovery::{model::*, reconcile::Library},
    theme::Palette,
};
use eframe::egui::{self, RichText};

fn status_label(status: InstallationStatus) -> &'static str {
    match status {
        InstallationStatus::Installed => "Installed",
        InstallationStatus::Incomplete => "Incomplete",
        InstallationStatus::Unavailable => "Unavailable",
        InstallationStatus::Uninstalled => "Uninstalled",
        InstallationStatus::Unknown => "Unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn statuses_are_distinct() {
        assert_ne!(
            status_label(InstallationStatus::Installed),
            status_label(InstallationStatus::Unavailable)
        );
        assert_ne!(
            status_label(InstallationStatus::Incomplete),
            status_label(InstallationStatus::Installed)
        );
    }
}

#[cfg(test)]
mod rendering_tests {
    use super::*;
    use crate::settings::Theme;

    #[test]
    fn empty_and_populated_library_render() {
        let ctx = egui::Context::default();
        let mut library = Library::default();
        let palette = crate::theme::palette(Theme::Dark);
        let render = |library: &Library| {
            let output = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    show(
                        ui,
                        library,
                        false,
                        "Scan complete",
                        palette,
                        &mut LibraryView::default(),
                    );
                });
            });
            output
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert!(render(&library)
            .iter()
            .any(|s| s == "Your library is empty"));
        library.add_manual(crate::discovery::detector::Observation {
            key: SourceKey {
                source: SourceKind::Manual,
                scope: "manual".into(),
                external_id: "1".into(),
            },
            title: "Example game".into(),
            path: Some("example".into()),
            status: InstallationStatus::Installed,
            readiness: LaunchReadiness::Unknown,
            targets: vec![],
            related: None,
        });
        let text = render(&library);
        assert!(text.iter().any(|s| s == "Example game"));
        assert!(!text.iter().any(|s| s == "Your library is empty"));
    }
}

#[derive(Default)]
pub struct LibraryView {
    pub categories: crate::categories::Categories,
    pub search: String,
    pub override_error: Option<String>,
    pub pending: Option<GameId>,
    pub running: std::collections::BTreeSet<GameId>,
    pub quit_confirm: Option<GameId>,
    pub custom_open: bool,
    pub custom_name: String,
    pub custom_path: String,
    pub custom_args: String,
    pub custom_cover: super::cover_picker::CoverPicker,
    pub custom_submit: bool,
    pub custom_error: Option<String>,
    pub filter: Option<u64>,
    pub descending: bool,
    pub manage: bool,
    pub name: String,
    pub rename: Option<u64>,
    pub details: Option<crate::discovery::model::GameId>,
    pub editor: Option<super::details::Editor>,
    pub overrides: crate::overrides::Overrides,
    pub error: Option<String>,
    pub artwork: super::artwork::Artwork,
    pub steam_tools: std::collections::HashSet<String>,
}

impl LibraryView {
    pub fn load() -> Self {
        let (overrides, override_error) = match crate::overrides::Overrides::load() {
            Ok(value) => (value, None),
            Err(e) => (
                Default::default(),
                Some(format!("Game edits could not be loaded: {e}")),
            ),
        };
        let steam_tools = crate::discovery::steam_types::installed_tools();
        match crate::categories::Categories::load() {
            Ok(categories) => Self {
                categories,
                overrides,
                steam_tools: steam_tools.clone(),
                override_error: override_error.clone(),
                ..Default::default()
            },
            Err(e) => Self {
                steam_tools: steam_tools.clone(),
                override_error: override_error.clone(),
                overrides,
                error: Some(format!("Categories could not be loaded: {e}")),
                ..Default::default()
            },
        }
    }
    pub fn save(&mut self) {
        if self
            .error
            .as_ref()
            .is_some_and(|e| e.starts_with("Categories could not be loaded"))
        {
            return;
        }
        self.error = self.categories.save().err();
    }
}

pub fn show(
    ui: &mut egui::Ui,
    library: &Library,
    scanning: bool,
    message: &str,
    p: Palette,
    view: &mut LibraryView,
) -> bool {
    let original_library = library;
    let effective;
    let library = if view.overrides.0.is_empty() {
        library
    } else {
        effective = {
            let mut lib = library.clone();
            view.overrides.apply(&mut lib);
            for game in lib.games.values_mut() {
                *game = view.overrides.game(game);
            }
            lib
        };
        &effective
    };
    ui.label(
        RichText::new("Your library")
            .size(34.)
            .strong()
            .color(p.text),
    );
    ui.add_space(12.);
    let mut rescan = false;
    let mut changed = false;
    egui::Frame::new()
        .fill(p.panel)
        .stroke(egui::Stroke::new(1.0_f32, p.border))
        .corner_radius(12)
        .inner_margin(10)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing = egui::vec2(8., 8.);
            ui.spacing_mut().interact_size.y = 36.;
            ui.spacing_mut().button_padding = egui::vec2(12., 8.);
            ui.visuals_mut().widgets.inactive.bg_fill = p.bg;
            let search_width = (ui.available_width() * 0.45).clamp(120., 230.);
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut view.search)
                        .hint_text("Search games")
                        .desired_width(search_width)
                        .min_size(egui::vec2(search_width, 36.))
                        .margin(egui::Margin::symmetric(10, 6)),
                );
                let label = view
                    .filter
                    .and_then(|id| view.categories.names.get(&id))
                    .map(String::as_str)
                    .unwrap_or("All games");
                egui::ComboBox::from_id_salt("category-filter")
                    .width(132.)
                    .truncate()
                    .selected_text(label)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut view.filter, None, "All games");
                        for (id, name) in &view.categories.names {
                            ui.selectable_value(&mut view.filter, Some(*id), name);
                        }
                    });
                egui::ComboBox::from_id_salt("sort")
                    .width(86.)
                    .selected_text(if view.descending { "Z–A" } else { "A–Z" })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut view.descending, false, "A–Z");
                        ui.selectable_value(&mut view.descending, true, "Z–A");
                    });
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Add game")
                                .strong()
                                .color(egui::Color32::WHITE),
                        )
                        .fill(p.accent)
                        .min_size(egui::vec2(94., 36.)),
                    )
                    .clicked()
                {
                    view.custom_open = true;
                }
                if ui
                    .add_enabled(
                        !scanning,
                        egui::Button::new("Rescan").min_size(egui::vec2(76., 36.)),
                    )
                    .clicked()
                {
                    rescan = true;
                }
            });
        });
    ui.add_space(6.);
    ui.label(RichText::new(message).size(12.).color(p.muted));
    if let Some(error) = &view.override_error {
        ui.label(RichText::new(error).color(p.text));
    }
    if let Some(error) = &view.error {
        ui.label(RichText::new(error).color(p.text));
    }
    let mut games: Vec<_> = library
        .games
        .values()
        .filter(|g| {
            let records: Vec<_> = library
                .records
                .values()
                .filter(|r| r.game_id == g.id)
                .collect();
            let steam_only =
                !records.is_empty() && records.iter().all(|r| r.key.source == SourceKind::Steam);
            let tool = steam_only
                && library
                    .installations
                    .values()
                    .filter(|i| i.game_id == g.id)
                    .flat_map(|i| &i.targets)
                    .any(|t| matches!(t, LaunchTarget::Steam(id) if view.steam_tools.contains(id)));
            !tool
                && g.title.to_lowercase().contains(&view.search.to_lowercase())
                && view.categories.matches(&g.id, view.filter)
        })
        .collect();
    sort_games(&mut games, view.descending);
    if games.is_empty() {
        ui.label("Your library is empty");
    } else {
        let mut groups = std::collections::BTreeMap::<(String, String), Vec<&Game>>::new();
        for game in games {
            let source = library.records.values().find(|r| r.game_id == game.id);
            let platform = source
                .map(|r| format!("{:?}", r.key.source))
                .unwrap_or_else(|| "Unknown".into());
            let location = library
                .installations
                .values()
                .find(|i| i.game_id == game.id)
                .and_then(|i| i.path.as_ref())
                .and_then(|p| p.parent())
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "Unknown location".into());
            groups.entry((platform, location)).or_default().push(game);
        }
        ui.scope(|ui| {
            let mut last_platform = String::new();
            let mut platform_open = true;
            for ((platform, location), games) in groups {
                if platform != last_platform {
                    let key = format!("platform:{platform}");
                    platform_open = !view
                        .categories
                        .collapsed
                        .get(&key)
                        .copied()
                        .unwrap_or(false);
                    let font = egui::FontId::proportional(21.);
                    let galley = ui.painter().layout_no_wrap(platform.clone(), font, p.text);
                    let size = egui::vec2(galley.size().x + 38., 34.);
                    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
                    let fill = if response.hovered() {
                        p.selected
                    } else {
                        p.panel
                    };
                    let painter = ui.painter();
                    painter.rect_filled(rect, 7, fill);
                    painter.rect_stroke(
                        rect,
                        7,
                        egui::Stroke::new(1.0_f32, p.border),
                        egui::StrokeKind::Inside,
                    );
                    let c = rect.left_center() + egui::vec2(15., 0.);
                    let points = if platform_open {
                        vec![
                            c + egui::vec2(-6., -3.),
                            c + egui::vec2(6., -3.),
                            c + egui::vec2(0., 5.),
                        ]
                    } else {
                        vec![
                            c + egui::vec2(-3., -6.),
                            c + egui::vec2(5., 0.),
                            c + egui::vec2(-3., 6.),
                        ]
                    };
                    painter.add(egui::Shape::convex_polygon(
                        points,
                        p.text,
                        egui::Stroke::NONE,
                    ));
                    painter.galley(
                        rect.left_center() + egui::vec2(28., -galley.size().y * 0.5),
                        galley,
                        p.text,
                    );
                    if response.clicked() {
                        platform_open = !platform_open;
                        view.categories.collapsed.insert(key, !platform_open);
                        changed = true;
                    }
                    last_platform = platform.clone();
                }
                if !platform_open {
                    continue;
                }
                ui.add_space(8.);
                ui.label(RichText::new(&location).size(12.).color(p.muted));
                ui.add_space(6.);
                let width = (ui.available_width() - 18.).max(1.);
                let gap = 20.;
                let columns = (((width + gap) / (174. + gap)).floor() as usize).max(1);
                let card_width = ((width - gap * (columns - 1) as f32) / columns as f32).min(210.);
                for row in games.chunks(columns) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for game in row {
                            ui.vertical(|ui| {
                                card(ui, library, game, view, p, card_width, &mut changed)
                            });
                        }
                    });
                    ui.add_space(gap);
                }
            }
        });
    }
    if view.manage {
        let mut open = true;
        egui::Window::new("Categories")
            .open(&mut open)
            .show(ui.ctx(), |ui| {
                ui.text_edit_singleline(&mut view.name);
                if ui
                    .button(if view.rename.is_some() {
                        "Rename"
                    } else {
                        "Create"
                    })
                    .clicked()
                {
                    if let Some(id) = view.rename.take() {
                        view.categories.rename(id, &view.name);
                    } else {
                        view.categories.create(&view.name);
                    }
                    view.name.clear();
                    changed = true;
                }
                let names: Vec<_> = view
                    .categories
                    .names
                    .iter()
                    .map(|(id, n)| (*id, n.clone()))
                    .collect();
                for (id, name) in names {
                    ui.horizontal(|ui| {
                        ui.label(name);
                        if ui.button("Rename").clicked() {
                            view.rename = Some(id);
                            view.name = view.categories.names[&id].clone();
                        }
                        if ui.button("Delete").clicked() {
                            view.categories.delete(id);
                            if view.filter == Some(id) {
                                view.filter = None;
                            }
                            changed = true;
                        }
                    });
                }
            });
        if !open {
            view.manage = false;
        }
    }
    if view.custom_open {
        let mut open = true;
        egui::Window::new("Add game")
            .open(&mut open)
            .show(ui.ctx(), |ui| {
                ui.label("Name");
                ui.text_edit_singleline(&mut view.custom_name);
                ui.label("Executable path");
                ui.text_edit_singleline(&mut view.custom_path);
                ui.label("Arguments (one per line)");
                ui.text_edit_multiline(&mut view.custom_args);
                view.custom_cover.show(ui);
                if let Some(error) = &view.custom_error {
                    ui.label(error);
                }
                if ui.button("Add").clicked() {
                    view.custom_submit = true;
                }
            });
        view.custom_open = open;
    }
    if let Some(id) = view.details.clone() {
        if !library.games.contains_key(&id)
            || super::details::show(
                ui.ctx(),
                &id,
                original_library,
                &mut view.overrides,
                &mut view.categories,
                &mut view.artwork,
                &mut view.editor,
            )
        {
            view.details = None;
            view.editor = None;
        }
    }
    if changed {
        view.save();
    }
    rescan
}

fn sort_games(games: &mut [&Game], descending: bool) {
    games.sort_by_cached_key(|g| g.title.to_lowercase());
    if descending {
        games.reverse();
    }
}
fn card(
    ui: &mut egui::Ui,
    library: &Library,
    game: &crate::discovery::model::Game,
    view: &mut LibraryView,
    p: Palette,
    width: f32,
    changed: &mut bool,
) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 320.), egui::Sense::click());
    if response.clicked() {
        view.details = Some(game.id.clone());
    }
    let id = egui::Id::new(("game-card", &game.id.0));
    let hover = ui.ctx().animate_bool(id, ui.rect_contains_pointer(rect));
    let art = egui::Rect::from_min_size(rect.min, egui::vec2(width, 252.));
    let painter = ui.painter();
    painter.rect_filled(
        rect.translate(egui::vec2(0., 3.)),
        14,
        egui::Color32::from_black_alpha(35),
    );
    painter.rect_filled(rect, 14, p.panel);
    painter.rect_stroke(
        rect,
        10,
        egui::Stroke::new(1.0_f32, if hover > 0.1 { p.accent } else { p.border }),
        egui::StrokeKind::Inside,
    );
    view.artwork.poll(ui.ctx());
    let texture = view.artwork.cover(ui.ctx(), library, game);
    if let Some(texture) = texture {
        let size = texture.size_vec2();
        let image_ratio = size.x / size.y;
        let card_ratio = art.width() / art.height();
        let uv = if image_ratio > card_ratio {
            let inset = (1. - card_ratio / image_ratio) * 0.5;
            egui::Rect::from_min_max(egui::pos2(inset, 0.), egui::pos2(1. - inset, 1.))
        } else {
            let inset = (1. - image_ratio / card_ratio) * 0.5;
            egui::Rect::from_min_max(egui::pos2(0., inset), egui::pos2(1., 1. - inset))
        };
        painter.image(texture.id(), art, uv, egui::Color32::WHITE);
    } else {
        painter.rect_filled(art, 12, p.selected);
        for i in 0..5 {
            let band = egui::Rect::from_min_max(
                art.min + egui::vec2(0., art.height() * (0.60 + i as f32 * 0.08)),
                art.max,
            );
            painter.rect_filled(band, 0, p.accent.gamma_multiply(0.08 + i as f32 * 0.025));
        }
        painter.circle_stroke(art.center(), 46., egui::Stroke::new(1.0_f32, p.accent));
        crate::navigation::icon(
            ui,
            egui::Rect::from_center_size(art.center(), egui::Vec2::splat(48.)),
            crate::navigation::Page::Library,
            p.accent_text,
        );
    }
    let text = egui::Rect::from_min_max(
        rect.min + egui::vec2(12., 263.),
        rect.max - egui::vec2(12., 5.),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(text), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(text));
        ui.add(
            egui::Label::new(RichText::new(&game.title).size(17.).strong().color(p.text))
                .truncate(),
        );
        let status = library
            .installations
            .values()
            .find(|i| i.game_id == game.id)
            .map(|i| status_label(i.status))
            .unwrap_or("Unknown");
        ui.add(
            egui::Label::new(
                RichText::new(format!(
                    "{} · {status}",
                    library
                        .records
                        .values()
                        .find(|r| r.game_id == game.id)
                        .map(|r| format!("{:?}", r.key.source))
                        .unwrap_or_else(|| "Unknown".into())
                ))
                .size(11.)
                .color(p.muted),
            )
            .truncate(),
        );
    });

    // Keep the action in a dedicated strip at the bottom of the artwork.
    let strip =
        egui::Rect::from_min_max(art.left_bottom() - egui::vec2(0., 48.), art.right_bottom());
    ui.painter()
        .rect_filled(strip, 0, egui::Color32::from_black_alpha(175));
    let button_rect = egui::Rect::from_center_size(
        strip.center(),
        egui::vec2((width - 20.).clamp(1., 150.), 36.),
    );
    let running = view.running.contains(&game.id);
    let base = if running {
        egui::Color32::from_rgb(170, 58, 65)
    } else {
        egui::Color32::from_rgb(35, 104, 218)
    };
    let hovered = ui.rect_contains_pointer(button_rect);
    let pressed = hovered && ui.input(|i| i.pointer.primary_down());
    let fill = if pressed {
        base.gamma_multiply(0.78)
    } else if hovered {
        base.gamma_multiply(1.14)
    } else {
        base
    };
    let button = egui::Button::new(
        RichText::new(if running { "QUIT" } else { "PLAY" })
            .size(16.)
            .strong()
            .color(egui::Color32::WHITE),
    )
    .fill(fill)
    .corner_radius(8);
    if ui.put(button_rect, button).clicked() {
        if running {
            view.quit_confirm = Some(game.id.clone());
        } else {
            view.pending = Some(game.id.clone());
        }
    }
    let controls =
        egui::Rect::from_min_size(art.min + egui::vec2(6., 6.), egui::vec2(width - 12., 32.));
    ui.scope_builder(egui::UiBuilder::new().max_rect(controls), |ui| {
        ui.horizontal(|ui| {
            ui.push_id(&game.id.0, |ui| {
                ui.menu_button("···", |ui| {
                    if ui.button("Game details").clicked() {
                        view.details = Some(game.id.clone());
                        ui.close_menu();
                    }

                    ui.separator();
                    ui.label("Categories");
                    let names: Vec<_> = view
                        .categories
                        .names
                        .iter()
                        .map(|(id, name)| (*id, name.clone()))
                        .collect();
                    for (id, name) in names {
                        let mut assigned = view.categories.matches(&game.id, Some(id));
                        if ui.checkbox(&mut assigned, name).changed() {
                            view.categories.toggle(&game.id, id);
                            *changed = true;
                        }
                    }
                    if ui.button("Manage categories…").clicked() {
                        view.manage = true;
                        view.rename = None;
                        view.name.clear();
                        ui.close_menu();
                    }
                });
            });
        });
    });
}
#[cfg(test)]
mod theme_render_tests {
    use super::*;
    #[test]
    fn cards_render_in_both_themes() {
        let mut library = Library::default();
        library.add_manual(crate::discovery::detector::Observation {
            key: SourceKey {
                source: SourceKind::Manual,
                scope: "manual".into(),
                external_id: "1".into(),
            },
            title: "Example".into(),
            path: Some("example".into()),
            status: InstallationStatus::Installed,
            readiness: LaunchReadiness::Unknown,
            targets: vec![],
            related: None,
        });
        for theme in [crate::settings::Theme::Dark, crate::settings::Theme::Light] {
            let ctx = egui::Context::default();
            let output = ctx.run(Default::default(), |ctx| {
                crate::theme::apply(ctx, theme, true);
                egui::CentralPanel::default().show(ctx, |ui| {
                    show(
                        ui,
                        &library,
                        false,
                        "Complete",
                        crate::theme::palette(theme),
                        &mut LibraryView::default(),
                    );
                });
            });
            assert!(output.shapes.iter().any(
                |s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == "Example")
            ));
        }
    }
}

#[cfg(test)]
mod card_action_tests {
    use super::*;

    #[test]
    fn long_titles_and_actions_render_at_multiple_widths() {
        let mut library = Library::default();
        library.add_manual(crate::discovery::detector::Observation {
            key: SourceKey {
                source: SourceKind::Manual,
                scope: "test".into(),
                external_id: "long".into(),
            },
            title: "A very long game title that needs to stay inside its card boundaries".repeat(3),
            path: None,
            status: InstallationStatus::Installed,
            readiness: LaunchReadiness::Unknown,
            targets: vec![],
            related: None,
        });
        let game = library.games.values().next().unwrap();
        for width in [130., 174., 210.] {
            for running in [false, true] {
                let ctx = egui::Context::default();
                let mut view = LibraryView::default();
                if running {
                    view.running.insert(game.id.clone());
                }
                let mut output = egui::FullOutput::default();
                for _ in 0..2 {
                    output = ctx.run(Default::default(), |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            card(
                                ui,
                                &library,
                                game,
                                &mut view,
                                crate::theme::palette(crate::settings::Theme::Dark),
                                width,
                                &mut false,
                            );
                        });
                    });
                }
                let texts: Vec<_> = output
                    .shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        egui::Shape::Text(t) => Some(t.galley.job.text.as_str()),
                        _ => None,
                    })
                    .collect();
                assert!(texts.contains(&if running { "QUIT" } else { "PLAY" }));
                assert!(!texts.contains(&if running { "PLAY" } else { "QUIT" }));
            }
        }
    }
}
