use super::{artwork::Artwork, cover_picker::CoverPicker};
use crate::{
    categories::Categories,
    discovery::{model::*, reconcile::Library},
    overrides::{Override, Overrides},
};
use eframe::egui;
use std::collections::{BTreeMap, BTreeSet};

pub struct Editor {
    title: String,
    cover: CoverPicker,
    locations: BTreeMap<InstallationId, String>,
    initial_locations: BTreeMap<InstallationId, String>,
    executable: Option<String>,
    arguments: String,
    categories: BTreeSet<u64>,
    error: Option<String>,
}

impl Editor {
    fn new(game: &Game, library: &Library, overrides: &Overrides, categories: &Categories) -> Self {
        let effective = overrides.game(game);
        let mut cover = CoverPicker::default();
        cover.path = overrides.game(game).artwork;
        let locations: BTreeMap<InstallationId, String> = library
            .installations
            .values()
            .filter(|i| i.game_id == game.id)
            .filter_map(|i| {
                let path = overrides
                    .0
                    .get(&game.id)
                    .and_then(|o| o.locations.get(&i.id))
                    .or(i.path.as_ref());
                Some((
                    i.id.clone(),
                    path.map(|p| p.display().to_string()).unwrap_or_default(),
                ))
            })
            .collect();
        let custom = library
            .installations
            .values()
            .filter(|i| i.game_id == game.id)
            .flat_map(|i| &i.targets)
            .find_map(|t| match t {
                LaunchTarget::Executable {
                    path, arguments, ..
                } => Some((path.display().to_string(), arguments.join("\n"))),
                _ => None,
            });
        let executable = overrides
            .0
            .get(&game.id)
            .and_then(|o| o.executable.as_ref())
            .map(|p| p.display().to_string())
            .or_else(|| custom.as_ref().map(|c| c.0.clone()));
        let arguments = overrides
            .0
            .get(&game.id)
            .and_then(|o| o.arguments.as_ref())
            .map(|a| a.join("\n"))
            .or_else(|| custom.map(|c| c.1))
            .unwrap_or_default();
        Self {
            title: effective.title,
            cover,
            initial_locations: locations.clone(),
            locations,
            executable,
            arguments,
            categories: categories
                .assignments
                .get(&game.id)
                .cloned()
                .unwrap_or_default(),
            error: None,
        }
    }

    fn save(
        &self,
        game: &Game,
        overrides: &mut Overrides,
        categories: &mut Categories,
    ) -> Result<(), String> {
        if self.title.trim().is_empty() {
            return Err("Enter a display name.".into());
        }
        let mut locations = BTreeMap::new();
        for (id, path) in &self.locations {
            if self.initial_locations.get(id) == Some(path) {
                continue;
            }
            let path = std::path::PathBuf::from(path);
            if !path.is_absolute() || !path.is_dir() {
                return Err(
                    "Each installation location must be an existing absolute directory.".into(),
                );
            }
            locations.insert(id.clone(), path);
        }
        let executable = self.executable.as_ref().map(std::path::PathBuf::from);
        if executable
            .as_ref()
            .is_some_and(|p| !p.is_absolute() || !p.is_file())
        {
            return Err("The executable must be an existing absolute file.".into());
        }
        let previous = overrides.0.get(&game.id).cloned().unwrap_or_default();
        let art = match &self.cover.path {
            Some(path) if previous.artwork.as_ref() == Some(path) => Some(path.clone()),
            Some(path) => {
                use std::time::{SystemTime, UNIX_EPOCH};
                let id = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_err(|e| e.to_string())?
                    .as_nanos()
                    .to_string();
                Some(super::artwork::store_manual(path, &id)?)
            }
            None => None,
        };
        let mut saved_locations = previous.locations;
        saved_locations.extend(locations);
        let old = overrides.0.insert(
            game.id.clone(),
            Override {
                title: Some(self.title.trim().into()),
                ignore_source_artwork: self.cover.path.is_none() && game.artwork.is_some(),
                artwork: art,
                locations: saved_locations,
                executable: executable.clone(),
                arguments: executable.map(|_| {
                    self.arguments
                        .lines()
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                        .collect()
                }),
            },
        );
        if let Err(error) = overrides.save() {
            if let Some(old) = old {
                overrides.0.insert(game.id.clone(), old);
            } else {
                overrides.0.remove(&game.id);
            }
            return Err(error);
        }
        categories
            .assignments
            .insert(game.id.clone(), self.categories.clone());
        categories.save()
    }
}

fn section_title(ui: &mut egui::Ui, title: &str) {
    ui.label(egui::RichText::new(title).size(19.).strong());
    ui.add_space(8.);
}

fn installation_section(ui: &mut egui::Ui, game: &Game, library: &Library, overrides: &Overrides) {
    ui.add_space(20.);
    section_title(ui, "Installations");
    let mut found = false;
    for i in library
        .installations
        .values()
        .filter(|i| i.game_id == game.id)
    {
        found = true;
        let path = overrides
            .0
            .get(&game.id)
            .and_then(|o| o.locations.get(&i.id))
            .or(i.path.as_ref());
        let sources = library
            .records
            .values()
            .filter(|r| r.installation_id.as_ref() == Some(&i.id))
            .map(|r| format!("{:?}", r.key.source))
            .collect::<Vec<_>>()
            .join(" / ");
        egui::Frame::group(ui.style())
            .corner_radius(10)
            .inner_margin(14)
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "{} · {:?}",
                        if sources.is_empty() {
                            "Installation"
                        } else {
                            &sources
                        },
                        i.status
                    ))
                    .size(15.)
                    .strong(),
                );
                ui.add_space(5.);
                ui.label(
                    egui::RichText::new(
                        path.map(|p| p.display().to_string())
                            .unwrap_or_else(|| "Location unavailable".into()),
                    )
                    .size(14.)
                    .monospace(),
                );
            });
        ui.add_space(8.);
    }
    if !found {
        ui.label("No installation information available.");
    }
}

fn cover_view(
    ui: &mut egui::Ui,
    texture: Option<&egui::TextureHandle>,
    title: &str,
    size: egui::Vec2,
) {
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 12, ui.visuals().selection.bg_fill);
    if let Some(texture) = texture {
        let image_size = texture.size_vec2();
        let scale = (rect.width() / image_size.x).min(rect.height() / image_size.y);
        let image_rect = egui::Rect::from_center_size(rect.center(), image_size * scale);
        painter.image(
            texture.id(),
            image_rect,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
            egui::Color32::WHITE,
        );
    } else {
        let initial = title
            .chars()
            .next()
            .unwrap_or('•')
            .to_uppercase()
            .to_string();
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            initial,
            egui::FontId::proportional(64.),
            ui.visuals().text_color(),
        );
    }
    painter.rect_stroke(
        rect,
        12,
        ui.visuals().widgets.noninteractive.bg_stroke,
        egui::StrokeKind::Inside,
    );
}

fn view_summary(ui: &mut egui::Ui, game: &Game, library: &Library) {
    ui.label(egui::RichText::new(&game.title).size(30.).strong());
    ui.add_space(8.);
    ui.label(egui::RichText::new("Platform / source").size(14.).weak());
    for record in library.records.values().filter(|r| r.game_id == game.id) {
        ui.label(
            egui::RichText::new(format!(
                "{:?} · {}",
                record.key.source, record.key.external_id
            ))
            .size(16.),
        );
    }
}

fn action_button(ui: &mut egui::Ui, text: &str, primary: bool) -> bool {
    let button = egui::Button::new(egui::RichText::new(text).size(16.).strong())
        .min_size(egui::vec2(100., 42.));
    ui.add(if primary {
        button.fill(ui.visuals().selection.bg_fill)
    } else {
        button
    })
    .clicked()
}

pub fn show(
    ctx: &egui::Context,
    id: &GameId,
    library: &Library,
    overrides: &mut Overrides,
    categories: &mut Categories,
    artwork: &mut Artwork,
    editor: &mut Option<Editor>,
) -> bool {
    let Some(game) = library.games.get(id) else {
        return false;
    };
    let mut close = false;
    let screen = ctx.screen_rect().size();
    let padding = if screen.x < 600. { 14 } else { 28 };
    let width = (screen.x - 2. * padding as f32 - 40.).clamp(160., 900.);
    let max_height = (screen.y - 2. * padding as f32 - 112.).max(100.);
    let panel = ctx.style().visuals.window_fill();
    let frame = egui::Frame::new()
        .fill(panel)
        .stroke(ctx.style().visuals.widgets.noninteractive.bg_stroke)
        .corner_radius(16)
        .inner_margin(padding);
    let modal = egui::Modal::new(egui::Id::new("game-details-modal"))
        .frame(frame)
        .show(ctx, |ui| {
            ui.style_mut()
                .text_styles
                .insert(egui::TextStyle::Body, egui::FontId::proportional(16.));
            ui.style_mut()
                .text_styles
                .insert(egui::TextStyle::Button, egui::FontId::proportional(16.));
            ui.spacing_mut().item_spacing = egui::vec2(12., 10.);
            ui.set_min_width(width);
            ui.set_max_width(width);
            let mut finish_edit = false;
            egui::ScrollArea::vertical()
                .max_height(max_height)
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(if editor.is_some() {
                            "Edit game"
                        } else {
                            "Game details"
                        })
                        .size(18.)
                        .strong(),
                    );
                    ui.add_space(16.);
                    if let Some(draft) = editor.as_mut() {
                        section_title(ui, "Game information");
                        if width >= 580. {
                            ui.horizontal_top(|ui| {
                                ui.vertical(|ui| {
                                    ui.set_width(200.);
                                    let effective = overrides.game(game);
                                    if draft.cover.path == effective.artwork {
                                        artwork.poll(ctx);
                                        let texture = artwork.cover(ctx, library, &effective);
                                        cover_view(
                                            ui,
                                            texture.as_ref(),
                                            &draft.title,
                                            egui::vec2(190., 240.),
                                        );
                                    }
                                    draft.cover.show(ui);
                                });
                                ui.add_space(12.);
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new("Display name").strong());
                                    ui.add(
                                        egui::TextEdit::singleline(&mut draft.title)
                                            .desired_width(ui.available_width()),
                                    );
                                });
                            });
                        } else {
                            ui.label(egui::RichText::new("Display name").strong());
                            ui.add(
                                egui::TextEdit::singleline(&mut draft.title)
                                    .desired_width(f32::INFINITY),
                            );
                            draft.cover.show(ui);
                        }
                        if let Some(path) = &mut draft.executable {
                            ui.add_space(14.);
                            ui.label("Executable path");
                            ui.add(egui::TextEdit::singleline(path).desired_width(f32::INFINITY));
                            ui.label("Arguments (one per line)");
                            ui.add(
                                egui::TextEdit::multiline(&mut draft.arguments)
                                    .desired_width(f32::INFINITY),
                            );
                        }
                        ui.add_space(20.);
                        section_title(ui, "Installation locations");
                        for (id, path) in &mut draft.locations {
                            ui.push_id(id, |ui| {
                                ui.label(egui::RichText::new("Installation").strong());
                                ui.add(
                                    egui::TextEdit::singleline(path).desired_width(f32::INFINITY),
                                );
                                if ui
                                    .add(
                                        egui::Button::new("Browse folder…")
                                            .min_size(egui::vec2(130., 32.)),
                                    )
                                    .clicked()
                                {
                                    if let Some(folder) = super::cover_picker::browse_folder() {
                                        *path = folder.display().to_string();
                                    }
                                }
                                ui.add_space(10.);
                            });
                        }
                        section_title(ui, "Categories");
                        for (id, name) in &categories.names {
                            let mut checked = draft.categories.contains(id);
                            if ui.checkbox(&mut checked, name).changed() {
                                if checked {
                                    draft.categories.insert(*id);
                                } else {
                                    draft.categories.remove(id);
                                }
                            }
                        }
                        if let Some(error) = &draft.error {
                            ui.label(error);
                        }
                    } else {
                        let effective = overrides.game(game);
                        artwork.poll(ctx);
                        let texture = artwork.cover(ctx, library, &effective);
                        let art_width = if width >= 580. { 245. } else { width.min(220.) };
                        if width >= 580. {
                            ui.horizontal_top(|ui| {
                                cover_view(
                                    ui,
                                    texture.as_ref(),
                                    &effective.title,
                                    egui::vec2(art_width, 310.),
                                );
                                ui.add_space(18.);
                                ui.vertical(|ui| view_summary(ui, &effective, library));
                            });
                        } else {
                            cover_view(
                                ui,
                                texture.as_ref(),
                                &effective.title,
                                egui::vec2(art_width, 220.),
                            );
                            ui.add_space(12.);
                            view_summary(ui, &effective, library);
                        }
                        installation_section(ui, &effective, library, overrides);
                    }
                });
            ui.add_space(14.);
            ui.separator();
            ui.add_space(8.);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(draft) = editor.as_mut() {
                    if action_button(ui, "Save", true) {
                        match draft.save(game, overrides, categories) {
                            Ok(()) => {
                                artwork.invalidate(id);
                                finish_edit = true;
                            }
                            Err(e) => draft.error = Some(e),
                        }
                    }
                    if action_button(ui, "Cancel", false) {
                        finish_edit = true;
                    }
                } else {
                    if action_button(ui, "Close", false) {
                        close = true;
                    }
                    if action_button(ui, "Edit", true) {
                        *editor = Some(Editor::new(game, library, overrides, categories));
                    }
                }
            });
            if finish_edit {
                *editor = None;
            }
        });
    if modal.should_close() {
        if editor.is_some() {
            *editor = None;
        } else {
            close = true;
        }
    }
    close
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::detector::Observation;

    #[test]
    fn details_and_editor_render_at_multiple_sizes() {
        let mut library = Library::default();
        library.add_manual(Observation {
            key: SourceKey {
                source: SourceKind::Manual,
                scope: "test".into(),
                external_id: "1".into(),
            },
            title: "Example Game".into(),
            path: Some("example".into()),
            status: InstallationStatus::Installed,
            readiness: LaunchReadiness::Unknown,
            targets: vec![],
            related: None,
        });
        let id = library.games.keys().next().unwrap().clone();
        for size in [
            egui::vec2(360., 480.),
            egui::vec2(800., 600.),
            egui::vec2(1440., 900.),
        ] {
            let ctx = egui::Context::default();
            let mut overrides = Overrides::default();
            let mut categories = Categories::default();
            let mut artwork = Artwork::default();
            let mut editor = None;
            for editing in [false, true] {
                if editing {
                    editor = Some(Editor::new(
                        &library.games[&id],
                        &library,
                        &overrides,
                        &categories,
                    ));
                }
                let mut output = egui::FullOutput::default();
                for _ in 0..3 {
                    output = ctx.run(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ctx| {
                            show(
                                ctx,
                                &id,
                                &library,
                                &mut overrides,
                                &mut categories,
                                &mut artwork,
                                &mut editor,
                            );
                        },
                    );
                }
                let text: Vec<_> = output
                    .shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        egui::Shape::Text(t) => Some(t.galley.job.text.as_str()),
                        _ => None,
                    })
                    .collect();
                assert!(text.contains(&if editing { "Edit game" } else { "Game details" }));
                assert!(text.contains(&if editing { "Save" } else { "Edit" }));
            }
        }
    }
}
