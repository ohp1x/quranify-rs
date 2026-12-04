//! Lokasi cache, konfigurasi, dan pengaturan (berbagi format dengan versi Python).

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Nama folder aplikasi di XDG (sama dengan versi Python agar pengaturan,
/// pustaka favorit, dan cache teks bisa dipakai bersama).
pub const APP_NAME: &str = "quranify-dl";

fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn home() -> PathBuf {
    directories::BaseDirs::new()
        .map(|b| b.home_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// `$XDG_CACHE_HOME/quranify-dl` (atau padanan OS).
pub fn cache_dir() -> PathBuf {
    let base = env_dir("XDG_CACHE_HOME")
        .or_else(|| directories::BaseDirs::new().map(|b| b.cache_dir().to_path_buf()))
        .unwrap_or_else(|| home().join(".cache"));
    let p = base.join(APP_NAME);
    let _ = fs::create_dir_all(&p);
    p
}

/// `$XDG_CONFIG_HOME/quranify-dl` (atau padanan OS).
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
    /// `shape` (bawaan), `auto`, atau `off`; kosong = ikuti `rtl_shaping`.
    #[serde(default)]
    pub rtl_mode: String,
    pub arabic_script: String,
    pub show_harakat: bool,
    pub ayah_marker: String,
    pub ui_lang: String,
    /// Tetikus di TUI (matikan agar bisa menyeleksi teks terminal).
    #[serde(default = "default_true")]
    pub mouse: bool,
    /// Kontrol media OS (Now Playing macOS, MPRIS Linux, SMTC Windows).
    #[serde(default = "default_true")]
    pub media_controls: bool,
    /// Id tema (bawaan atau kustom `themes/<id>.toml`).
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Ikuti terang/gelap terminal (opt-in).
    #[serde(default)]
    pub theme_auto: bool,
    #[serde(default = "default_theme_light")]
    pub theme_light: String,
    #[serde(default = "default_theme")]
    pub theme_dark: String,
}

fn default_theme() -> String {
    "malam-madinah".into()
}

fn default_theme_light() -> String {
    "fajar".into()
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
            ui_lang: "id".into(),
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
    /// Gabungkan nilai JSON secara longgar (nilai tak valid diabaikan).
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
                *slot = s.trim().to_string();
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
        // Pertahankan kunci lain yang mungkin ditulis versi Python.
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

/// Baca bendera lingkungan: `0/false/no/off/tidak` = false, selain itu true.
pub fn env_flag(name: &str) -> Option<bool> {
    let raw = std::env::var(name).ok()?;
    Some(!matches!(
        raw.trim().to_lowercase().as_str(),
        "0" | "false" | "no" | "off" | "tidak"
    ))
}

/// Tetikus: `--no-mouse` menang, lalu `QURANIFY_MOUSE`, lalu pengaturan.
pub fn resolve_mouse(cli_no_mouse: bool, settings_mouse: bool) -> bool {
    if cli_no_mouse {
        return false;
    }
    env_flag("QURANIFY_MOUSE").unwrap_or(settings_mouse)
}

/// Kontrol media OS: `--no-media-controls` menang, lalu `QURANIFY_MEDIA_CONTROLS`,
/// lalu pengaturan.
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
        // berkas lama tanpa kunci → aktif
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
