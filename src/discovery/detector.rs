use super::model::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceOutcome {
    Complete,
    NotPresent,
    Partial,
    Inaccessible,
    Failed,
}

/// A detector supplies observations without assigning application IDs.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Observation {
    pub key: SourceKey,
    pub title: String,
    pub path: Option<PathBuf>,
    pub status: InstallationStatus,
    pub readiness: LaunchReadiness,
    pub targets: Vec<LaunchTarget>,
    /// Only set when the source explicitly identifies another source record.
    pub related: Option<SourceKey>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct ScanResult {
    pub source: SourceKind,
    pub scope: String,
    pub outcome: SourceOutcome,
    pub observations: Vec<Observation>,
    pub warnings: Vec<String>,
}

pub trait Detector {
    fn scan(&self) -> ScanResult;
}
