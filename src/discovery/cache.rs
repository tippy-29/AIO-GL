use super::{detector::Observation, model::*, reconcile::Library};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

const VERSION: u64 = 1;
const MAX_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct Cache {
    version: u64,
    games: Vec<Game>,
    records: Vec<SourceRecord>,
    observations: Vec<Observation>,
}

pub fn path() -> Option<PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")));
    base.map(|p| p.join("AioGl/library.json"))
}

pub fn load(path: &Path) -> Result<Library, String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Library cache exceeds size limit".into());
    }
    let value: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|_| "Malformed library cache")?;
    if value.get("version").and_then(|v| v.as_u64()) != Some(VERSION) {
        return Err("Unsupported library cache version".into());
    }
    let cache: Cache =
        serde_json::from_value(value).map_err(|_| "Invalid library cache records")?;
    let mut library = Library::default();
    for game in cache.games {
        library.games.insert(game.id.clone(), game);
    }
    for record in cache.records {
        library.records.insert(record.key.clone(), record);
    }
    for observation in cache.observations {
        library
            .observations
            .insert(observation.key.clone(), observation);
    }
    if library.records.values().any(|r| {
        !library.games.contains_key(&r.game_id) || !library.observations.contains_key(&r.key)
    }) {
        return Err("Inconsistent library cache".into());
    }
    library.refresh_installations();
    Ok(library)
}

/// Write in the same directory, then rename after flushing. The original stays
/// intact if serialization or writing fails.
pub fn save(path: &Path, library: &Library) -> Result<(), String> {
    // Refuse to replace an incompatible or damaged cache, including one
    // created by another application instance since startup.
    match fs::metadata(path) {
        Ok(_) => {
            load(path)?;
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.to_string()),
    }
    let cache = Cache {
        version: VERSION,
        games: library.games.values().cloned().collect(),
        records: library.records.values().cloned().collect(),
        observations: library.observations.values().cloned().collect(),
    };
    let bytes = serde_json::to_vec_pretty(&cache).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Library cache exceeds size limit".into());
    }
    let parent = path.parent().ok_or("Invalid cache path")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let temp = parent.join(format!("library-{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|e| e.to_string())?;
    let result = (|| -> io::Result<()> {
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::super::detector::*;
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn file() -> PathBuf {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        std::env::temp_dir()
            .join(format!(
                "aio-cache-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ))
            .join("library.json")
    }

    #[test]
    fn round_trip_and_invalid_versions() {
        let path = file();
        let mut library = Library::default();
        library.add_manual(Observation {
            key: SourceKey {
                source: SourceKind::Manual,
                scope: "manual".into(),
                external_id: "1".into(),
            },
            title: "Example".into(),
            path: Some("games/example".into()),
            status: InstallationStatus::Installed,
            readiness: LaunchReadiness::MetadataAvailable,
            targets: vec![],
            related: None,
        });
        save(&path, &library).unwrap();
        let loaded = load(&path).unwrap();
        assert_eq!(loaded.games, library.games);
        assert_eq!(loaded.records, library.records);
        assert_eq!(loaded.installations, library.installations);
        fs::write(&path, b"{broken").unwrap();
        assert!(load(&path).is_err());
        fs::write(&path, br#"{"version":999}"#).unwrap();
        assert!(load(&path).unwrap_err().contains("Unsupported"));
        assert!(save(&path, &library).is_err());
        assert_eq!(fs::read(&path).unwrap(), br#"{"version":999}"#);
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}
