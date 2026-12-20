use super::{Availability, Platform};
use crate::discovery::{detector::*, model::*};

pub struct Gog;
impl Platform for Gog {
    fn kind(&self) -> SourceKind {
        SourceKind::Gog
    }
    fn availability(&self) -> Availability {
        #[cfg(windows)]
        {
            if galaxy().is_some() {
                Availability::Installed
            } else {
                Availability::Unknown
            }
        }
        #[cfg(not(windows))]
        {
            Availability::Unsupported
        }
    }
    fn discover(&self) -> Option<ScanResult> {
        #[cfg(windows)]
        {
            Some(scan())
        }
        #[cfg(not(windows))]
        {
            None
        }
    }
}

#[cfg(windows)]
pub fn galaxy() -> Option<std::path::PathBuf> {
    let root = std::env::var_os("ProgramFiles(x86)")?;
    let exe = std::path::PathBuf::from(root).join("GOG Galaxy/GalaxyClient.exe");
    exe.is_file().then_some(exe)
}

#[cfg(windows)]
fn scan() -> ScanResult {
    use winreg::{enums::*, RegKey};
    let mut result = ScanResult {
        source: SourceKind::Gog,
        scope: "gog".into(),
        outcome: SourceOutcome::Complete,
        observations: vec![],
        warnings: vec![],
    };
    let root = RegKey::predef(HKEY_LOCAL_MACHINE);
    for view in [KEY_WOW64_32KEY, KEY_WOW64_64KEY] {
        let key = match root.open_subkey_with_flags(r"SOFTWARE\GOG.com\Games", KEY_READ | view) {
            Ok(k) => k,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => {
                result.outcome = SourceOutcome::Partial;
                continue;
            }
        };
        for entry in key.enum_keys() {
            let id = match entry {
                Ok(id) => id,
                Err(_) => {
                    result.outcome = SourceOutcome::Partial;
                    continue;
                }
            };
            if !id.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let Ok(game) = key.open_subkey_with_flags(&id, KEY_READ | view) else {
                result.outcome = SourceOutcome::Partial;
                continue;
            };
            let (Ok(title), Ok(path)) = (
                game.get_value::<String, _>("gameName"),
                game.get_value::<String, _>("path"),
            ) else {
                result.outcome = SourceOutcome::Partial;
                continue;
            };
            let path = std::path::PathBuf::from(path);
            if result
                .observations
                .iter()
                .any(|o: &Observation| o.key.external_id == id)
            {
                continue;
            }
            let status = if path.is_dir() {
                InstallationStatus::Installed
            } else {
                InstallationStatus::Unavailable
            };
            result.observations.push(Observation {
                key: SourceKey {
                    source: SourceKind::Gog,
                    scope: "gog".into(),
                    external_id: id.clone(),
                },
                title,
                path: Some(path),
                status,
                readiness: LaunchReadiness::RequiresLauncher,
                targets: vec![LaunchTarget::Gog(id)],
                related: None,
            });
        }
    }
    if result.observations.is_empty() && result.outcome == SourceOutcome::Complete {
        result.outcome = SourceOutcome::NotPresent;
    }
    result
}

/// Pass a validated game ID as a separate argument to Galaxy.
pub fn launch(id: &str) -> Result<(), String> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return Err("Invalid GOG game ID.".into());
    }
    #[cfg(windows)]
    {
        let client = galaxy().ok_or("GOG Galaxy was not found in its standard location.")?;
        std::process::Command::new(client)
            .arg(format!("/gameId={id}"))
            .arg("/command=runGame")
            .spawn()
            .map_err(|e| format!("Galaxy request failed: {e}"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err("GOG Galaxy handoff requires Windows.".into())
    }
}
