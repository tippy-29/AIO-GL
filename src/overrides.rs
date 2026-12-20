use crate::discovery::{cache, model::*, reconcile::Library};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Override {
    pub title: Option<String>,
    pub artwork: Option<PathBuf>,
    #[serde(default)]
    pub ignore_source_artwork: bool,
    #[serde(default)]
    pub locations: BTreeMap<InstallationId, PathBuf>,
    pub executable: Option<PathBuf>,
    pub arguments: Option<Vec<String>>,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Overrides(pub BTreeMap<GameId, Override>);

impl Overrides {
    fn path() -> Option<PathBuf> {
        Some(cache::path()?.with_file_name("overrides.json"))
    }
    pub fn load() -> Result<Self, String> {
        let path = Self::path().ok_or("Override storage unavailable")?;
        match std::fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.to_string()),
        }
    }
    pub fn save(&self) -> Result<(), String> {
        let path = Self::path().ok_or("Override storage unavailable")?;
        if path.exists() {
            Self::load()?;
        }
        std::fs::create_dir_all(path.parent().ok_or("Invalid path")?).map_err(|e| e.to_string())?;
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        let temp = path.with_extension("tmp");
        std::fs::write(&temp, bytes).map_err(|e| e.to_string())?;
        std::fs::rename(temp, path).map_err(|e| e.to_string())
    }
    pub fn game(&self, game: &Game) -> Game {
        let mut game = game.clone();
        if let Some(o) = self.0.get(&game.id) {
            if let Some(title) = &o.title {
                game.title = title.clone();
            }
            if o.ignore_source_artwork {
                game.artwork = None;
            }
            if let Some(art) = &o.artwork {
                game.artwork = Some(art.clone());
            }
        }
        game
    }
    pub fn apply(&self, library: &mut Library) {
        for i in library.installations.values_mut() {
            let Some(o) = self.0.get(&i.game_id) else {
                continue;
            };
            if let Some(path) = o.locations.get(&i.id) {
                i.path = Some(path.clone());
            }
            for target in &mut i.targets {
                if let LaunchTarget::Executable {
                    path, arguments, ..
                } = target
                {
                    if let Some(p) = &o.executable {
                        *path = p.clone();
                    }
                    if let Some(args) = &o.arguments {
                        *arguments = args.clone();
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::detector::Observation;

    #[test]
    fn overrides_round_trip_and_leave_discovery_unchanged() {
        let mut library = Library::default();
        library.add_manual(Observation {
            key: SourceKey {
                source: SourceKind::Manual,
                scope: "manual".into(),
                external_id: "test".into(),
            },
            title: "Original".into(),
            path: Some("original".into()),
            status: InstallationStatus::Installed,
            readiness: LaunchReadiness::MetadataAvailable,
            targets: vec![LaunchTarget::Executable {
                path: "original/game".into(),
                arguments: vec![],
                working_directory: None,
            }],
            related: None,
        });
        let game = library.games.values().next().unwrap().clone();
        let installation = library.installations.values().next().unwrap().clone();
        let mut edits = Overrides::default();
        edits.0.insert(
            game.id.clone(),
            Override {
                ignore_source_artwork: false,
                title: Some("Edited".into()),
                artwork: Some("cover.png".into()),
                locations: [(installation.id.clone(), "new-location".into())].into(),
                executable: Some("new/game".into()),
                arguments: Some(vec!["--example".into()]),
            },
        );
        let edits: Overrides =
            serde_json::from_slice(&serde_json::to_vec(&edits).unwrap()).unwrap();
        assert_eq!(edits.game(&game).title, "Edited");
        assert_eq!(edits.game(&game).artwork, Some("cover.png".into()));
        let mut effective = library.clone();
        edits.apply(&mut effective);
        let updated = &effective.installations[&installation.id];
        assert_eq!(updated.path, Some("new-location".into()));
        assert!(
            matches!(&updated.targets[0], LaunchTarget::Executable { path, arguments, .. }
            if path == &PathBuf::from("new/game") && arguments == &["--example"])
        );
        assert_eq!(library.installations[&installation.id], installation);
        assert_eq!(library.games[&game.id].title, "Original");
    }
}
