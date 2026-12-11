//! Quranify catalog metadata and lookups.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::text::names::names_match;

fn lenient_strings<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let v = Option::<Vec<Value>>::deserialize(d)?.unwrap_or_default();
    Ok(v.into_iter()
        .filter_map(|x| x.as_str().map(String::from))
        .collect())
}

fn null_default<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct SiteLanguage {
    pub code: String,
    pub name: String,
    pub native: String,
    pub dir: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct SurahEntry {
    pub surah_id: i64,
    pub surah_number: u32,
    #[serde(default)]
    pub hls_ready: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct QfMoshaf {
    pub id: Option<i64>,
    #[serde(default, deserialize_with = "null_default")]
    pub name: String,
    #[serde(default, deserialize_with = "null_default")]
    pub server: String,
    #[serde(default)]
    pub moshaf_type: Value,
    #[serde(default)]
    pub surah_count: Option<u32>,
    #[serde(default, deserialize_with = "null_default")]
    pub surah_list: Vec<SurahEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct CollectionTrack {
    pub id: Option<i64>,
    #[serde(default, deserialize_with = "null_default")]
    pub title: String,
    #[serde(default, deserialize_with = "lenient_strings")]
    pub title_other_languages: Vec<String>,
    pub surah_number: Option<u32>,
    #[serde(rename = "audio_URL", alias = "audio_url", default)]
    pub audio_url: Option<String>,
    pub reciter_id: Option<i64>,
    pub reciter_name: Option<String>,
    #[serde(default)]
    pub is_clip_or_special: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection_slug: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection_title: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct QfReciter {
    pub id: i64,
    #[serde(default, deserialize_with = "null_default")]
    pub name: String,
    #[serde(default, deserialize_with = "lenient_strings")]
    pub name_other_languages: Vec<String>,
    pub country_code: Option<String>,
    pub country_name: Option<String>,
    pub photo_url: Option<String>,
    #[serde(default)]
    pub is_new: bool,
    #[serde(default)]
    pub hls_done: bool,
    #[serde(default)]
    pub in_main_index: bool,
    pub slug: Option<String>,
    pub page: Option<String>,
    #[serde(default, deserialize_with = "lenient_strings")]
    pub groups: Vec<String>,
    pub requests_count: Option<i64>,
    #[serde(default, deserialize_with = "null_default")]
    pub moshafs: Vec<QfMoshaf>,
    #[serde(default, deserialize_with = "null_default")]
    pub surah_numbers: Vec<u32>,
    pub surah_count: Option<u32>,
    #[serde(default, deserialize_with = "null_default")]
    pub collection_tracks: Vec<CollectionTrack>,
    pub access: Option<String>,
    pub reason: Option<String>,
    #[serde(default)]
    pub name_is_placeholder: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Stream,
    StreamCollection,
    NoAudio,
}

impl QfReciter {
    pub fn access(&self) -> Access {
        match self.access.as_deref() {
            Some("stream") => Access::Stream,
            Some("stream_collection") => Access::StreamCollection,
            Some(_) => Access::NoAudio,
            None if !self.moshafs.is_empty() => Access::Stream,
            None if !self.collection_tracks.is_empty() => Access::StreamCollection,
            None => Access::NoAudio,
        }
    }

    pub fn playable(&self) -> bool {
        self.access() != Access::NoAudio
    }

    pub fn riwayah(&self) -> String {
        self.moshafs
            .iter()
            .filter(|m| !m.name.is_empty())
            .map(|m| m.name.clone())
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Available surah names (moshafs + collections).
    pub fn has_surah(&self, n: u32) -> bool {
        self.surah_numbers.contains(&n)
            || self
                .moshafs
                .iter()
                .any(|m| m.surah_list.iter().any(|s| s.surah_number == n))
            || self
                .collection_tracks
                .iter()
                .any(|t| t.surah_number == Some(n) && t.audio_url.is_some())
    }
}

pub use crate::text::surah::Surah as QfSurah;

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct SurahCollection {
    pub id: Option<i64>,
    pub slug: String,
    #[serde(default)]
    pub title: String,
    #[serde(default, deserialize_with = "lenient_strings")]
    pub title_other_languages: Vec<String>,
    #[serde(default, deserialize_with = "null_default")]
    pub subtitle: String,
    #[serde(default, deserialize_with = "null_default")]
    pub description: String,
    pub cover_url: Option<String>,
    #[serde(default)]
    pub is_special: bool,
    #[serde(default)]
    pub track_count: usize,
    #[serde(default, deserialize_with = "null_default")]
    pub tracks: Vec<CollectionTrack>,
    #[serde(default, deserialize_with = "null_default")]
    pub page: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct ReciterCollection {
    pub id: Option<i64>,
    pub slug: String,
    #[serde(default)]
    pub title: String,
    #[serde(default, deserialize_with = "lenient_strings")]
    pub title_other_languages: Vec<String>,
    #[serde(default, deserialize_with = "null_default")]
    pub reciter_ids: Vec<i64>,
    #[serde(default, deserialize_with = "null_default")]
    pub page: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Story {
    pub id: i64,
    #[serde(default)]
    pub title: String,
    #[serde(default, deserialize_with = "null_default")]
    pub description: String,
    #[serde(default)]
    pub is_free: bool,
    pub cover_url: Option<String>,
    pub slug: Option<String>,
    #[serde(default, deserialize_with = "null_default")]
    pub languages: Vec<Value>,
    #[serde(default, deserialize_with = "null_default")]
    pub free_audio_urls: BTreeMap<String, String>,
    #[serde(default, deserialize_with = "null_default")]
    pub access: String,
}

impl Story {
    pub fn is_free_preview(&self) -> bool {
        self.access != "gated" && (self.is_free || self.access == "free" || !self.free_audio_urls.is_empty())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct QfCatalog {
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub retrieved_from: String,
    #[serde(default)]
    pub site_languages: Vec<SiteLanguage>,
    #[serde(default)]
    pub reciters: Vec<QfReciter>,
    #[serde(default)]
    pub surahs: Vec<QfSurah>,
    #[serde(default)]
    pub surah_collections: Vec<SurahCollection>,
    #[serde(default)]
    pub reciter_collections: Vec<ReciterCollection>,
    #[serde(default)]
    pub audio_stories: Vec<Story>,
    #[serde(default)]
    pub reciter_page_slugs: Vec<String>,
    #[serde(default)]
    pub stats: serde_json::Map<String, Value>,
    #[serde(default)]
    pub help_pages_en: Vec<Value>,
    #[serde(default)]
    pub blog_posts_en: Vec<Value>,
}

impl QfCatalog {
    pub fn reciter(&self, id: i64) -> Option<&QfReciter> {
        self.reciters.iter().find(|r| r.id == id)
    }
    pub fn surah(&self, n: u32) -> Option<&QfSurah> {
        self.surahs.iter().find(|s| s.id == n)
    }
    pub fn surah_names(&self, n: u32) -> (String, String) {
        self.surah(n)
            .map(|s| (s.transliteration.clone(), s.name_arabic.clone()))
            .unwrap_or_else(|| {
                let (name, arabic) = crate::text::surah::names(n);
                (name.into(), arabic.into())
            })
    }
    pub fn group(&self, slug: &str) -> Option<&ReciterCollection> {
        self.reciter_collections.iter().find(|g| g.slug == slug)
    }
    pub fn collection(&self, slug: &str) -> Option<&SurahCollection> {
        self.surah_collections.iter().find(|c| c.slug == slug)
    }
    pub fn stat(&self, key: &str) -> i64 {
        self.stats.get(key).and_then(Value::as_i64).unwrap_or(0)
    }
}

pub const TYPES: &[&str] = &[
    "languages",
    "reciters",
    "surahs",
    "collections",
    "reciter-collections",
    "stories",
    "help",
    "blog",
];

/// Canonicalize a `list-quranify` type.
pub fn canonical_type(t: &str) -> Option<&'static str> {
    Some(match t.replace('_', "-").to_lowercase().as_str() {
        "language" | "languages" => "languages",
        "reciter" | "reciters" | "qari" => "reciters",
        "surah" | "surahs" => "surahs",
        "collection" | "collections" | "surah-collections" => "collections",
        "reciter-collection" | "reciter-collections" | "groups" | "group" => "reciter-collections",
        "story" | "stories" | "audio-stories" => "stories",
        "help" => "help",
        "blog" => "blog",
        "all" => "all",
        _ => return None,
    })
}

pub fn items_json(cat: &QfCatalog, typ: &str) -> Value {
    let v = match typ {
        "languages" => serde_json::to_value(&cat.site_languages),
        "reciters" => serde_json::to_value(&cat.reciters),
        "surahs" => serde_json::to_value(&cat.surahs),
        "collections" => serde_json::to_value(&cat.surah_collections),
        "reciter-collections" => serde_json::to_value(&cat.reciter_collections),
        "stories" => serde_json::to_value(&cat.audio_stories),
        "help" => Ok(Value::Array(cat.help_pages_en.clone())),
        "blog" => Ok(Value::Array(cat.blog_posts_en.clone())),
        _ => Ok(Value::Array(vec![])),
    };
    v.unwrap_or(Value::Null)
}

/// Find a catalog reciter by id or name (prefers the main index).
pub fn find_reciter<'a>(query: &str, cat: &'a QfCatalog) -> Option<&'a QfReciter> {
    let q = query.trim();
    if q.is_empty() {
        return None;
    }
    if let Ok(id) = q.parse::<i64>() {
        return cat.reciter(id);
    }
    let ql = q.to_lowercase();
    let exact: Vec<&QfReciter> = cat
        .reciters
        .iter()
        .filter(|r| r.name.to_lowercase() == ql)
        .collect();
    if let Some(e) = exact.first() {
        return Some(e);
    }
    let mut hits: Vec<&QfReciter> = cat
        .reciters
        .iter()
        .filter(|r| {
            let mut c: Vec<&str> = vec![r.name.as_str()];
            c.extend(r.name_other_languages.iter().map(String::as_str));
            names_match(q, &c)
        })
        .collect();
    if hits.is_empty() {
        hits = cat
            .reciters
            .iter()
            .filter(|r| r.name.to_lowercase().contains(&ql))
            .collect();
    }
    let mains: Vec<&QfReciter> = hits.iter().copied().filter(|r| r.in_main_index).collect();
    mains.first().or(hits.first()).copied()
}

pub fn find_story<'a>(query: &str, stories: &'a [Story]) -> Option<&'a Story> {
    let q = query.trim();
    if let Ok(id) = q.parse::<i64>() {
        if let Some(s) = stories.iter().find(|s| s.id == id) {
            return Some(s);
        }
    }
    let ql = q.to_lowercase();
    stories.iter().find(|s| {
        let blob = format!("{} {} {}", s.title, s.slug.clone().unwrap_or_default(), s.id).to_lowercase();
        blob.contains(&ql) || names_match(q, &[&s.title, s.slug.as_deref().unwrap_or("")])
    })
}
