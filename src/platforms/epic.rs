use super::{Availability, Platform};
use crate::discovery::{detector::*, model::*};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

pub struct Epic;
impl Platform for Epic {
    fn kind(&self) -> SourceKind {
        SourceKind::Epic
    }
    fn availability(&self) -> Availability {
        #[cfg(windows)]
        {
            let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
            let program_files = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from);
            if launcher_paths(local.as_deref(), program_files.as_deref())
                .iter()
                .any(|path| path.is_file())
            {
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
            let shared = std::env::var_os("ProgramData")
                .or_else(|| std::env::var_os("ALLUSERSPROFILE"))
                .map(PathBuf::from);
            let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
            let roots = ["ProgramFiles", "ProgramFiles(x86)"]
                .into_iter()
                .filter_map(std::env::var_os)
                .map(|p| PathBuf::from(p).join("Epic Games"))
                .collect::<Vec<_>>();
            let indexes = metadata_paths(shared.as_deref(), local.as_deref());
            let mut results = indexes.iter().enumerate().map(|(i, (dir, file))| {
                scan_with_roots(dir, file, if i == 0 { &roots } else { &[] })
            });
            let mut result = results
                .next()
                .unwrap_or_else(|| scan_with_roots(Path::new(""), Path::new(""), &roots));
            for extra in results {
                merge_results(&mut result, extra);
            }
            if indexes.is_empty() {
                result
                    .warnings
                    .push("Windows metadata environment paths unavailable.".into());
            }
            if self.availability() == Availability::Installed && result.observations.is_empty() {
                result
                    .warnings
                    .push("Epic Launcher detected, but no game metadata was found.".into());
            } else if self.availability() != Availability::Installed
                && !result.observations.is_empty()
            {
                result
                    .warnings
                    .push("Epic games found, but the launcher executable was not detected.".into());
            }
            Some(result)
        }
        #[cfg(not(windows))]
        {
            None
        }
    }
}

/// Resolve paths from Windows environment roots, independently of game metadata.
fn launcher_paths(local: Option<&Path>, program_files: Option<&Path>) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(root) = local {
        paths.push(root.join("Epic Games/Launcher/EpicGamesLauncher.exe"));
    }
    if let Some(root) = program_files {
        paths.push(root.join("Epic Games/Launcher/Portal/Binaries/Win64/EpicGamesLauncher.exe"));
    }
    paths
}

fn metadata_paths(shared: Option<&Path>, local: Option<&Path>) -> Vec<(PathBuf, PathBuf)> {
    let mut paths = Vec::new();
    for root in shared.into_iter().chain(local) {
        paths.push((
            root.join("Epic/EpicGamesLauncher/Data/Manifests"),
            root.join("Epic/UnrealEngineLauncher/LauncherInstalled.dat"),
        ));
    }
    if let Some(root) = local {
        paths.push((
            root.join("Epic Games/Launcher/Data/Manifests"),
            root.join("Epic Games/Launcher/LauncherInstalled.dat"),
        ));
    }
    paths
}

fn merge_results(base: &mut ScanResult, extra: ScanResult) {
    let mut ids: std::collections::BTreeSet<String> = base
        .observations
        .iter()
        .map(|o| o.key.external_id.clone())
        .collect();
    for observation in extra.observations {
        if ids.insert(observation.key.external_id.clone()) {
            base.observations.push(observation);
        }
    }
    if extra.outcome == SourceOutcome::Partial || base.outcome == SourceOutcome::Partial {
        base.outcome = SourceOutcome::Partial;
    } else if extra.outcome == SourceOutcome::Complete {
        base.outcome = SourceOutcome::Complete;
    }
    if extra.outcome != SourceOutcome::NotPresent {
        base.warnings.extend(extra.warnings);
    }
}
fn read_json(path: &Path) -> Result<serde_json::Value, String> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(4 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 4 * 1024 * 1024 {
        return Err("metadata exceeds size limit".into());
    }
    let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes);
    serde_json::from_slice(bytes).map_err(|e| e.to_string())
}

fn field<'a>(v: &'a serde_json::Value, name: &str) -> Option<&'a str> {
    v.get(name)?
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn observation(v: &serde_json::Value) -> Result<Observation, String> {
    let id = field(v, "AppName").ok_or("missing AppName")?;
    let title = field(v, "DisplayName")
        .or_else(|| field(v, "VaultTitleText"))
        .unwrap_or(id);
    let location = PathBuf::from(field(v, "InstallLocation").ok_or("missing InstallLocation")?);
    if !location.is_absolute() {
        return Err("relative installation location".into());
    }
    let incomplete = v.get("bIsIncompleteInstall").and_then(|v| v.as_bool()) == Some(true);
    let status = if !location.is_dir() {
        InstallationStatus::Unavailable
    } else if incomplete {
        InstallationStatus::Incomplete
    } else {
        InstallationStatus::Installed
    };
    Ok(Observation {
        key: SourceKey {
            source: SourceKind::Epic,
            scope: "epic".into(),
            external_id: id.into(),
        },
        title: title.into(),
        path: Some(location),
        status,
        readiness: LaunchReadiness::RequiresLauncher,
        targets: vec![LaunchTarget::Epic(id.into())],
        related: None,
    })
}

/// Read both launcher indexes. Detailed .item metadata takes precedence over
/// LauncherInstalled.dat for the same AppName.
#[cfg(test)]
pub fn scan(dir: &Path, installed_file: &Path) -> ScanResult {
    scan_with_roots(dir, installed_file, &[])
}
fn scan_with_roots(dir: &Path, installed_file: &Path, roots: &[PathBuf]) -> ScanResult {
    let mut result = ScanResult {
        source: SourceKind::Epic,
        scope: "epic".into(),
        outcome: SourceOutcome::NotPresent,
        observations: vec![],
        warnings: vec![],
    };
    let mut records: BTreeMap<String, Observation> = BTreeMap::new();
    let mut found = false;
    let mut problem = false;
    let mut warn = |message: String| {
        problem = true;
        if result.warnings.len() < 32 {
            result.warnings.push(message);
        }
    };
    match fs::read_dir(dir) {
        Ok(entries) => {
            found = true;
            for entry in entries {
                let entry = match entry {
                    Ok(e) => e,
                    Err(e) => {
                        warn(format!("Cannot enumerate Epic manifests: {e}"));
                        continue;
                    }
                };
                let path = entry.path();
                if !path
                    .extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s.eq_ignore_ascii_case("item"))
                {
                    continue;
                }
                match read_json(&path).and_then(|v| observation(&v)) {
                    Ok(o) => {
                        records.insert(o.key.external_id.clone(), o);
                    }
                    Err(e) => warn(format!(
                        "Invalid Epic manifest {}: {e}",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    )),
                }
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => warn(format!("Cannot read Epic manifest directory: {e}")),
    }
    match read_json(installed_file) {
        Ok(v) => {
            found = true;
            if let Some(entries) = v.get("InstallationList").and_then(|v| v.as_array()) {
                for entry in entries {
                    match observation(entry) {
                        Ok(o) => {
                            records.entry(o.key.external_id.clone()).or_insert(o);
                        }
                        Err(e) => warn(format!("Invalid Epic installation index entry: {e}")),
                    }
                }
            } else {
                warn("Epic installation index lacks InstallationList".into());
            }
        }
        Err(_) if matches!(installed_file.try_exists(), Ok(false)) => {}
        Err(e) => warn(format!("Cannot read Epic installation index: {e}")),
    }
    for root in roots {
        let entries = match fs::read_dir(root) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                warn(format!(
                    "Cannot enumerate Epic game folder {}: {e}",
                    root.display()
                ));
                continue;
            }
        };
        for entry in entries.flatten() {
            let location = entry.path();
            let store = location.join(".egstore");
            let manifests = match fs::read_dir(&store) {
                Ok(e) => e,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => {
                    warn(format!(
                        "Cannot read Epic installation metadata at {}: {e}",
                        store.display()
                    ));
                    continue;
                }
            };
            let key = location.to_string_lossy().to_lowercase();
            if records.values().any(|o| {
                o.path
                    .as_ref()
                    .is_some_and(|p| p.to_string_lossy().to_lowercase() == key)
            }) {
                continue;
            }
            for manifest in manifests.flatten().map(|e| e.path()).filter(|p| {
                p.extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s.eq_ignore_ascii_case("manifest"))
            }) {
                match local_app_name(&manifest) {
                    Ok(id) => {
                        let title = location
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned();
                        records.entry(id.clone()).or_insert_with(|| Observation {
                            key: SourceKey {
                                source: SourceKind::Epic,
                                scope: "epic".into(),
                                external_id: id.clone(),
                            },
                            title,
                            path: Some(location.clone()),
                            status: InstallationStatus::Installed,
                            readiness: LaunchReadiness::RequiresLauncher,
                            targets: vec![LaunchTarget::Epic(id)],
                            related: None,
                        });
                        found = true;
                        warn(format!("Using local Epic manifest: {}", manifest.display()));
                        break;
                    }
                    Err(e) => warn(format!(
                        "Cannot read local Epic metadata {}: {e}",
                        manifest.display()
                    )),
                }
            }
        }
    }
    result.outcome = if problem {
        SourceOutcome::Partial
    } else if found {
        SourceOutcome::Complete
    } else {
        SourceOutcome::NotPresent
    };
    if !found && !problem {
        result.warnings.push(format!(
            "No Epic indexes at {} or {}; checked standard Epic game folders.",
            dir.display(),
            installed_file.display()
        ));
    }
    result.observations = records.into_values().collect();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::reconcile::Library;

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let root =
                std::env::temp_dir().join(format!("aio-epic-test-{}-{n}", std::process::id()));
            fs::create_dir_all(root.join("manifests")).unwrap();
            Self(root)
        }
        fn write(&self, item: bool, location: &Path) {
            let text = if item {
                include_str!("fixtures/fortnite.item")
            } else {
                include_str!("fixtures/launcher-installed.json")
            };
            let mut json: serde_json::Value =
                serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap();
            if item {
                json["InstallLocation"] = serde_json::json!(location);
                fs::write(
                    self.0.join("manifests/game.item"),
                    serde_json::to_vec(&json).unwrap(),
                )
                .unwrap();
            } else {
                json["InstallationList"][0]["InstallLocation"] = serde_json::json!(location);
                fs::write(
                    self.0.join("installed.dat"),
                    serde_json::to_vec(&json).unwrap(),
                )
                .unwrap();
            }
        }
        fn scan(&self) -> ScanResult {
            scan(&self.0.join("manifests"), &self.0.join("installed.dat"))
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn item_and_index_reconcile_without_duplicates() {
        let f = Fixture::new();
        let location = f.0.join("game");
        fs::create_dir(&location).unwrap();
        f.write(true, &location);
        f.write(false, &location);
        let result = f.scan();
        assert_eq!(result.outcome, SourceOutcome::Complete);
        assert_eq!(result.observations.len(), 1);
        let o = &result.observations[0];
        assert_eq!(o.key.external_id, "Fortnite");
        assert_eq!(o.path.as_ref(), Some(&location));
        assert_eq!(o.status, InstallationStatus::Installed);
        assert_eq!(o.targets, vec![LaunchTarget::Epic("Fortnite".into())]);
        let mut library = Library::default();
        library.apply(result);
        assert_eq!(library.games.len(), 1);
        assert_eq!(library.installations.len(), 1);
    }

    #[test]
    fn index_without_item_and_unavailable_directory() {
        let f = Fixture::new();
        let location = f.0.join("disconnected/game");
        f.write(false, &location);
        let result = f.scan();
        assert_eq!(result.observations.len(), 1);
        assert_eq!(result.observations[0].title, "Fortnite");
        assert_eq!(
            result.observations[0].status,
            InstallationStatus::Unavailable
        );
    }

    #[test]
    fn malformed_item_keeps_index_and_reports_warning() {
        let f = Fixture::new();
        f.write(false, &f.0);
        fs::write(f.0.join("manifests/broken.item"), b"{broken").unwrap();
        let result = f.scan();
        assert_eq!(result.outcome, SourceOutcome::Partial);
        assert_eq!(result.observations.len(), 1);
        assert!(!result.warnings.is_empty());
    }

    #[test]
    fn missing_title_and_bom_are_supported() {
        let f = Fixture::new();
        let mut bytes = vec![0xef, 0xbb, 0xbf];
        bytes.extend(
            serde_json::to_vec(&serde_json::json!({
                "AppName": "OtherGame", "InstallLocation": f.0
            }))
            .unwrap(),
        );
        fs::write(f.0.join("manifests/game.ITEM"), bytes).unwrap();
        let result = f.scan();
        assert_eq!(result.observations[0].title, "OtherGame");
    }
}

/// Read only the bounded metadata prefix of a local BuildPatch manifest.
/// Encrypted manifests are not supported.
fn local_app_name(path: &Path) -> Result<String, String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut header = [0u8; 41];
    file.read_exact(&mut header).map_err(|e| e.to_string())?;
    let word = |offset| u32::from_le_bytes(header[offset..offset + 4].try_into().unwrap());
    if word(0) != 0x44bec00c || header[36] & 2 != 0 {
        return Err("unsupported manifest header".into());
    }
    let size = word(4);
    if !(41..=4096).contains(&size) {
        return Err("invalid manifest header size".into());
    }
    file.seek(SeekFrom::Start(size.into()))
        .map_err(|e| e.to_string())?;
    let mut reader: Box<dyn Read> = if header[36] & 1 != 0 {
        Box::new(flate2::read::ZlibDecoder::new(file))
    } else {
        Box::new(file)
    };
    // ManifestMeta starts with size, version, feature level, file-data flag,
    // numeric app ID, then the AppName FString.
    let mut meta = [0u8; 18];
    reader.read_exact(&mut meta).map_err(|e| e.to_string())?;
    let len = i32::from_le_bytes(meta[14..18].try_into().unwrap());
    if len == 0 || !(-2048..=4096).contains(&len) {
        return Err("invalid AppName length".into());
    }
    let mut bytes = vec![
        0;
        if len < 0 {
            (-len * 2) as usize
        } else {
            len as usize
        }
    ];
    reader.read_exact(&mut bytes).map_err(|e| e.to_string())?;
    let name = if len < 0 {
        let words: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect();
        String::from_utf16(
            words
                .strip_suffix(&[0])
                .ok_or("invalid AppName terminator")?,
        )
        .map_err(|e| e.to_string())?
    } else {
        String::from_utf8(
            bytes
                .strip_suffix(&[0])
                .ok_or("invalid AppName terminator")?
                .to_vec(),
        )
        .map_err(|e| e.to_string())?
    };
    if name.is_empty()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    {
        return Err("invalid AppName".into());
    }
    Ok(name)
}

#[cfg(test)]
mod local_tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn local_compressed_manifest_recovers_real_app_name() {
        let root = std::env::temp_dir().join(format!("aio-epic-local-{}", std::process::id()));
        let store = root.join("Example/.egstore");
        fs::create_dir_all(&store).unwrap();
        let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut meta = [0u8; 18];
        meta[4] = 2;
        meta[14..18].copy_from_slice(&5i32.to_le_bytes());
        encoder.write_all(&meta).unwrap();
        encoder.write_all(b"AppX\0").unwrap();
        let body = encoder.finish().unwrap();
        let mut header = [0u8; 41];
        header[0..4].copy_from_slice(&0x44bec00cu32.to_le_bytes());
        header[4..8].copy_from_slice(&41u32.to_le_bytes());
        header[36] = 1;
        let mut bytes = header.to_vec();
        bytes.extend(body);
        fs::write(store.join("test.manifest"), bytes).unwrap();
        let result = scan_with_roots(
            &root.join("missing"),
            &root.join("missing.dat"),
            &[root.clone()],
        );
        assert_eq!(result.observations.len(), 1);
        assert_eq!(result.observations[0].key.external_id, "AppX");
        assert_eq!(result.observations[0].status, InstallationStatus::Installed);
        let _ = fs::remove_dir_all(root);
    }
}

#[cfg(test)]
mod per_user_tests {
    use super::*;

    #[test]
    fn detects_per_user_launcher_without_machine_installation() {
        let root = std::env::temp_dir().join(format!("aio-epic-user-{}", std::process::id()));
        let local = root.join("local");
        let machine = root.join("machine");
        let paths = launcher_paths(Some(&local), Some(&machine));
        assert_eq!(
            paths[0],
            local.join("Epic Games/Launcher/EpicGamesLauncher.exe")
        );
        assert!(!paths.iter().any(|p| p.is_file()));
        fs::create_dir_all(paths[0].parent().unwrap()).unwrap();
        fs::write(&paths[0], b"fixture").unwrap();
        assert!(paths.iter().any(|p| p.is_file()));
        assert!(!paths[1].is_file());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn includes_shared_and_per_user_metadata_locations() {
        let shared = Path::new("shared");
        let local = Path::new("local");
        let paths = metadata_paths(Some(shared), Some(local));
        assert_eq!(
            paths[0].1,
            shared.join("Epic/UnrealEngineLauncher/LauncherInstalled.dat")
        );
        assert_eq!(
            paths[1].0,
            local.join("Epic/EpicGamesLauncher/Data/Manifests")
        );
        assert_eq!(paths[2].0, local.join("Epic Games/Launcher/Data/Manifests"));
    }
}

/// Epic's protocol supports a URL-encoded installation directory as the app
/// selector when the full sandbox/catalog/artifact tuple is unavailable.
pub fn launch_uri(path: &str) -> Result<String, String> {
    let bytes = path.as_bytes();
    let drive_path = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/');
    let unc_path =
        path.starts_with(r"\\") && path[2..].split('\\').filter(|s| !s.is_empty()).count() >= 2;
    if (!drive_path && !unc_path) || path.chars().any(char::is_control) {
        return Err("Epic installation location is missing or invalid. Rescan the library.".into());
    }
    let mut encoded = String::new();
    for byte in bytes {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(byte) {
            encoded.push(*byte as char);
        } else {
            use std::fmt::Write;
            write!(&mut encoded, "%{byte:02X}").unwrap();
        }
    }
    Ok(format!(
        "com.epicgames.launcher://apps/{encoded}?action=launch&silent=true"
    ))
}

#[cfg(test)]
mod launch_tests {
    use super::*;

    #[test]
    fn documented_game_specific_uri_for_fortnite_location() {
        assert_eq!(
            launch_uri(r"C:\Program Files\Epic Games\Fortnite").unwrap(),
            "com.epicgames.launcher://apps/C%3A%5CProgram%20Files%5CEpic%20Games%5CFortnite?action=launch&silent=true"
        );
    }

    #[test]
    fn rejects_missing_or_relative_locations_and_encodes_reserved_characters() {
        for path in ["", "Fortnite", r"C:relative", "C:\\bad\npath"] {
            assert!(launch_uri(path).is_err());
        }
        assert!(launch_uri(r"D:\Games\A&B").unwrap().contains("A%26B"));
    }
}
