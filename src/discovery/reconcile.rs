use super::{detector::*, model::*};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Default, Debug, Clone)]
pub struct Library {
    pub games: BTreeMap<GameId, Game>,
    pub installations: BTreeMap<InstallationId, Installation>,
    pub records: BTreeMap<SourceKey, SourceRecord>,
    // Keep source-specific details so merging never discards launch metadata.
    pub(super) observations: BTreeMap<SourceKey, Observation>,
}

fn key_id(key: &SourceKey) -> String {
    format!(
        "{:?}:{}:{}:{}",
        key.source,
        key.scope.len(),
        key.scope,
        key.external_id
    )
}

impl Library {
    /// Apply one automatic source scope. Partial results never remove old records.
    pub fn apply(&mut self, mut result: ScanResult) {
        if result.source == SourceKind::Manual {
            return;
        }
        result
            .observations
            .retain(|o| o.key.source == result.source && o.key.scope == result.scope);
        let seen: std::collections::BTreeSet<_> =
            result.observations.iter().map(|o| o.key.clone()).collect();
        // Missing manifests do not prove uninstall. Keep their identities and
        // source associations until an authoritative removal is available.
        // Unobserved records remain in the library. A partial or failed
        // scan cannot confirm their installation state.
        for (key, observation) in &mut self.observations {
            if key.source == result.source && key.scope == result.scope && !seen.contains(key) {
                observation.status = InstallationStatus::Unavailable;
                observation.readiness = LaunchReadiness::Unavailable;
            }
        }
        // Process explicit references after their likely base records.
        result.observations.sort_by_key(|o| o.related.is_some());
        for observation in result.observations {
            self.upsert(observation);
        }
        self.refresh_installations();
    }

    /// Manual records are inserted explicitly and never removed by automatic scans.
    pub fn add_manual(&mut self, observation: Observation) {
        if observation.key.source == SourceKind::Manual {
            self.upsert(observation);
            self.refresh_installations();
        }
    }

    fn upsert(&mut self, observation: Observation) {
        let key = &observation.key;
        let existing = self.records.get(key);
        let related = observation
            .related
            .as_ref()
            .and_then(|k| self.records.get(k));
        let same_path = observation.path.as_ref().and_then(|path| {
            self.records.values().find(|r| {
                r.reported_path.as_ref() == Some(path) && r.reported_title == observation.title
            })
        });
        let matched = existing.or(related).or(same_path);
        let game_id = matched
            .map(|r| r.game_id.clone())
            .unwrap_or_else(|| GameId(key_id(key)));
        let installation_id = if observation.path.is_some() {
            // A changed path represents a separate instance unless explicitly linked.
            matched
                .filter(|r| r.reported_path == observation.path)
                .and_then(|r| r.installation_id.clone())
                .or_else(|| {
                    Some(InstallationId(format!(
                        "{}:{}",
                        key_id(key),
                        observation.path.as_ref().unwrap().display()
                    )))
                })
        } else {
            None
        };
        self.games.entry(game_id.clone()).or_insert_with(|| Game {
            id: game_id.clone(),
            title: observation.title.clone(),
            ownership: Ownership::Unknown,
            artwork: None,
            playtime_seconds: None,
        });
        self.records.insert(
            key.clone(),
            SourceRecord {
                key: key.clone(),
                game_id,
                installation_id,
                reported_title: observation.title.clone(),
                reported_path: observation.path.clone(),
            },
        );
        self.observations.insert(key.clone(), observation);
    }

    pub(super) fn refresh_installations(&mut self) {
        self.installations.clear();
        for (key, record) in &self.records {
            let Some(id) = &record.installation_id else {
                continue;
            };
            let Some(o) = self.observations.get(key) else {
                continue;
            };
            let installation =
                self.installations
                    .entry(id.clone())
                    .or_insert_with(|| Installation {
                        id: id.clone(),
                        game_id: record.game_id.clone(),
                        path: record.reported_path.clone(),
                        status: o.status,
                        readiness: o.readiness,
                        targets: Vec::new(),
                    });
            for target in &o.targets {
                if !installation.targets.contains(target) {
                    installation.targets.push(target.clone());
                }
            }
        }
        self.games
            .retain(|id, _| self.records.values().any(|r| &r.game_id == id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn observation(source: SourceKind, id: &str, path: &str) -> Observation {
        Observation {
            key: SourceKey {
                source,
                scope: "root".into(),
                external_id: id.into(),
            },
            title: "Example".into(),
            path: Some(path.into()),
            status: InstallationStatus::Installed,
            readiness: LaunchReadiness::MetadataAvailable,
            targets: vec![],
            related: None,
        }
    }

    fn scan(
        source: SourceKind,
        outcome: SourceOutcome,
        observations: Vec<Observation>,
    ) -> ScanResult {
        ScanResult {
            source,
            scope: "root".into(),
            outcome,
            observations,
            warnings: vec![],
        }
    }

    #[test]
    fn repeated_scan_is_idempotent() {
        let mut library = Library::default();
        let o = observation(SourceKind::Steam, "1", "/games/a");
        library.apply(scan(
            SourceKind::Steam,
            SourceOutcome::Complete,
            vec![o.clone()],
        ));
        let before = library.records.clone();
        library.apply(scan(SourceKind::Steam, SourceOutcome::Complete, vec![o]));
        assert_eq!(before, library.records);
        assert_eq!(library.installations.len(), 1);
    }

    #[test]
    fn partial_failure_preserves_records_and_manual_entries() {
        let mut library = Library::default();
        library.add_manual(observation(SourceKind::Manual, "m", "/manual"));
        library.apply(scan(
            SourceKind::Steam,
            SourceOutcome::Complete,
            vec![observation(SourceKind::Steam, "1", "/games/a")],
        ));
        library.apply(scan(SourceKind::Steam, SourceOutcome::Inaccessible, vec![]));
        assert_eq!(library.records.len(), 2);
        library.apply(scan(SourceKind::Steam, SourceOutcome::Complete, vec![]));
        assert_eq!(library.records.len(), 2);
        assert!(library
            .records
            .keys()
            .any(|k| k.source == SourceKind::Manual));
        assert!(library
            .installations
            .values()
            .any(|i| i.status == InstallationStatus::Unavailable));
    }

    #[test]
    fn explicit_cross_source_reference_preserves_installations() {
        let mut library = Library::default();
        let steam = observation(SourceKind::Steam, "1", "/games/a");
        let mut lutris = observation(SourceKind::Lutris, "2", "/games/b");
        lutris.related = Some(steam.key.clone());
        library.apply(scan(
            SourceKind::Steam,
            SourceOutcome::Complete,
            vec![steam],
        ));
        library.apply(scan(
            SourceKind::Lutris,
            SourceOutcome::Complete,
            vec![lutris],
        ));
        assert_eq!(library.games.len(), 1);
        assert_eq!(library.installations.len(), 2);
        assert_eq!(library.records.len(), 2);
    }

    #[test]
    fn same_title_alone_does_not_merge() {
        let mut library = Library::default();
        library.apply(scan(
            SourceKind::Steam,
            SourceOutcome::Complete,
            vec![
                observation(SourceKind::Steam, "1", "/games/a"),
                observation(SourceKind::Steam, "2", "/games/b"),
            ],
        ));
        assert_eq!(library.games.len(), 2);
    }

    #[test]
    fn shared_path_retains_both_sources() {
        let mut library = Library::default();
        library.apply(scan(
            SourceKind::Steam,
            SourceOutcome::Complete,
            vec![observation(SourceKind::Steam, "1", "/games/a")],
        ));
        library.apply(scan(
            SourceKind::Heroic,
            SourceOutcome::Complete,
            vec![observation(SourceKind::Heroic, "2", "/games/a")],
        ));
        assert_eq!(library.games.len(), 1);
        assert_eq!(library.installations.len(), 1);
        assert_eq!(library.records.len(), 2);
    }
    #[test]
    fn partial_scan_retains_unobserved_installations_as_unavailable() {
        let mut library = Library::default();
        library.apply(scan(
            SourceKind::Steam,
            SourceOutcome::Complete,
            vec![observation(SourceKind::Steam, "1", "/drive/a")],
        ));
        library.apply(scan(SourceKind::Steam, SourceOutcome::Partial, vec![]));
        assert_eq!(library.games.len(), 1);
        assert_eq!(
            library.installations.values().next().unwrap().status,
            InstallationStatus::Unavailable
        );
        assert_eq!(library.records.len(), 1);
    }
}
