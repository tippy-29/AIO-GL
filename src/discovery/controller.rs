use super::{
    cache,
    detector::{ScanResult, SourceOutcome},
    reconcile::Library,
};
use eframe::egui;
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};

pub struct Controller {
    pub library: Library,
    pub status: String,
    receiver: Option<Receiver<Vec<ScanResult>>>,
    path: Option<PathBuf>,
    writable: bool,
}

impl Controller {
    pub fn new(ctx: &egui::Context) -> Self {
        let path = cache::path();
        let mut controller = Self {
            library: Library::default(),
            status: String::new(),
            receiver: None,
            writable: path.is_some(),
            path,
        };
        if let Some(path) = &controller.path {
            match std::fs::metadata(path) {
                Ok(_) => match cache::load(path) {
                    Ok(library) => controller.library = library,
                    Err(error) => {
                        controller.writable = false;
                        controller.status = format!("{error}. Existing cache will be preserved.");
                    }
                },
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => {
                    controller.writable = false;
                    controller.status = format!("Cannot access library cache: {e}");
                }
            }
        } else {
            controller.status = "Library cache location unavailable.".into();
        }
        controller.start(ctx);
        controller
    }

    pub fn scanning(&self) -> bool {
        self.receiver.is_some()
    }

    pub fn start(&mut self, ctx: &egui::Context) {
        if self.scanning() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        match thread::Builder::new()
            .name("platform-discovery".into())
            .spawn(move || {
                let result = std::panic::catch_unwind(|| {
                    crate::platforms::adapters()
                        .into_iter()
                        .filter_map(|p| p.discover())
                        .collect::<Vec<_>>()
                });
                if let Ok(result) = result {
                    let _ = tx.send(result);
                }
                ctx.request_repaint();
            }) {
            Ok(_) => self.receiver = Some(rx),
            Err(e) => self.status = format!("Cannot start discovery: {e}"),
        }
    }

    pub fn poll(&mut self) {
        let Some(rx) = &self.receiver else { return };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.receiver = None;
                self.status = "Discovery stopped unexpectedly. Existing library retained.".into();
                return;
            }
        };
        self.receiver = None;
        let mut should_save = false;
        let mut messages = Vec::new();
        for result in result {
            let outcome = result.outcome;
            let source = format!("{:?}", result.source);
            let warnings = result.warnings.join("; ");
            should_save |= outcome == SourceOutcome::Complete
                || (outcome == SourceOutcome::Partial && !result.observations.is_empty());
            self.library.apply(result);
            messages.push(match outcome {
                SourceOutcome::Complete => format!("{source} scan complete. {warnings}"),
                SourceOutcome::NotPresent => {
                    format!("{source} not found. Existing entries retained. {warnings}")
                }
                SourceOutcome::Partial => format!("{source} scan incomplete. {warnings}"),
                _ => format!("{source} scan unavailable. Existing entries retained."),
            });
        }
        self.status = messages.join(" ");
        if should_save && self.writable {
            if let Some(path) = &self.path {
                if let Err(e) = cache::save(path, &self.library) {
                    self.status
                        .push_str(&format!(" Cache could not be saved: {e}"));
                }
            }
        }
        if !self.writable {
            self.status
                .push_str(" Cache is protected or unavailable; changes will not be saved.");
        }
    }
}

impl Controller {
    pub fn add_custom(
        &mut self,
        title: &str,
        executable: &str,
        arguments: &str,
        artwork: Option<&std::path::Path>,
    ) -> Result<(), String> {
        use crate::discovery::{detector::Observation, model::*};
        let path = PathBuf::from(executable);
        if title.trim().is_empty() || !path.is_absolute() || !path.is_file() {
            return Err("Enter a name and an existing absolute executable path.".into());
        }
        if !self.writable {
            return Err("Library cache is protected.".into());
        }
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos()
            .to_string();
        let cover = artwork.and_then(|path| crate::pages::artwork::store_manual(path, &id).ok());
        let key_id = id.clone();
        self.library.add_manual(Observation {
            key: SourceKey {
                source: SourceKind::Manual,
                scope: "custom".into(),
                external_id: id,
            },
            title: title.trim().into(),
            path: path.parent().map(|p| p.to_path_buf()),
            status: InstallationStatus::Installed,
            readiness: LaunchReadiness::MetadataAvailable,
            targets: vec![LaunchTarget::Executable {
                path,
                arguments: arguments
                    .lines()
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect(),
                working_directory: None,
            }],
            related: None,
        });
        if let Some(path) = cover {
            if let Some(record) = self
                .library
                .records
                .values()
                .find(|r| r.key.source == SourceKind::Manual && r.key.external_id == key_id)
            {
                if let Some(game) = self.library.games.get_mut(&record.game_id) {
                    game.artwork = Some(path);
                }
            }
        }
        cache::save(
            self.path.as_ref().ok_or("Cache unavailable")?,
            &self.library,
        )
    }
}
