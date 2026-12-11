//! Terminal Quran recitation browser and player.
//!
//! Quranify catalog metadata and stream references require an authorized source.
//! This tool is not affiliated with Quranify (quranify.pro).

pub mod catalog;
pub mod cli;
pub mod download;
pub mod library;
pub mod paths;
pub mod player;
pub mod providers;
pub mod text;
pub mod tui;

#[doc(hidden)]
pub use player::media;
#[doc(hidden)]
pub use providers::{http, mapping, mp3quran};
#[doc(hidden)]
pub use text::{cache as textcache, labels, names, rtl, surah};

#[doc(hidden)]
pub mod quranify {
    pub use crate::catalog::model::*;
    pub use crate::providers::quranify::*;
}

#[doc(hidden)]
pub mod tanzil {
    pub use crate::providers::tanzil::*;
    pub use crate::text::{bundle::write_text_bundle, corpus::*, Verses};
}

pub const AFFILIATION_NOTICE: &str = "This tool is not affiliated with Quranify (quranify.pro). Quranify catalog metadata and stream references require an authorized source. Quranify audio is streamed only.";
