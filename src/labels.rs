//! Label UI: Bahasa Indonesia (bawaan) atau English.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Id,
    En,
}

impl Lang {
    pub fn parse(s: &str) -> Lang {
        match s.trim().to_lowercase().as_str() {
            "en" | "eng" | "english" => Lang::En,
            _ => Lang::Id,
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Lang::Id => "id",
            Lang::En => "en",
        }
    }
}

const TABLE: &[(&str, &str, &str)] = &[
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

/// Label untuk kunci; jatuh ke Indonesia lalu kunci itu sendiri.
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

    #[test]
    fn default_indonesian() {
        assert_eq!(Lang::parse(""), Lang::Id);
        assert_eq!(t("home", Lang::Id), "Beranda");
        assert_eq!(t("home", Lang::En), "Home");
        assert_eq!(t("play_all", Lang::Id), "Putar semua");
        assert_eq!(t("missing", Lang::Id), "?");
    }
}
