use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SourceKind {
    Steam,
    Epic,
    Gog,
    Heroic,
    Lutris,
    Manual,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceKey {
    pub source: SourceKind,
    /// Distinguishes installations of a launcher or its library roots.
    pub scope: String,
    pub external_id: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GameId(pub String);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InstallationId(pub String);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ownership {
    Unknown,
    Owned,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallationStatus {
    Installed,
    Incomplete,
    Unavailable,
    Uninstalled,
    Unknown,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchReadiness {
    Unknown,
    MetadataAvailable,
    RequiresLauncher,
    MissingInformation,
    Unavailable,
}

/// Descriptive metadata only. No execution is performed.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum LaunchTarget {
    Steam(String),
    Epic(String),
    Gog(String),
    Lutris(String),
    Heroic {
        runner: String,
        app_id: String,
    },
    Executable {
        path: PathBuf,
        arguments: Vec<String>,
        working_directory: Option<PathBuf>,
    },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Game {
    pub id: GameId,
    pub title: String,
    pub ownership: Ownership,
    pub artwork: Option<PathBuf>,
    pub playtime_seconds: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Installation {
    pub id: InstallationId,
    pub game_id: GameId,
    pub path: Option<PathBuf>,
    pub status: InstallationStatus,
    pub readiness: LaunchReadiness,
    pub targets: Vec<LaunchTarget>,
}

/// A source's report, retained separately from the merged game and installation.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SourceRecord {
    pub key: SourceKey,
    pub game_id: GameId,
    pub installation_id: Option<InstallationId>,
    pub reported_title: String,
    pub reported_path: Option<PathBuf>,
}
