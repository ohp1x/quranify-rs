//! UI language (i18n): English (default) or Indonesian.
//!
//! Short labels live in [`TABLE`] and are looked up with [`t`]; longer, one-off
//! strings use inline `(id, en)` pairs via `tr(lang, id, en)` in the TUI.
//! The active language is chosen by [`resolve`]:
//! `--lang` > `QURANIFY_LANG` > `settings.json` (`ui_lang`) > English.

/// Environment variable that selects the UI language.
pub const LANG_ENV: &str = "QURANIFY_LANG";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    Id,
    #[default]
    En,
}

/// Where the active UI language came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LangSource {
    Flag,
    Env,
    Settings,
    Default,
}

impl Lang {
    /// All supported languages, in Settings cycle order.
    pub const ALL: [Lang; 2] = [Lang::En, Lang::Id];

    /// Strict parse of a language code or name; `None` if unknown.
    pub fn from_code(s: &str) -> Option<Lang> {
        match s.trim().to_lowercase().replace('_', "-").as_str() {
            "en" | "eng" | "english" | "en-us" | "en-gb" => Some(Lang::En),
            "id" | "ind" | "indonesian" | "indonesia" | "bahasa" | "id-id" => Some(Lang::Id),
            _ => None,
        }
    }

    /// Lenient parse: unknown or empty values fall back to English.
    pub fn parse(s: &str) -> Lang {
        Lang::from_code(s).unwrap_or_default()
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::Id => "id",
            Lang::En => "en",
        }
    }

    /// Native display name (shown in Settings).
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::Id => "Bahasa Indonesia",
            Lang::En => "English",
        }
    }

    /// Next language in the Settings cycle.
    pub fn next(self) -> Lang {
        let i = Lang::ALL.iter().position(|l| *l == self).unwrap_or(0);
        Lang::ALL[(i + 1) % Lang::ALL.len()]
    }
}

/// Resolve the UI language: `flag` > `env` > `settings` > English.
/// Unknown values at one level are skipped (the next level is tried).
pub fn resolve(flag: Option<&str>, env: Option<&str>, settings: &str) -> (Lang, LangSource) {
    if let Some(l) = flag.and_then(Lang::from_code) {
        return (l, LangSource::Flag);
    }
    if let Some(l) = env.and_then(Lang::from_code) {
        return (l, LangSource::Env);
    }
    if let Some(l) = Lang::from_code(settings) {
        return (l, LangSource::Settings);
    }
    (Lang::default(), LangSource::Default)
}

/// [`resolve`] with `QURANIFY_LANG` read from the process environment.
pub fn resolve_from_env(flag: Option<&str>, settings: &str) -> (Lang, LangSource) {
    let env = std::env::var(LANG_ENV).ok();
    resolve(flag, env.as_deref(), settings)
}

/// `(key, Indonesian, English)` label table.
pub const TABLE: &[(&str, &str, &str)] = &[
    ("home", "Beranda", "Home"),
    ("reciters", "Reciter", "Reciters"),
    ("reciter", "Reciter", "Reciter"),
    ("groups", "Grup", "Groups"),
    ("collections", "Koleksi", "Collections"),
    ("stories", "Cerita nabi", "Stories"),
    ("surahs", "Surah", "Surahs"),
    ("search", "Cari nama, negara, surah…", "Search name, country, surah…"),
    ("back", "Kembali", "Back"),
    ("play", "Putar", "Play"),
    ("play_all", "Putar semua", "Play all"),
    ("shuffle", "Acak", "Shuffle"),
    ("favorite", "Favorit", "Favorite"),
    ("unfavorite", "Hapus favorit", "Unfavorite"),
    ("favorites", "Favorit", "Favorites"),
    ("recent", "Baru diputar", "Recently played"),
    ("top", "Reciter teratas", "Top reciters"),
    ("country", "Negara", "Country"),
    ("group", "Grup", "Group"),
    ("riwayah", "Riwayat", "Riwayah"),
    ("all", "Semua", "All"),
    ("ayahs", "Ayat", "Ayahs"),
    ("revelation", "Turun", "Revelation"),
    ("meccan", "Makkiyah", "Meccan"),
    ("medinan", "Madaniyah", "Medinan"),
    ("status", "Status", "Status"),
    ("playable", "Dapat diputar", "Playable"),
    ("collection_only", "Koleksi (aliran)", "Collection (stream)"),
    ("no_audio", "Tidak ada audio publik", "No public audio"),
    ("premium", "Premium", "Premium"),
    ("name", "Nama", "Name"),
    ("latin", "Latin", "Latin"),
    ("arabic", "Arab", "Arabic"),
    ("meaning", "Arti", "Meaning"),
    ("place", "Tempat", "Place"),
    ("moshaf", "Moshaf / riwayat", "Moshaf / riwayah"),
    (
        "home_blurb",
        "Jelajah seperti quranify.pro: reciter, surah, koleksi, dan cerita. Hanya aliran pribadi — audio tidak diunduh. Konten © Quranify.",
        "Browse like quranify.pro: reciters, surahs, collections, and stories. Stream only — audio is never downloaded. Content © Quranify.",
    ),
    (
        "mini_idle",
        "Tidak ada tilawah. Pilih reciter atau koleksi, lalu Putar.",
        "Nothing playing. Pick a reciter or collection, then Play.",
    ),
    ("open", "Buka", "Open"),
    ("has_surah", "Punya surah ini", "Has this surah"),
    ("listed", "Qari", "Reciters"),
    ("tracks", "Track", "Tracks"),
    ("free_preview", "Cuplikan gratis", "Free preview"),
    ("gated", "requires quranify login/premium", "requires quranify login/premium"),
    ("placeholder", "Tanpa profil publik", "No public profile"),
    ("language", "Bahasa antarmuka", "Interface language"),
    ("queue", "Antrean", "Queue"),
    ("tab_quranify", "Quranify", "Quranify"),
    ("tab_qari", "Qari", "Reciters"),
    ("tab_surah", "Surah", "Surahs"),
    ("tab_player", "Pemutar", "Player"),
    ("tab_catalog", "Katalog", "Catalog"),
    ("tab_text", "Teks", "Text"),
    ("tab_queue", "Antrian", "Downloads"),
    ("tab_settings", "Pengaturan", "Settings"),
    ("loading", "Memuat…", "Loading…"),
    ("complete_only", "Hanya lengkap (114)", "Complete only (114)"),
    ("selected", "dipilih", "selected"),
    ("mouse", "Tetikus", "Mouse"),
    ("mouse_off", "Tetikus mati (Shift+seret tetap memilih teks)", "Mouse off (Shift+drag still selects text)"),
];

/// Label for `key` in `lang`; `"?"` for an unknown key.
pub fn t(key: &str, lang: Lang) -> &'static str {
    for (k, id, en) in TABLE {
        if *k == key {
            return match lang {
                Lang::Id => id,
                Lang::En => en,
            };
        }
    }
    "?"
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn default_is_english() {
        assert_eq!(Lang::default(), Lang::En);
        assert_eq!(Lang::parse(""), Lang::En);
        assert_eq!(Lang::parse("klingon"), Lang::En);
        assert_eq!(t("home", Lang::En), "Home");
        assert_eq!(t("home", Lang::Id), "Beranda");
        assert_eq!(t("play_all", Lang::Id), "Putar semua");
        assert_eq!(t("missing", Lang::En), "?");
    }

    #[test]
    fn parse_codes() {
        for s in ["en", "EN", "eng", "English", "en_US"] {
            assert_eq!(Lang::from_code(s), Some(Lang::En), "{s}");
        }
        for s in ["id", "ID", "ind", "Indonesian", "bahasa", "id-ID"] {
            assert_eq!(Lang::from_code(s), Some(Lang::Id), "{s}");
        }
        assert_eq!(Lang::from_code("fr"), None);
        assert_eq!(Lang::En.next(), Lang::Id);
        assert_eq!(Lang::Id.next(), Lang::En);
    }

    #[test]
    fn precedence_flag_env_settings_default() {
        assert_eq!(
            resolve(Some("id"), Some("en"), "en"),
            (Lang::Id, LangSource::Flag)
        );
        assert_eq!(resolve(None, Some("id"), "en"), (Lang::Id, LangSource::Env));
        assert_eq!(resolve(None, None, "id"), (Lang::Id, LangSource::Settings));
        assert_eq!(resolve(None, None, ""), (Lang::En, LangSource::Default));
        // invalid values fall through to the next level
        assert_eq!(resolve(Some("xx"), Some("id"), "en"), (Lang::Id, LangSource::Env));
        assert_eq!(resolve(None, Some(""), "id"), (Lang::Id, LangSource::Settings));
        assert_eq!(resolve(None, Some("zz"), "zz"), (Lang::En, LangSource::Default));
    }

    #[test]
    fn every_key_has_both_languages() {
        let mut seen = HashSet::new();
        for (k, id, en) in TABLE {
            assert!(seen.insert(*k), "duplicate key {k}");
            assert!(!id.trim().is_empty(), "{k}: missing Indonesian");
            assert!(!en.trim().is_empty(), "{k}: missing English");
            assert_ne!(t(k, Lang::Id), "?");
            assert_ne!(t(k, Lang::En), "?");
        }
    }
}
