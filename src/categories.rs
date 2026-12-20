use crate::discovery::{cache, model::GameId};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

#[derive(Default, Serialize, Deserialize)]
pub struct Categories {
    pub names: BTreeMap<u64, String>,
    pub assignments: BTreeMap<GameId, BTreeSet<u64>>,
    next_id: u64,
    #[serde(default)]
    pub collapsed: BTreeMap<String, bool>,
}

impl Categories {
    fn path() -> Option<PathBuf> {
        cache::path().map(|p| p.with_file_name("categories.json"))
    }
    pub fn load() -> Result<Self, String> {
        let path = Self::path().ok_or("Category storage unavailable")?;
        match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.to_string()),
        }
    }
    pub fn save(&self) -> Result<(), String> {
        let path = Self::path().ok_or("Category storage unavailable")?;
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        std::fs::write(&temp, bytes).map_err(|e| e.to_string())?;
        std::fs::rename(temp, path).map_err(|e| e.to_string())
    }
    pub fn create(&mut self, name: &str) {
        let name = name.trim();
        if name.is_empty() || self.names.values().any(|n| n.eq_ignore_ascii_case(name)) {
            return;
        }
        self.next_id = self
            .next_id
            .max(self.names.keys().next_back().copied().unwrap_or(0))
            + 1;
        self.names.insert(self.next_id, name.into());
    }
    pub fn rename(&mut self, id: u64, name: &str) {
        let name = name.trim();
        if !name.is_empty()
            && !self
                .names
                .iter()
                .any(|(k, n)| *k != id && n.eq_ignore_ascii_case(name))
        {
            if let Some(n) = self.names.get_mut(&id) {
                *n = name.into();
            }
        }
    }
    pub fn delete(&mut self, id: u64) {
        self.names.remove(&id);
        for set in self.assignments.values_mut() {
            set.remove(&id);
        }
    }
    pub fn toggle(&mut self, game: &GameId, id: u64) {
        if !self.names.contains_key(&id) {
            return;
        }
        let set = self.assignments.entry(game.clone()).or_default();
        if !set.remove(&id) {
            set.insert(id);
        }
    }
    pub fn matches(&self, game: &GameId, category: Option<u64>) -> bool {
        category.is_none_or(|id| self.assignments.get(game).is_some_and(|s| s.contains(&id)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn category_lifecycle_and_roundtrip() {
        let mut c = Categories::default();
        let game = GameId("game".into());
        c.create("Favorites");
        c.create("Co-op");
        c.toggle(&game, 1);
        c.toggle(&game, 2);
        c.rename(1, "Favorites renamed");
        c.collapsed.insert("platform:Steam".into(), true);
        let mut c: Categories = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
        assert!(c.collapsed["platform:Steam"]);
        assert!(c.matches(&game, Some(1)) && c.matches(&game, Some(2)));
        c.delete(1);
        assert!(!c.matches(&game, Some(1)));
        assert!(c.matches(&game, Some(2)));
        assert!(c.matches(&game, None));
    }
}
