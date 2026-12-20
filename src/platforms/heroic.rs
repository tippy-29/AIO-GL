use super::{Availability, Platform};
use crate::discovery::{detector::*, model::*};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub struct Heroic;
impl Platform for Heroic {
    fn kind(&self) -> SourceKind {
        SourceKind::Heroic
    }
    fn availability(&self) -> Availability {
        if roots().iter().any(|p| p.exists()) {
            Availability::Unknown
        } else {
            Availability::Missing
        }
    }
    fn discover(&self) -> Option<ScanResult> {
        let mut result = ScanResult {
            source: SourceKind::Heroic,
            scope: "heroic".into(),
            outcome: SourceOutcome::NotPresent,
            observations: vec![],
            warnings: vec![],
        };
        for root in roots() {
            for (runner, file) in [
                (
                    "legendary",
                    root.join("legendaryConfig/legendary/installed.json"),
                ),
                ("gog", root.join("gog_store/installed.json")),
                ("nile", root.join("nileConfig/nile/installed.json")),
            ] {
                if !file.exists() {
                    continue;
                }
                if result.outcome != SourceOutcome::Partial {
                    result.outcome = SourceOutcome::Complete;
                }
                if read(&file, runner, &mut result.observations).is_err() {
                    result.outcome = SourceOutcome::Partial;
                    result.warnings.push("Invalid Heroic metadata".into());
                }
            }
        }
        Some(result)
    }
}

fn roots() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA")
            .map(|p| vec![PathBuf::from(p).join("heroic")])
            .unwrap_or_default()
    }
    #[cfg(target_os = "linux")]
    {
        let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
            return vec![];
        };
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".config"));
        vec![
            config.join("heroic"),
            home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic"),
        ]
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        vec![]
    }
}

fn read(path: &Path, runner: &str, out: &mut Vec<Observation>) -> Result<(), ()> {
    use std::io::Read;
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|_| ())?
        .take(4 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ())?;
    if bytes.len() > 4 * 1024 * 1024 {
        return Err(());
    }
    let json: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| ())?;
    let entries: Vec<(String, &serde_json::Value)> =
        if let Some(array) = json.get("installed").and_then(|v| v.as_array()) {
            array
                .iter()
                .filter_map(|v| Some((v.get("appName")?.as_str()?.into(), v)))
                .collect()
        } else if let Some(map) = json.as_object() {
            map.iter().map(|(id, v)| (id.clone(), v)).collect()
        } else {
            return Err(());
        };
    for (id, v) in entries {
        let title = v
            .get("title")
            .or_else(|| v.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or(&id);
        let path = v
            .get("install_path")
            .or_else(|| v.get("installPath"))
            .and_then(|v| v.as_str())
            .map(PathBuf::from);
        let status = if path.as_ref().is_some_and(|p| p.is_dir()) {
            InstallationStatus::Installed
        } else {
            InstallationStatus::Unavailable
        };
        out.push(Observation {
            key: SourceKey {
                source: SourceKind::Heroic,
                scope: "heroic".into(),
                external_id: format!("{runner}:{id}"),
            },
            title: title.into(),
            path,
            status,
            readiness: LaunchReadiness::RequiresLauncher,
            targets: vec![LaunchTarget::Heroic {
                runner: runner.into(),
                app_id: id,
            }],
            related: None,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_installed_epic_records() {
        let path = std::env::temp_dir().join(format!("aio-heroic-{}.json", std::process::id()));
        std::fs::write(
            &path,
            r#"{"ExampleApp":{"title":"Example","install_path":"missing-example"}}"#,
        )
        .unwrap();
        let mut records = vec![];
        let result = read(&path, "legendary", &mut records);
        let _ = std::fs::remove_file(path);
        result.unwrap();
        assert_eq!(records[0].title, "Example");
        assert!(
            matches!(&records[0].targets[0], LaunchTarget::Heroic { runner, app_id }
            if runner == "legendary" && app_id == "ExampleApp")
        );
        assert_eq!(records[0].status, InstallationStatus::Unavailable);
    }
}
