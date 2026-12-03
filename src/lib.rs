//! quranify — TUI/CLI untuk menjelajah katalog Quranify, mengalirkan tilawah
//! Quranify (pribadi, tanpa menyimpan), serta mengunduh audio/teks dari sumber
//! terbuka (MP3Quran, Tanzil).
//!
//! Alat ini tidak berafiliasi dengan Quranify (quranify.pro).

pub mod cli;
pub mod download;
pub mod http;
pub mod labels;
pub mod library;
pub mod mapping;
pub mod media;
pub mod mp3quran;
pub mod names;
pub mod paths;
pub mod player;
pub mod qf_pages;
pub mod quranify;
pub mod rtl;
pub mod tanzil;
pub mod textcache;
pub mod tui;

pub const AFFILIATION_NOTICE: &str = "Alat ini tidak berafiliasi dengan Quranify (quranify.pro). Data Quranify hanya ditampilkan sebagai metadata; tilawah Quranify hanya dialirkan untuk didengar pribadi (tidak diunduh/disimpan). Konten © Quranify.";
