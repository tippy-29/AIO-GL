use std::{fs, path::PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Theme {
    Dark,
    Light,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Settings {
    pub theme: Theme,
    pub confirm_exit: bool,
    pub compact: bool,
    pub animations: bool,
    pub remember_page: bool,
    pub last_page: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            confirm_exit: false,
            compact: false,
            animations: true,
            remember_page: false,
            last_page: 0,
        }
    }
}

impl Settings {
    fn path() -> Option<PathBuf> {
        #[cfg(windows)]
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        #[cfg(not(windows))]
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
        base.map(|p| p.join("AioGl").join("settings.ini"))
    }
    pub fn load() -> Self {
        let mut settings = Self::default();
        let Some(contents) = Self::path().and_then(|p| fs::read_to_string(p).ok()) else {
            return settings;
        };
        for line in contents.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "theme" => {
                    settings.theme = if value == "light" {
                        Theme::Light
                    } else {
                        Theme::Dark
                    }
                }
                "confirm_exit" => settings.confirm_exit = value == "true",
                "compact" => settings.compact = value == "true",
                "animations" => settings.animations = value == "true",
                "remember_page" => settings.remember_page = value == "true",
                "last_page" => settings.last_page = value.parse::<usize>().unwrap_or(0),
                _ => {}
            }
        }
        settings
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::path().ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "Configuration directory unavailable",
            )
        })?;
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, format!("theme={}\nconfirm_exit={}\ncompact={}\nanimations={}\nremember_page={}\nlast_page={}\n",
            if self.theme == Theme::Dark { "dark" } else { "light" },
            self.confirm_exit, self.compact, self.animations, self.remember_page, self.last_page))
    }
}
