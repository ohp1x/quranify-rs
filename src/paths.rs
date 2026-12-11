//! Cache and configuration paths, with support for legacy JSON settings.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// App folder name under XDG (same as the Python version so settings,
/// library favorites, and the text cache can be shared).
pub const APP_NAME: &str = "quranify-dl";

pub const SETTINGS_FILE: &str = "settings.toml";
const LEGACY_SETTINGS_FILE: &str = "settings.json";

fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn home() -> PathBuf {
    directories::BaseDirs::new()
        .map(|b| b.home_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// `$XDG_CACHE_HOME/quranify-dl` (or the OS equivalent).
pub fn cache_dir() -> PathBuf {
    let base = env_dir("XDG_CACHE_HOME")
        .or_else(|| directories::BaseDirs::new().map(|b| b.cache_dir().to_path_buf()))
        .unwrap_or_else(|| home().join(".cache"));
    let p = base.join(APP_NAME);
    let _ = fs::create_dir_all(&p);
    p
}

/// `$XDG_CONFIG_HOME/quranify-dl` (or the OS equivalent).
pub fn config_dir() -> PathBuf {
    let base = env_dir("XDG_CONFIG_HOME")
        .or_else(|| directories::BaseDirs::new().map(|b| b.config_dir().to_path_buf()))
        .unwrap_or_else(|| home().join(".config"));
    let p = base.join(APP_NAME);
    let _ = fs::create_dir_all(&p);
    p
}

pub fn settings_path() -> PathBuf {
    config_dir().join(SETTINGS_FILE)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Settings {
    pub out_dir: String,
    pub workers: u32,
    pub min_free_gb: f64,
    pub lang: String,
    pub rtl_shaping: bool,
    /// `shape` (default), `auto`, or `off`; empty = follow `rtl_shaping`.
    #[serde(default)]
    pub rtl_mode: String,
    pub arabic_script: String,
    pub show_harakat: bool,
    pub ayah_marker: String,
    pub ui_lang: String,
    /// Mouse in the TUI (turn off to select terminal text).
    #[serde(default = "default_true")]
    pub mouse: bool,
    /// OS media controls (Now Playing macOS, MPRIS Linux, SMTC Windows).
    #[serde(default = "default_true")]
    pub media_controls: bool,
    /// Theme id (built-in or custom `themes/<id>.toml`).
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Follow the terminal light/dark background (opt-in).
    #[serde(default)]
    pub theme_auto: bool,
    #[serde(default = "default_theme_light")]
    pub theme_light: String,
    #[serde(default = "default_theme")]
    pub theme_dark: String,
}

fn default_theme() -> String {
    "madinah-night".into()
}

fn default_theme_light() -> String {
    "dawn".into()
}

/// Legacy Indonesian theme IDs and their current English equivalents.
pub const LEGACY_THEME_IDS: [(&str, &str); 5] = [
    ("malam-madinah", "madinah-night"),
    ("fajar", "dawn"),
    ("arang", "charcoal"),
    ("kontras", "high-contrast"),
    ("laut-malam", "night-sea"),
];

/// Map an old Indonesian built-in theme id (or display name such as
/// "Malam Madinah") to its English id; anything else is returned unchanged
/// (trimmed). Used for settings, `--theme`, `QURANIFY_THEME`, `extends`
/// and custom theme file names.
pub fn migrate_theme_id(id: &str) -> String {
    let t = id.trim();
    let key = t.to_lowercase().replace(' ', "-");
    let key = if key == "kontras-tinggi" {
        "kontras".to_string()
    } else {
        key
    };
    if let Some((_, new)) = LEGACY_THEME_IDS.iter().find(|(old, _)| *old == key) {
        return (*new).to_string();
    }
    // custom themes that clashed with a built-in used to get a `-kustom` suffix
    if let Some(base) = key.strip_suffix("-kustom") {
        return format!("{}-custom", migrate_theme_id(base));
    }
    t.to_string()
}

fn default_true() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        let out = std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("quran-data");
        Self {
            out_dir: out.to_string_lossy().into_owned(),
            workers: 4,
            min_free_gb: 5.0,
            lang: "eng".into(),
            rtl_shaping: true,
            rtl_mode: String::new(),
            arabic_script: "simple".into(),
            show_harakat: true,
            ayah_marker: "paren".into(),
            ui_lang: "en".into(),
            mouse: true,
            media_controls: true,
            theme: default_theme(),
            theme_auto: false,
            theme_light: default_theme_light(),
            theme_dark: default_theme(),
        }
    }
}

fn truthy(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::Number(n) => Some(n.as_f64().unwrap_or(1.0) != 0.0),
        Value::String(s) => Some(!matches!(
            s.trim().to_lowercase().as_str(),
            "0" | "false" | "no" | "off" | "tidak"
        )),
        _ => None,
    }
}

impl Settings {
    /// Merge settings values leniently (invalid values are ignored).
    pub fn merge_value(&mut self, v: &Value) {
        let Some(map) = v.as_object() else { return };
        if let Some(s) = map.get("out_dir").and_then(Value::as_str) {
            if !s.trim().is_empty() {
                self.out_dir = s.to_string();
            }
        }
        if let Some(n) = map.get("workers").and_then(|v| {
            v.as_u64()
                .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
        }) {
            self.workers = n.clamp(1, 16) as u32;
        }
        if let Some(n) = map.get("min_free_gb").and_then(|v| {
            v.as_f64()
                .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
                .filter(|n| n.is_finite())
        }) {
            self.min_free_gb = n.max(0.0);
        }
        if let Some(s) = map.get("lang").and_then(Value::as_str) {
            self.lang = s.to_string();
        }
        if let Some(b) = map.get("rtl_shaping").and_then(truthy) {
            self.rtl_shaping = b;
        }
        if let Some(s) = map.get("rtl_mode").and_then(Value::as_str) {
            self.rtl_mode = s.to_string();
        }
        if let Some(s) = map.get("arabic_script").and_then(Value::as_str) {
            self.arabic_script = s.to_string();
        }
        if let Some(b) = map.get("show_harakat").and_then(truthy) {
            self.show_harakat = b;
        }
        if let Some(s) = map.get("ayah_marker").and_then(Value::as_str) {
            self.ayah_marker = s.to_string();
        }
        if let Some(s) = map.get("ui_lang").and_then(Value::as_str) {
            self.ui_lang = s.to_string();
        }
        if let Some(b) = map.get("mouse").and_then(truthy) {
            self.mouse = b;
        }
        if let Some(b) = map.get("media_controls").and_then(truthy) {
            self.media_controls = b;
        }
        for (k, slot) in [
            ("theme", &mut self.theme),
            ("theme_light", &mut self.theme_light),
            ("theme_dark", &mut self.theme_dark),
        ] {
            if let Some(s) = map
                .get(k)
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
            {
                *slot = migrate_theme_id(s);
            }
        }
        if let Some(b) = map.get("theme_auto").and_then(truthy) {
            self.theme_auto = b;
        }
    }

    /// Load TOML settings, falling back to the adjacent legacy JSON file for the
    /// standard settings path. Explicit legacy JSON paths are also supported.
    pub fn load_from(path: &Path) -> Self {
        fn read_json(path: &Path) -> Option<Value> {
            serde_json::from_str(&fs::read_to_string(path).ok()?).ok()
        }

        let mut settings = Self::default();
        let value = if is_toml(path) {
            fs::read_to_string(path)
                .ok()
                .and_then(|raw| toml::from_str(&raw).ok())
                .or_else(|| {
                    if path.file_name().is_some_and(|name| name == SETTINGS_FILE) {
                        read_json(&path.with_file_name(LEGACY_SETTINGS_FILE))
                    } else {
                        None
                    }
                })
        } else {
            read_json(path)
        };
        if let Some(value) = value {
            settings.merge_value(&value);
        }
        settings
    }

    pub fn load() -> Self {
        Self::load_from(&settings_path())
    }

    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        self.write_settings(path, None)
    }

    /// Merge the settings changed in the TUI into the current document.
    /// The first save records all settings, including values loaded from JSON.
    pub(crate) fn save_selected_to(&self, path: &Path, keys: &[&str]) -> io::Result<()> {
        self.write_settings(path, Some(keys))
    }

    fn write_settings(&self, path: &Path, keys: Option<&[&str]>) -> io::Result<()> {
        let toml = is_toml(path);
        let target;
        let path = if fs::symlink_metadata(path).is_ok_and(|info| info.is_symlink()) {
            target = fs::canonicalize(path)?;
            target.as_path()
        } else {
            path
        };
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent)?;
        // A separate lock file stays in place when the document is replaced.
        let mut lock_name = path
            .file_name()
            .ok_or(io::ErrorKind::InvalidInput)?
            .to_os_string();
        lock_name.push(".lock");
        let lock = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(parent.join(lock_name))?;
        fs4::FileExt::lock(&lock)?;

        let existing = match fs::read_to_string(path) {
            Ok(raw) => Some(raw),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        let raw = if toml {
            let edited = toml_edit::ser::to_document(self).map_err(invalid_data)?;
            if let Some(existing) = existing {
                let mut document = existing.parse::<toml_edit::DocumentMut>().map_err(invalid_data)?;
                for (key, item) in edited.iter() {
                    if keys.is_some_and(|keys| !keys.contains(&key)) {
                        continue;
                    }
                    let mut item = item.clone();
                    if let Some(current) = document.get_mut(key) {
                        if let (Some(old), Some(new)) = (current.as_value(), item.as_value_mut()) {
                            *new.decor_mut() = old.decor().clone();
                        }
                        *current = item;
                    } else {
                        document[key] = item;
                    }
                }
                document.to_string()
            } else {
                edited.to_string()
            }
        } else {
            let mut document = match existing {
                Some(raw) => serde_json::from_str(&raw).map_err(invalid_data)?,
                None => serde_json::Map::new(),
            };
            let edited = serde_json::to_value(self).map_err(invalid_data)?;
            if let Value::Object(edited) = edited {
                document.extend(edited);
            }
            serde_json::to_string_pretty(&document).map_err(invalid_data)?
        };
        let mut temp = tempfile::NamedTempFile::new_in(parent)?;
        if let Ok(existing) = fs::metadata(path) {
            temp.as_file().set_permissions(existing.permissions())?;
        }
        temp.write_all(raw.as_bytes())?;
        temp.as_file().sync_all()?;
        temp.persist(path).map_err(|err| err.error)?;
        Ok(())
    }

    pub fn save(&self) -> io::Result<()> {
        self.save_to(&settings_path())
    }

    pub fn out_path(&self) -> PathBuf {
        expand_tilde(&self.out_dir)
    }
}

fn is_toml(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "toml")
}

fn invalid_data(error: impl std::error::Error + Send + Sync + 'static) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error)
}

pub fn expand_tilde(p: &str) -> PathBuf {
    if let Some(rest) = p.strip_prefix("~/") {
        return home().join(rest);
    }
    if p == "~" {
        return home();
    }
    PathBuf::from(p)
}

/// Read an environment flag: `0/false/no/off/tidak` = false, anything else true.
pub fn env_flag(name: &str) -> Option<bool> {
    let raw = std::env::var(name).ok()?;
    Some(!matches!(
        raw.trim().to_lowercase().as_str(),
        "0" | "false" | "no" | "off" | "tidak"
    ))
}

/// Mouse: `--no-mouse` wins, then `QURANIFY_MOUSE`, then settings.
pub fn resolve_mouse(cli_no_mouse: bool, settings_mouse: bool) -> bool {
    if cli_no_mouse {
        return false;
    }
    env_flag("QURANIFY_MOUSE").unwrap_or(settings_mouse)
}

/// OS media controls: `--no-media-controls` wins, then `QURANIFY_MEDIA_CONTROLS`,
/// then settings.
pub fn resolve_media_controls(cli_no: bool, settings_on: bool) -> bool {
    if cli_no {
        return false;
    }
    env_flag("QURANIFY_MEDIA_CONTROLS").unwrap_or(settings_on)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lenient_merge_and_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(
            &path,
            r#"{"workers": "8", "rtl_shaping": "0", "ui_lang": "en", "mouse": "0", "extra": 1}"#,
        )
        .unwrap();
        let mut s = Settings::load_from(&path);
        assert_eq!(s.workers, 8);
        assert!(!s.rtl_shaping);
        assert_eq!(s.ui_lang, "en");
        assert!(!s.mouse);
        s.workers = 3;
        s.save_to(&path).unwrap();
        let raw: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(raw["workers"], 3);
        assert_eq!(raw["extra"], 1);
    }

    #[test]
    fn legacy_settings_are_read_then_saved_as_toml() {
        let dir = tempfile::tempdir().unwrap();
        let legacy = dir.path().join(LEGACY_SETTINGS_FILE);
        let path = dir.path().join(SETTINGS_FILE);
        let original = r#"{"ui_lang":"id","theme":"fajar","workers":"8","other_app":null}"#;
        fs::write(&legacy, original).unwrap();

        let mut settings = Settings::load_from(&path);
        assert_eq!(settings.ui_lang, "id");
        assert_eq!(settings.theme, "dawn");
        assert_eq!(settings.workers, 8);
        assert!(!path.exists());
        settings.ui_lang = "en".into();
        settings.save_selected_to(&path, &["ui_lang"]).unwrap();

        assert_eq!(Settings::load_from(&path), settings);
        assert_eq!(fs::read_to_string(&legacy).unwrap(), original);
        fs::write(&path, "workers = 6").unwrap();
        let settings = Settings::load_from(&path);
        assert_eq!(settings.workers, 6);
        assert_eq!(settings.ui_lang, "en");
        assert_eq!(settings.theme, "madinah-night");
    }

    #[test]
    fn selected_settings_preserve_comments_and_unrelated_values() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(SETTINGS_FILE);
        fs::write(
            &path,
            "# Display preference\nui_lang = \"en\" # inline note\nworkers = 22\nmouse = []\nmin_free_gb = -4\n\n[extra]\ndate = 2026-01-01\n",
        )
        .unwrap();
        let mut settings = Settings::load_from(&path);
        assert_eq!(settings.workers, 16);
        assert!(settings.mouse);
        assert_eq!(settings.min_free_gb, 0.0);
        settings.ui_lang = "id".into();
        settings.save_selected_to(&path, &["ui_lang"]).unwrap();

        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.contains("# Display preference\nui_lang = \"id\" # inline note"));
        assert!(raw.contains("workers = 22"));
        assert!(raw.contains("[extra]\ndate = 2026-01-01"));
        assert_eq!(Settings::load_from(&path).ui_lang, "id");
    }

    #[test]
    fn malformed_toml_falls_back_and_is_preserved_on_save() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(SETTINGS_FILE);
        let broken = "workers = [";
        fs::write(&path, broken).unwrap();
        assert_eq!(Settings::load_from(&path), Settings::default());
        fs::write(dir.path().join(LEGACY_SETTINGS_FILE), r#"{"ui_lang":"id"}"#).unwrap();

        let settings = Settings::load_from(&path);
        assert_eq!(settings.ui_lang, "id");
        assert_eq!(
            settings.save_to(&path).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), broken);
    }

    #[test]
    fn concurrent_saves_preserve_different_keys() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(SETTINGS_FILE);
        fs::write(&path, "ui_lang = \"en\"\nworkers = 4\n").unwrap();
        let original = Settings::load_from(&path);
        let language = Settings {
            ui_lang: "id".into(),
            ..original.clone()
        };
        let downloads = Settings {
            workers: 8,
            ..original
        };

        std::thread::scope(|scope| {
            scope.spawn(|| language.save_selected_to(&path, &["ui_lang"]).unwrap());
            scope.spawn(|| downloads.save_selected_to(&path, &["workers"]).unwrap());
        });

        let saved = Settings::load_from(&path);
        assert_eq!(saved.ui_lang, "id");
        assert_eq!(saved.workers, 8);
    }

    #[test]
    fn media_controls_setting_and_priority() {
        let mut s = Settings::default();
        assert!(s.media_controls);
        let v: serde_json::Value = serde_json::from_str(r#"{"media_controls": "off"}"#).unwrap();
        s.merge_value(&v);
        assert!(!s.media_controls);
        // old file without the key → on
        let old: Settings = serde_json::from_str(
            &serde_json::to_string(&Settings::default())
                .unwrap()
                .replace(",\"media_controls\":true", ""),
        )
        .unwrap();
        assert!(old.media_controls);
        assert!(!resolve_media_controls(true, true));
        if std::env::var_os("QURANIFY_MEDIA_CONTROLS").is_none() {
            assert!(resolve_media_controls(false, true));
            assert!(!resolve_media_controls(false, false));
        }
    }

    #[test]
    fn resolve_mouse_priority() {
        assert!(!resolve_mouse(true, true));
        assert!(resolve_mouse(false, true));
        assert!(!resolve_mouse(false, false));
    }
}
