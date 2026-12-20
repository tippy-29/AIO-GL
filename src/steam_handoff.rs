use crate::discovery::{model::*, reconcile::Library};
use std::sync::mpsc::{self, Receiver, TryRecvError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Play,
    Install,
    EpicPlay,
    GogPlay,
    LutrisPlay,
    CustomPlay,
}

pub fn request_for(library: &Library, game: &GameId) -> Result<(Action, String), String> {
    let mut candidates = library
        .installations
        .values()
        .filter(|i| &i.game_id == game);
    let installation = candidates
        .clone()
        .find(|i| {
            i.status == InstallationStatus::Installed
                && i.targets
                    .iter()
                    .any(|t| matches!(t, LaunchTarget::Steam(_)))
        })
        .or_else(|| {
            candidates.find(|i| {
                i.status == InstallationStatus::Uninstalled
                    && i.targets
                        .iter()
                        .any(|t| matches!(t, LaunchTarget::Steam(_)))
            })
        })
        .ok_or_else(|| {
            let status = library.installations.values().find(|i| {
                &i.game_id == game
                    && i.targets
                        .iter()
                        .any(|t| matches!(t, LaunchTarget::Steam(_)))
            });
            match status.map(|i| i.status) {
                Some(InstallationStatus::Incomplete) => {
                    "Steam installation is incomplete. Check Steam before playing."
                }
                Some(InstallationStatus::Unavailable) => {
                    "Steam installation is unavailable. Check the drive and rescan."
                }
                _ => "Missing Steam App ID or no confirmed Steam installation.",
            }
        })?;
    let action = match installation.status {
        InstallationStatus::Installed => Action::Play,
        InstallationStatus::Uninstalled => Action::Install,
        _ => return Err("Installation is unavailable.".into()),
    };
    let id = installation
        .targets
        .iter()
        .find_map(|t| match t {
            LaunchTarget::Steam(id) => Some(id.as_str()),
            _ => None,
        })
        .ok_or("Missing Steam App ID.")?;
    Ok((action, uri(action, id)?))
}

pub fn uri(action: Action, id: &str) -> Result<String, String> {
    if id.is_empty()
        || !id.bytes().all(|b| b.is_ascii_digit())
        || id.parse::<u32>().ok().filter(|n| *n != 0).is_none()
    {
        return Err("Missing or invalid Steam App ID.".into());
    }
    Ok(format!(
        "steam://{}/{}",
        match action {
            Action::Play => "rungameid",
            Action::Install => "install",
            Action::EpicPlay | Action::GogPlay | Action::LutrisPlay | Action::CustomPlay =>
                return Err("GOG does not use Steam URIs.".into()),
        },
        id
    ))
}

#[cfg(windows)]
pub fn handoff(uri: &str) -> Result<(), String> {
    use std::{ffi::OsStr, os::windows::ffi::OsStrExt, ptr};
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: *mut std::ffi::c_void,
            operation: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show: i32,
        ) -> *mut std::ffi::c_void;
    }
    let file: Vec<u16> = OsStr::new(uri).encode_wide().chain(Some(0)).collect();
    let open: Vec<u16> = OsStr::new("open").encode_wide().chain(Some(0)).collect();
    // Both NUL-terminated strings remain alive for the call.
    let result = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            open.as_ptr(),
            file.as_ptr(),
            ptr::null(),
            ptr::null(),
            1,
        )
    } as usize;
    if result > 32 {
        Ok(())
    } else {
        Err(format!("URI handoff failed (Windows code {result}). Check that the launcher is installed and registered."))
    }
}

#[cfg(target_os = "linux")]
pub fn handoff(uri: &str) -> Result<(), String> {
    let status = std::process::Command::new("xdg-open")
        .arg(uri)
        .status()
        .map_err(|e| format!("Steam URI handler unavailable: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("Steam request failed. Check that Steam handles steam:// links.".into())
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn handoff(_: &str) -> Result<(), String> {
    Err("Steam handoff is unsupported on this platform.".into())
}
#[derive(Default)]
pub struct Handoff {
    receiver: Option<Receiver<Result<Option<std::process::Child>, String>>>,
    pending_game: Option<GameId>,
    children: std::collections::BTreeMap<GameId, std::process::Child>,
    next_process_check: Option<std::time::Instant>,
    epic_request: bool,
    pub message: Option<String>,
}

impl Handoff {
    pub fn start(
        &mut self,
        game: GameId,
        request: Result<(Action, String), String>,
        ctx: &eframe::egui::Context,
    ) {
        if self.receiver.is_some() {
            return;
        }
        let (action, uri) = match request {
            Ok(r) => r,
            Err(e) => {
                self.message = Some(e);
                return;
            }
        };
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        match std::thread::Builder::new()
            .name("steam-handoff".into())
            .spawn(move || {
                let result = if action == Action::CustomPlay {
                    crate::platforms::custom::launch(&uri).map(Some)
                } else if action == Action::LutrisPlay {
                    crate::platforms::lutris::launch(&uri).map(|()| None)
                } else if action == Action::GogPlay {
                    crate::platforms::gog::launch(&uri).map(|()| None)
                } else {
                    handoff(&uri).map(|()| None)
                };
                let _ = tx.send(result);
                ctx.request_repaint();
            }) {
            Ok(_) => {
                self.epic_request = action == Action::EpicPlay;
                self.pending_game = Some(game);
                self.receiver = Some(rx);
                self.message = Some(format!("Sending {action:?} request to launcher..."));
            }
            Err(e) => self.message = Some(format!("Could not start Steam request: {e}")),
        }
    }

    pub fn poll(&mut self, ctx: &eframe::egui::Context) {
        if !self.children.is_empty() {
            let now = std::time::Instant::now();
            let interval = std::time::Duration::from_secs(1);
            if self.next_process_check.is_none_or(|next| now >= next) {
                let mut exited = false;
                let mut failed = false;
                self.children.retain(|_, child| match child.try_wait() {
                    Ok(None) => true,
                    Ok(Some(_)) => {
                        exited = true;
                        false
                    }
                    Err(_) => {
                        failed = true;
                        false
                    }
                });
                if failed {
                    self.message = Some("Game process tracking became unavailable.".into());
                } else if exited {
                    self.message = Some("A directly launched game exited.".into());
                }
                self.next_process_check = Some(now + interval);
            }
            if !self.children.is_empty() {
                ctx.request_repaint_after(
                    self.next_process_check
                        .unwrap_or(now)
                        .saturating_duration_since(now),
                );
            }
        }
        let Some(rx) = &self.receiver else { return };
        let result = match rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("Steam handoff stopped unexpectedly.".into()),
        };
        self.receiver = None;
        self.message = Some(match result {
            Ok(Some(child)) => {
                if let Some(id) = self.pending_game.take() { self.children.insert(id, child);
                    self.next_process_check = None; }
                ctx.request_repaint_after(std::time::Duration::from_secs(1));
                "Custom game started.".into()
            }
            Ok(None) if self.epic_request => "Epic launch request sent. Game startup is unconfirmed. If it does not start, open Epic and check sign-in and the game installation.".into(),
            Ok(None) => "Request handed to the launcher handler.".into(),
            Err(e) => e,
        });
    }
    pub fn running(&self) -> impl Iterator<Item = &GameId> {
        self.children.keys()
    }

    // Only a process handle returned by our own direct spawn can be terminated.
    pub fn quit(&mut self, id: &GameId) {
        let Some(child) = self.children.get_mut(id) else {
            return;
        };
        match child.try_wait() {
            Ok(Some(_)) => {
                self.children.remove(id);
                self.message = Some("Game already closed.".into());
            }
            Ok(None) => match child.kill() {
                Ok(()) => {
                    let _ = child.wait();
                    self.children.remove(id);
                    self.message = Some("Custom game closed.".into());
                }
                Err(e) => self.message = Some(format!("Could not close the game: {e}")),
            },
            Err(e) => self.message = Some(format!("Could not verify the game process: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uri_validation() {
        assert_eq!(uri(Action::Play, "42").unwrap(), "steam://rungameid/42");
        assert_eq!(uri(Action::Install, "42").unwrap(), "steam://install/42");
        for id in ["", "0", "-1", "abc", "42/extra", "4294967296"] {
            assert!(uri(Action::Play, id).is_err());
        }
    }
    #[test]
    fn state_and_id_selection() {
        use crate::discovery::detector::Observation;
        let mut library = Library::default();
        library.add_manual(Observation {
            key: SourceKey {
                source: SourceKind::Manual,
                scope: "test".into(),
                external_id: "1".into(),
            },
            title: "Example".into(),
            path: Some("example".into()),
            status: InstallationStatus::Installed,
            readiness: LaunchReadiness::RequiresLauncher,
            targets: vec![LaunchTarget::Steam("42".into())],
            related: None,
        });
        let game = library.games.keys().next().unwrap().clone();
        assert_eq!(request_for(&library, &game).unwrap().0, Action::Play);
        let installation = library.installations.values_mut().next().unwrap();
        installation.status = InstallationStatus::Uninstalled;
        assert_eq!(request_for(&library, &game).unwrap().0, Action::Install);
        library.installations.values_mut().next().unwrap().status = InstallationStatus::Unavailable;
        assert!(request_for(&library, &game).is_err());
        let installation = library.installations.values_mut().next().unwrap();
        installation.status = InstallationStatus::Installed;
        installation.targets = vec![LaunchTarget::Steam("invalid".into())];
        assert!(request_for(&library, &game).is_err());
    }
}

#[cfg(test)]
mod owned_process_tests {
    use super::*;

    #[test]
    #[ignore = "subprocess fixture"]
    fn child_fixture() {
        std::thread::sleep(std::time::Duration::from_secs(30));
    }

    #[test]
    fn quit_only_terminates_an_owned_child() {
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "steam_handoff::owned_process_tests::child_fixture",
                "--ignored",
            ])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let id = GameId("owned-test".into());
        let mut handoff = Handoff::default();
        handoff.children.insert(id.clone(), child);
        let was_running = handoff.running().any(|g| g == &id);
        handoff.quit(&id);
        assert!(was_running);
        assert!(!handoff.running().any(|g| g == &id));
        assert_eq!(handoff.message.as_deref(), Some("Custom game closed."));
        handoff.quit(&GameId("unowned".into()));
        assert_eq!(handoff.message.as_deref(), Some("Custom game closed."));
    }
}
