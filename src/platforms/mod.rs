use crate::discovery::{detector::ScanResult, model::*};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Availability {
    Installed,
    Missing,
    Unsupported,
    Unknown,
}

pub trait Platform: Sync {
    fn kind(&self) -> SourceKind;
    fn availability(&self) -> Availability;
    fn discover(&self) -> Option<ScanResult>;
}

pub mod custom;
pub mod epic;
pub mod gog;
pub mod heroic;
pub mod lutris;
pub mod steam;

pub fn adapters() -> Vec<&'static dyn Platform> {
    vec![
        &steam::Steam,
        &epic::Epic,
        &gog::Gog,
        &heroic::Heroic,
        &lutris::Lutris,
        &custom::Custom,
    ]
}

use crate::{
    discovery::reconcile::Library,
    steam_handoff::{self, Action},
};

pub fn request_for(library: &Library, game: &GameId) -> Result<(Action, String), String> {
    // Prefer the native Steam handoff when the same installation has several sources.
    if library.installations.values().any(|i| {
        &i.game_id == game
            && i.status == InstallationStatus::Installed
            && i.targets
                .iter()
                .any(|t| matches!(t, LaunchTarget::Steam(_)))
    }) {
        return steam_handoff::request_for(library, game);
    }
    if let Some(target) = library
        .installations
        .values()
        .filter(|i| &i.game_id == game && i.status == InstallationStatus::Installed)
        .flat_map(|i| &i.targets)
        .find(|t| matches!(t, LaunchTarget::Executable { .. }))
    {
        return Ok((
            Action::CustomPlay,
            serde_json::to_string(target).map_err(|e| e.to_string())?,
        ));
    }
    if let Some(id) = library
        .installations
        .values()
        .filter(|i| &i.game_id == game && i.status == InstallationStatus::Installed)
        .flat_map(|i| &i.targets)
        .find_map(|t| match t {
            LaunchTarget::Lutris(id) => Some(id),
            _ => None,
        })
    {
        return Ok((Action::LutrisPlay, id.clone()));
    }
    if let Some((runner, id)) = library
        .installations
        .values()
        .filter(|i| &i.game_id == game && i.status == InstallationStatus::Installed)
        .flat_map(|i| &i.targets)
        .find_map(|t| match t {
            LaunchTarget::Heroic { runner, app_id } => Some((runner, app_id)),
            _ => None,
        })
    {
        if !["legendary", "gog", "nile", "sideload"].contains(&runner.as_str())
            || id.is_empty()
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        {
            return Err("Invalid Heroic game identifier.".into());
        }
        return Ok((Action::Play, format!("heroic://launch/{runner}/{id}")));
    }
    if let Some(id) = library
        .installations
        .values()
        .filter(|i| &i.game_id == game && i.status == InstallationStatus::Installed)
        .flat_map(|i| &i.targets)
        .find_map(|t| match t {
            LaunchTarget::Gog(id) => Some(id),
            _ => None,
        })
    {
        if !cfg!(windows) {
            return Err("GOG Galaxy handoff requires Windows.".into());
        }
        return Ok((Action::GogPlay, id.clone()));
    }
    if let Some(installation) = library.installations.values().find(|i| {
        &i.game_id == game
            && i.status == InstallationStatus::Installed
            && i.targets.iter().any(|t| matches!(t, LaunchTarget::Epic(_)))
    }) {
        if !cfg!(windows) {
            return Err("Epic Launcher handoff requires Windows.".into());
        }
        if epic::Epic.availability() != Availability::Installed {
            return Err(
                "Epic Launcher was not detected. Check its installation before playing.".into(),
            );
        }
        let path = installation
            .path
            .as_ref()
            .ok_or("Epic installation location is missing. Rescan the library.")?;
        let path = path
            .to_str()
            .ok_or("Epic installation location is invalid.")?;
        return Ok((Action::EpicPlay, epic::launch_uri(path)?));
    }
    if library
        .installations
        .values()
        .any(|i| &i.game_id == game && i.targets.iter().any(|t| matches!(t, LaunchTarget::Epic(_))))
    {
        return Err(
            "Epic installation is unavailable or incomplete. Check the drive and rescan.".into(),
        );
    }
    steam_handoff::request_for(library, game)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registered_platforms_are_distinct() {
        let kinds: std::collections::BTreeSet<_> = adapters().iter().map(|p| p.kind()).collect();
        assert!(kinds.contains(&SourceKind::Steam));
        assert!(kinds.contains(&SourceKind::Epic));
    }
}
