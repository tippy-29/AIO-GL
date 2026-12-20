use super::{Availability, Platform};
use crate::discovery::{detector::ScanResult, model::SourceKind};

pub struct Lutris;
impl Platform for Lutris {
    fn kind(&self) -> SourceKind {
        SourceKind::Lutris
    }
    fn availability(&self) -> Availability {
        #[cfg(target_os = "linux")]
        {
            if roots().iter().any(|p| p.is_file()) {
                Availability::Unknown
            } else {
                Availability::Missing
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            Availability::Unsupported
        }
    }
    fn discover(&self) -> Option<ScanResult> {
        #[cfg(target_os = "linux")]
        {
            Some(scan())
        }
        #[cfg(not(target_os = "linux"))]
        {
            None
        }
    }
}

#[cfg(target_os = "linux")]
fn roots() -> Vec<std::path::PathBuf> {
    let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) else {
        return vec![];
    };
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".local/share"));
    vec![
        data.join("lutris/pga.db"),
        home.join(".var/app/net.lutris.Lutris/data/lutris/pga.db"),
    ]
}

#[cfg(target_os = "linux")]
fn scan() -> ScanResult {
    use crate::discovery::{detector::*, model::*};
    let mut result = ScanResult {
        source: SourceKind::Lutris,
        scope: "lutris".into(),
        outcome: SourceOutcome::NotPresent,
        observations: vec![],
        warnings: vec![],
    };
    for db in roots().into_iter().filter(|p| p.is_file()) {
        let read = || -> rusqlite::Result<Vec<(i64, String, Option<String>)>> {
            let conn = rusqlite::Connection::open_with_flags(
                &db,
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )?;
            let mut stmt =
                conn.prepare("SELECT id, name, directory FROM games WHERE installed = 1")?;
            let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
            rows.collect()
        };
        match read() {
            Ok(rows) => {
                if result.outcome != SourceOutcome::Partial {
                    result.outcome = SourceOutcome::Complete;
                }
                for (id, title, directory) in rows {
                    let path = directory
                        .filter(|s| !s.is_empty())
                        .map(std::path::PathBuf::from);
                    let status = if path.as_ref().is_some_and(|p| p.is_dir()) {
                        InstallationStatus::Installed
                    } else {
                        InstallationStatus::Unavailable
                    };
                    // Lutris IDs are local to a database.
                    let key = format!("{}:{id}", db.display());
                    result.observations.push(Observation {
                        key: SourceKey {
                            source: SourceKind::Lutris,
                            scope: "lutris".into(),
                            external_id: key.clone(),
                        },
                        title,
                        path,
                        status,
                        readiness: LaunchReadiness::RequiresLauncher,
                        targets: vec![LaunchTarget::Lutris(key)],
                        related: None,
                    });
                }
            }
            Err(_) => {
                result.outcome = SourceOutcome::Partial;
                result.warnings.push("Cannot read Lutris database".into());
            }
        }
    }
    result
}

pub fn launch(id: &str) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let (db, number) = id.rsplit_once(':').ok_or("Invalid Lutris ID.")?;
        if number.parse::<u64>().ok().filter(|n| *n > 0).is_none() {
            return Err("Invalid Lutris ID.".into());
        }
        let uri = format!("lutris:rungameid/{number}");
        let flatpak = db.contains("/.var/app/net.lutris.Lutris/");
        let mut command = if flatpak {
            let mut c = std::process::Command::new("flatpak");
            c.args(["run", "net.lutris.Lutris"]);
            c
        } else {
            std::process::Command::new("lutris")
        };
        command
            .arg(uri)
            .spawn()
            .map_err(|e| format!("Lutris unavailable: {e}"))?;
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = id;
        Err("Lutris requires Linux.".into())
    }
}
