//! Cache, config, and settings locations (same format as the Python version).

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// App folder name under XDG (same as the Python version so settings,
/// library favorites, and the text cache can be shared).
pub const APP_NAME: &str = "quranify-dl";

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
    config_dir().join("settings.json")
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

/// Built-in theme ids before QUR-7 (Indonesian) → current English ids.
pub const LEGACY_THEME_IDS: [(&str, &str); 5] = [
    ("malam-madinah", "madinah-night"),
    ("fajar", "dawn"),
    ("arang", "charcoal"),
    ("kontras", "high-contrast"),
    ("laut-malam", "night-sea"),
];

/// Map an old Indonesian built-in theme id (or display name such as
/// "Malam Madinah") to its English id; anything else is returned unchanged
/// (trimmed). Used for settings.json, `--theme`, `QURANIFY_THEME`, `extends`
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
    /// Merge JSON values leniently (invalid values are ignored).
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

    pub fn load_from(path: &Path) -> Self {
        let mut s = Self::default();
        if let Ok(raw) = fs::read_to_string(path) {
            if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                s.merge_value(&v);
            }
        }
        s
    }

    pub fn load() -> Self {
        Self::load_from(&settings_path())
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        // Keep other keys the Python version may have written.
        let mut base: Value = fs::read_to_string(path)
            .ok()
            .and_then(|r| serde_json::from_str(&r).ok())
            .filter(Value::is_object)
            .unwrap_or_else(|| Value::Object(Default::default()));
        if let (Some(obj), Ok(Value::Object(mine))) = (base.as_object_mut(), serde_json::to_value(self)) {
            for (k, v) in mine {
                obj.insert(k, v);
            }
        }
        fs::write(path, serde_json::to_string_pretty(&base).unwrap_or_default())
    }

    pub fn save(&self) -> std::io::Result<()> {
        self.save_to(&settings_path())
    }

    pub fn out_path(&self) -> PathBuf {
        expand_tilde(&self.out_dir)
    }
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
