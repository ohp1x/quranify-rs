//! Favorites and recently played — local metadata only (no URLs/audio).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::paths::config_dir;

pub const MAX_RECENT: usize = 40;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LibItem {
    pub kind: String,
    pub id: Value,
    #[serde(default)]
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub played: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surah: Option<u32>,
}

impl LibItem {
    pub fn key(&self) -> String {
        fav_key(&self.kind, &self.id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Library {
    #[serde(default)]
    pub favorites: Vec<LibItem>,
    #[serde(default)]
    pub recent: Vec<LibItem>,
}

pub fn fav_key(kind: &str, id: &Value) -> String {
    let id = match id {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    format!("{kind}:{id}")
}

pub fn library_path() -> PathBuf {
    config_dir().join("library.json")
}

fn now() -> String {
    // Local RFC3339 without extra dependencies: seconds since the epoch (UTC).
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{secs}")
}

/// Media URLs/files are never stored in the library.
fn sanitize(title: &str) -> String {
    title
        .split_whitespace()
        .filter(|w| !w.contains("://") && !w.ends_with(".mp3"))
        .collect::<Vec<_>>()
        .join(" ")
}

impl Library {
    pub fn load_from(path: &Path) -> Library {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|r| serde_json::from_str(&r).ok())
            .unwrap_or_default()
    }

    pub fn load() -> Library {
        Self::load_from(&library_path())
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p)?;
        }
        std::fs::write(path, serde_json::to_string_pretty(self).unwrap_or_default())
    }

    pub fn is_favorite(&self, kind: &str, id: &Value) -> bool {
        let k = fav_key(kind, id);
        self.favorites.iter().any(|x| x.key() == k)
    }

    /// True if it is now a favorite.
    pub fn toggle_favorite(&mut self, kind: &str, id: Value, title: &str) -> bool {
        let k = fav_key(kind, &id);
        let before = self.favorites.len();
        self.favorites.retain(|x| x.key() != k);
        if self.favorites.len() != before {
            return false;
        }
        self.favorites.insert(
            0,
            LibItem {
                kind: kind.into(),
                id,
                title: sanitize(title),
                added: Some(now()),
                played: None,
                surah: None,
            },
        );
        true
    }

    pub fn add_recent(&mut self, kind: &str, id: Value, title: &str, surah: Option<u32>) {
        let k = fav_key(kind, &id);
        self.recent.retain(|x| x.key() != k);
        self.recent.insert(
            0,
            LibItem {
                kind: kind.into(),
                id,
                title: sanitize(title),
                added: None,
                played: Some(now()),
                surah,
            },
        );
        self.recent.truncate(MAX_RECENT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn favorites_and_recent_metadata_only() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        let mut lib = Library::load_from(&path);
        assert!(lib.toggle_favorite("reciter", json!(92), "Yasser Al-Dosari"));
        assert!(lib.is_favorite("reciter", &json!(92)));
        assert!(!lib.toggle_favorite("reciter", json!(92), "Yasser Al-Dosari"));
        assert!(!lib.is_favorite("reciter", &json!(92)));
        lib.toggle_favorite("reciter", json!(92), "Yasser Al-Dosari");
        lib.add_recent(
            "reciter",
            json!(1030),
            "Umair Shamim https://media.quranify.pro/x.mp3",
            Some(1),
        );
        for i in 0..50 {
            lib.add_recent("surah", json!(i), "s", None);
        }
        assert_eq!(lib.recent.len(), MAX_RECENT);
        lib.save_to(&path).unwrap();
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(!raw.contains("http") && !raw.contains(".mp3"));
        let again = Library::load_from(&path);
        assert_eq!(again.favorites[0].id, json!(92));
        // compatible with the Python format (string/number ids)
        assert!(fav_key("collection", &json!("sleep-mode")) == "collection:sleep-mode");
    }
}
