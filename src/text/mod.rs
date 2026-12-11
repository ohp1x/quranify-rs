//! Quran text, translations, localization, and right-to-left rendering.

use std::collections::BTreeMap;

pub mod bundle;
pub mod cache;
pub mod corpus;
pub mod labels;
pub mod names;
pub mod rtl;
pub mod surah;

/// Verse text indexed by (surah, ayah).
pub type Verses = BTreeMap<(u32, u32), String>;
