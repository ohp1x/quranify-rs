//! quranify — a TUI/CLI to browse the Quranify catalog, stream Quranify
//! recitations (personal listening, never saved), and download audio/text from
//! open sources (MP3Quran, Tanzil).
//!
//! This tool is not affiliated with Quranify (quranify.pro).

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

pub const AFFILIATION_NOTICE: &str = "This tool is not affiliated with Quranify (quranify.pro). Quranify data is shown as metadata only; Quranify recitations are only streamed for personal listening (never downloaded or saved). Content © Quranify.";
