use super::{detector::*, model::*};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

const LIMIT: u64 = 4 * 1024 * 1024;
const SCOPE: &str = "steam";

#[derive(Debug)]
enum Value {
    Text(String),
    Map(BTreeMap<String, Value>),
}

impl Value {
    fn text(&self) -> Option<&str> {
        match self {
            Self::Text(s) => Some(s),
            _ => None,
        }
    }
    fn map(&self) -> Option<&BTreeMap<String, Value>> {
        match self {
            Self::Map(m) => Some(m),
            _ => None,
        }
    }
}

// KeyValues subset used by Steam's local library and app manifests.
// Bound depth and input size; reject malformed input rather than guessing.
fn parse(input: &str) -> Result<Value, &'static str> {
    fn token(
        chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    ) -> Result<Option<String>, &'static str> {
        loop {
            while chars
                .peek()
                .is_some_and(|c| c.is_whitespace() || *c == '\u{feff}')
            {
                chars.next();
            }
            if chars.peek() != Some(&'/') {
                break;
            }
            chars.next();
            if chars.next() != Some('/') {
                return Err("unexpected slash");
            }
            for c in chars.by_ref() {
                if c == '\n' {
                    break;
                }
            }
        }
        let Some(c) = chars.next() else {
            return Ok(None);
        };
        if c == '{' || c == '}' {
            return Ok(Some(c.to_string()));
        }
        if c != '"' {
            return Err("expected quoted token");
        }
        let mut s = String::new();
        while let Some(c) = chars.next() {
            match c {
                '"' => return Ok(Some(s)),
                '\\' => match chars.next().ok_or("unfinished escape")? {
                    '\\' => s.push('\\'),
                    '"' => s.push('"'),
                    other => {
                        s.push('\\');
                        s.push(other);
                    }
                },
                _ => s.push(c),
            }
        }
        Err("unterminated string")
    }
    fn object(
        chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
        depth: usize,
    ) -> Result<BTreeMap<String, Value>, &'static str> {
        if depth > 32 {
            return Err("nesting limit");
        }
        let mut map = BTreeMap::new();
        loop {
            let Some(key) = token(chars)? else {
                return if depth == 0 {
                    Ok(map)
                } else {
                    Err("missing closing brace")
                };
            };
            if key == "}" {
                return if depth > 0 {
                    Ok(map)
                } else {
                    Err("unexpected closing brace")
                };
            }
            if key == "{" {
                return Err("unexpected opening brace");
            }
            let value = token(chars)?.ok_or("missing value")?;
            let value = match value.as_str() {
                "{" => Value::Map(object(chars, depth + 1)?),
                "}" => return Err("missing value"),
                _ => Value::Text(value),
            };
            map.insert(key.to_ascii_lowercase(), value);
        }
    }
    object(&mut input.chars().peekable(), 0).map(Value::Map)
}

fn read_vdf(path: &Path) -> Result<Value, String> {
    let mut data = String::new();
    fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(LIMIT + 1)
        .read_to_string(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() as u64 > LIMIT {
        return Err("metadata exceeds size limit".into());
    }
    parse(&data).map_err(str::to_owned)
}

#[derive(Default)]
pub struct SteamDetector;

impl SteamDetector {
    /// Supply explicit roots for tests or custom installations.
    pub fn scan_roots(roots: Vec<PathBuf>) -> ScanResult {
        let mut result = ScanResult {
            source: SourceKind::Steam,
            scope: SCOPE.into(),
            outcome: SourceOutcome::Complete,
            observations: Vec::new(),
            warnings: Vec::new(),
        };
        let mut libraries = BTreeSet::new();
        let mut found = false;
        for root in roots {
            let steamapps = root.join("steamapps");
            match fs::metadata(&steamapps) {
                Ok(m) if m.is_dir() => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                _ => {
                    warn(&mut result, "Cannot access Steam root");
                    continue;
                }
            }
            found = true;
            libraries.insert(fs::canonicalize(&steamapps).unwrap_or(steamapps.clone()));
            let folders = steamapps.join("libraryfolders.vdf");
            match fs::metadata(&folders) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    warn(&mut result, "Steam library list missing");
                }
                _ => match read_vdf(&folders) {
                    Ok(v) => {
                        let entries = v
                            .map()
                            .and_then(|m| m.get("libraryfolders"))
                            .and_then(Value::map);
                        if let Some(entries) = entries {
                            for (index, entry) in entries {
                                if index.parse::<u32>().is_err() {
                                    continue;
                                }
                                let path =
                                    entry.text().or_else(|| entry.map()?.get("path")?.text());
                                if let Some(path) = path {
                                    let library = PathBuf::from(path).join("steamapps");
                                    if !Path::new(path).is_absolute() {
                                        warn(&mut result, "Relative Steam library path");
                                    } else {
                                        libraries
                                            .insert(fs::canonicalize(&library).unwrap_or(library));
                                    }
                                } else {
                                    warn(&mut result, "Invalid Steam library entry");
                                }
                            }
                        } else {
                            warn(&mut result, "Invalid Steam library list");
                        }
                    }
                    Err(_) => warn(&mut result, "Cannot parse Steam library list"),
                },
            }
        }
        if !found && result.warnings.is_empty() {
            result.outcome = SourceOutcome::NotPresent;
            return result;
        }
        let mut first: BTreeMap<String, SourceKey> = BTreeMap::new();
        for library in libraries {
            let entries = match fs::read_dir(&library) {
                Ok(e) => e,
                Err(_) => {
                    warn(&mut result, "Steam library inaccessible");
                    continue;
                }
            };
            for entry in entries {
                let entry = match entry {
                    Ok(e) => e,
                    Err(_) => {
                        warn(&mut result, "Cannot enumerate Steam library");
                        continue;
                    }
                };
                let name = entry.file_name();
                let name = name.to_string_lossy();
                let Some(id) = name
                    .strip_prefix("appmanifest_")
                    .and_then(|s| s.strip_suffix(".acf"))
                else {
                    continue;
                };
                if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
                    warn(&mut result, "Invalid Steam manifest filename");
                    continue;
                }
                let manifest = match read_vdf(&entry.path()) {
                    Ok(v) => v,
                    Err(_) => {
                        warn(&mut result, "Unreadable Steam manifest");
                        continue;
                    }
                };
                let Some(app) = manifest
                    .map()
                    .and_then(|m| m.get("appstate"))
                    .and_then(Value::map)
                else {
                    warn(&mut result, "Missing Steam AppState");
                    continue;
                };
                let field = |key: &str| app.get(key).and_then(Value::text);
                if field("appid") != Some(id) {
                    warn(&mut result, "Steam App ID mismatch");
                    continue;
                }
                let Some(title) = field("name").filter(|s| !s.trim().is_empty()) else {
                    warn(&mut result, "Steam manifest missing name");
                    continue;
                };
                let Some(dir) = field("installdir").filter(|s| safe_component(s)) else {
                    warn(&mut result, "Invalid Steam installation directory");
                    continue;
                };
                let path = library.join("common").join(dir);
                let status = match fs::metadata(&path) {
                    Ok(m) if m.is_dir() => {
                        if field("stateflags").and_then(|s| s.parse::<u32>().ok()) == Some(4) {
                            InstallationStatus::Installed
                        } else {
                            InstallationStatus::Incomplete
                        }
                    }
                    _ => InstallationStatus::Unavailable,
                };
                // Include the library in the key so the same App ID can exist in two libraries.
                let key = SourceKey {
                    source: SourceKind::Steam,
                    scope: SCOPE.into(),
                    external_id: format!(
                        "{}:{}:{}",
                        id,
                        library.to_string_lossy().len(),
                        library.display()
                    ),
                };
                let related = first.get(id).cloned();
                first.entry(id.into()).or_insert_with(|| key.clone());
                result.observations.push(Observation {
                    key,
                    title: title.into(),
                    path: Some(path),
                    status,
                    readiness: if status == InstallationStatus::Unavailable {
                        LaunchReadiness::Unavailable
                    } else {
                        LaunchReadiness::RequiresLauncher
                    },
                    targets: vec![LaunchTarget::Steam(id.into())],
                    related,
                });
            }
        }
        result
    }
}

fn safe_component(s: &str) -> bool {
    !s.is_empty() && s != "." && s != ".." && !s.contains(['/', '\\', ':'])
}

fn warn(result: &mut ScanResult, message: &str) {
    result.outcome = SourceOutcome::Partial;
    if result.warnings.len() < 32 {
        result.warnings.push(message.into());
    }
}

impl Detector for SteamDetector {
    fn scan(&self) -> ScanResult {
        Self::scan_roots(platform_roots())
    }
}

pub fn installed() -> bool {
    platform_roots()
        .iter()
        .any(|p| p.join("steamapps").is_dir())
}
#[cfg(windows)]
pub(crate) fn platform_roots() -> Vec<PathBuf> {
    use winreg::{
        enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY},
        RegKey,
    };
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let mut roots = Vec::new();
    for view in [KEY_WOW64_32KEY, KEY_WOW64_64KEY] {
        if let Ok(key) = hkcu.open_subkey_with_flags(r"Software\Valve\Steam", KEY_READ | view) {
            if let Ok(path) = key.get_value::<String, _>("SteamPath") {
                roots.push(PathBuf::from(path));
            }
        }
    }
    roots
}

#[cfg(target_os = "linux")]
pub(crate) fn platform_roots() -> Vec<PathBuf> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return vec![];
    };
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".local/share"));
    vec![
        data.join("Steam"),
        home.join(".steam/steam"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
    ]
}

#[cfg(not(any(windows, target_os = "linux")))]
pub(crate) fn platform_roots() -> Vec<PathBuf> {
    vec![]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "aio-gl-steam-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(path.join("steamapps/common")).unwrap();
            Self(path)
        }
        fn write(&self, name: &str, content: &str) {
            fs::write(self.0.join("steamapps").join(name), content).unwrap();
        }
        fn manifest(&self, id: &str, flags: &str) {
            fs::create_dir_all(self.0.join("steamapps/common/Example")).unwrap();
            self.write(&format!("appmanifest_{id}.acf"),
                &format!(r#""AppState" {{ "appid" "{id}" "name" "Example" "installdir" "Example" "StateFlags" "{flags}" }}"#));
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn multiple_libraries_preserve_app_id_and_instances() {
        let a = Fixture::new();
        let b = Fixture::new();
        let escaped =
            b.0.to_string_lossy()
                .replace('\\', "\\\\")
                .replace('"', "\\\"");
        a.write(
            "libraryfolders.vdf",
            &format!(r#""libraryfolders" {{ "1" {{ "path" "{escaped}" }} }}"#),
        );
        a.manifest("42", "4");
        b.manifest("42", "4");
        let result = SteamDetector::scan_roots(vec![a.0.clone()]);
        assert_eq!(result.outcome, SourceOutcome::Complete);
        assert_eq!(result.observations.len(), 2);
        assert!(result
            .observations
            .iter()
            .all(|o| o.targets == vec![LaunchTarget::Steam("42".into())]));
        let mut library = crate::discovery::reconcile::Library::default();
        library.apply(result);
        assert_eq!(library.games.len(), 1);
        assert_eq!(library.installations.len(), 2);
    }

    #[test]
    fn malformed_and_incomplete_metadata_are_safe() {
        let a = Fixture::new();
        a.write("libraryfolders.vdf", r#""libraryfolders" {}"#);
        a.manifest("7", "2");
        a.write("appmanifest_8.acf", r#""AppState" { "appid" "8""#);
        let result = SteamDetector::scan_roots(vec![a.0.clone()]);
        assert_eq!(result.outcome, SourceOutcome::Partial);
        assert_eq!(result.observations.len(), 1);
        assert_eq!(
            result.observations[0].status,
            InstallationStatus::Incomplete
        );
    }

    #[test]
    fn missing_library_is_partial_and_missing_root_is_normal() {
        let a = Fixture::new();
        let missing = a.0.join("missing").to_string_lossy().replace('\\', "\\\\");
        a.write(
            "libraryfolders.vdf",
            &format!(r#""libraryfolders" {{ "1" {{ "path" "{missing}" }} }}"#),
        );
        assert_eq!(
            SteamDetector::scan_roots(vec![a.0.clone()]).outcome,
            SourceOutcome::Partial
        );
        assert_eq!(
            SteamDetector::scan_roots(vec![a.0.join("absent")]).outcome,
            SourceOutcome::NotPresent
        );
    }

    #[test]
    fn reject_traversal_and_excessive_nesting() {
        assert!(!safe_component("../outside"));
        assert!(!safe_component(r"..\outside"));
        assert!(parse(&format!("{}{}", r#""x" {"#.repeat(40), "}".repeat(40))).is_err());
    }
}
