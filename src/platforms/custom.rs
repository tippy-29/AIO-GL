use super::{Availability, Platform};
use crate::discovery::{detector::ScanResult, model::*};

pub struct Custom;
impl Platform for Custom {
    fn kind(&self) -> SourceKind {
        SourceKind::Manual
    }
    fn availability(&self) -> Availability {
        Availability::Installed
    }
    fn discover(&self) -> Option<ScanResult> {
        None
    }
}

pub fn launch(data: &str) -> Result<std::process::Child, String> {
    let target: LaunchTarget =
        serde_json::from_str(data).map_err(|_| "Invalid custom game configuration.")?;
    let LaunchTarget::Executable {
        path,
        arguments,
        working_directory,
    } = target
    else {
        return Err("Invalid custom executable target.".into());
    };
    if !path.is_absolute() || !path.is_file() {
        return Err("Custom executable is missing.".into());
    }
    if let (Ok(target), Ok(current)) = (
        path.canonicalize(),
        std::env::current_exe().and_then(|p| p.canonicalize()),
    ) {
        if target == current {
            return Err("AIO GL cannot launch itself as a game.".into());
        }
    }
    let mut cmd = std::process::Command::new(&path);
    cmd.args(arguments);
    if let Some(dir) = working_directory {
        cmd.current_dir(dir);
    } else if let Some(dir) = path.parent() {
        cmd.current_dir(dir);
    }
    cmd.spawn()
        .map_err(|e| format!("Custom game could not start: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_custom_target_is_rejected_without_launching() {
        assert!(launch("not json").is_err());
        assert!(launch(
            r#"{"Executable":{"path":"relative","arguments":[],"working_directory":null}}"#
        )
        .is_err());
    }
}
