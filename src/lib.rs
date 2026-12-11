//! Terminal Quran recitation browser and player.
//!
//! Quranify catalog metadata and stream references require an authorized source.
//! This tool is not affiliated with Quranify (quranify.pro).

pub mod catalog;
pub mod cli;
pub mod download;
pub mod http;
pub mod labels;
pub mod library;
mod local_audio;
pub mod mapping;
pub mod media;
pub mod mp3quran;
pub mod names;
pub mod paths;
pub mod player;
pub mod quranify;
pub mod rtl;
pub mod surah;
pub mod tanzil;
pub mod textcache;
pub mod tui;

pub const AFFILIATION_NOTICE: &str = "This tool is not affiliated with Quranify (quranify.pro). Quranify catalog metadata and stream references require an authorized source. Quranify audio is streamed only.";
