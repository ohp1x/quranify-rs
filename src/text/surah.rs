//! The chapter index is available even before the first network connection.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Surah {
    pub id: u32,
    #[serde(rename = "nameArabic", default)]
    pub name_arabic: String,
    #[serde(default)]
    pub transliteration: String,
    #[serde(default)]
    pub translation: String,
    #[serde(rename = "revelationType", default)]
    pub revelation_type: String,
    #[serde(rename = "totalVerses", default)]
    pub total_verses: u32,
    #[serde(default)]
    pub translation_id: Option<String>,
}

/// Chapter metadata from Tanzil and Indonesian chapter titles via EQuran.id.
pub fn all() -> &'static [Surah] {
    static INDEX: OnceLock<Vec<Surah>> = OnceLock::new();
    INDEX.get_or_init(|| {
        serde_json::from_str(include_str!("../../data/surah-index.json")).expect("valid chapter index")
    })
}

pub fn get(number: u32) -> Option<&'static Surah> {
    let index = all().binary_search_by_key(&number, |surah| surah.id).ok()?;
    all().get(index)
}

pub fn names(number: u32) -> (&'static str, &'static str) {
    get(number)
        .map(|surah| (surah.transliteration.as_str(), surah.name_arabic.as_str()))
        .unwrap_or_default()
}

pub(crate) fn complete_index(entries: &mut Vec<Surah>) {
    let mut supplied: std::collections::BTreeMap<_, _> = std::mem::take(entries)
        .into_iter()
        .map(|surah| (surah.id, surah))
        .collect();
    *entries = all()
        .iter()
        .map(|base| {
            let Some(mut entry) = supplied.remove(&base.id) else {
                return base.clone();
            };
            for (value, fallback) in [
                (&mut entry.name_arabic, &base.name_arabic),
                (&mut entry.transliteration, &base.transliteration),
                (&mut entry.translation, &base.translation),
                (&mut entry.revelation_type, &base.revelation_type),
            ] {
                if value.is_empty() {
                    value.clone_from(fallback);
                }
            }
            if entry.translation_id.as_deref().is_none_or(str::is_empty) {
                entry.translation_id.clone_from(&base.translation_id);
            }
            if entry.total_verses == 0 {
                entry.total_verses = base.total_verses;
            }
            entry
        })
        .collect();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_covers_all_chapters_in_order() {
        assert!(all().iter().map(|surah| surah.id).eq(1..=114));
        assert_eq!(all().iter().map(|surah| surah.total_verses).sum::<u32>(), 6236);
        assert_eq!(get(1).unwrap().name_arabic, "الفاتحة");
        assert!(all().iter().all(|surah| surah
            .translation_id
            .as_deref()
            .is_some_and(|title| !title.is_empty())));
        assert!(get(0).is_none());
        assert!(get(115).is_none());
    }
}
