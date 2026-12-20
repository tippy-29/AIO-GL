use super::{Availability, Platform};
use crate::discovery::{
    detector::{Detector, ScanResult, SourceOutcome},
    model::SourceKind,
    steam::SteamDetector,
};

pub struct Steam;
impl Platform for Steam {
    fn kind(&self) -> SourceKind {
        SourceKind::Steam
    }
    fn availability(&self) -> Availability {
        if crate::discovery::steam::installed() {
            Availability::Installed
        } else {
            Availability::Missing
        }
    }
    fn discover(&self) -> Option<ScanResult> {
        let result = SteamDetector.scan();
        if result.outcome == SourceOutcome::NotPresent { /* retain cached records */ }
        Some(result)
    }
}
