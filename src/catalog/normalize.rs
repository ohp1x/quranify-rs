use std::collections::HashSet;
use std::hash::Hash;

use reqwest::Url;
use serde_json::Value;

use super::CatalogError;
use crate::player::sources::is_quranify_api_url;
use crate::quranify::{Access, CollectionTrack, QfCatalog};

const SECTIONS: &[&str] = &[
    "site_languages",
    "reciters",
    "surahs",
    "surah_collections",
    "reciter_collections",
    "audio_stories",
    "help_pages_en",
    "blog_posts_en",
];

pub(super) fn decode_catalog(bytes: &[u8]) -> Result<QfCatalog, CatalogError> {
    let document: Value = serde_json::from_slice(bytes).map_err(|error| {
        invalid(format!(
            "Invalid catalog JSON at line {}, column {}.",
            error.line(),
            error.column()
        ))
    })?;
    if !document
        .as_object()
        .is_some_and(|fields| SECTIONS.iter().any(|section| fields.contains_key(*section)))
    {
        return Err(invalid("Expected at least one Quranify catalog section."));
    }
    let mut catalog = serde_json::from_value(document)
        .map_err(|_| invalid("Catalog fields do not match the normalized JSON format."))?;
    normalize(&mut catalog)?;
    Ok(catalog)
}

pub(super) fn stable_https(value: &str) -> Option<Url> {
    let url = Url::parse(value).ok()?;
    (url.scheme() == "https"
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
        && !is_quranify_api_url(url.as_str()))
    .then_some(url)
}

pub(super) fn normalize(catalog: &mut QfCatalog) -> Result<(), CatalogError> {
    require_unique(catalog.reciters.iter().map(|reciter| reciter.id), "reciter IDs")?;
    require_unique(catalog.surahs.iter().map(|surah| surah.id), "surah IDs")?;
    require_unique(catalog.audio_stories.iter().map(|story| story.id), "story IDs")?;
    require_unique(
        catalog
            .site_languages
            .iter()
            .map(|language| language.code.as_str()),
        "site language codes",
    )?;
    require_unique(
        catalog
            .surah_collections
            .iter()
            .map(|collection| collection.slug.as_str()),
        "surah collection slugs",
    )?;
    require_unique(
        catalog
            .reciter_collections
            .iter()
            .map(|collection| collection.slug.as_str()),
        "reciter collection slugs",
    )?;

    for language in &mut catalog.site_languages {
        require_label(&language.code, "site language code")?;
        normalize_link(&mut language.url);
    }
    for surah in &catalog.surahs {
        require_surah(surah.id)?;
    }
    for reciter in &mut catalog.reciters {
        require_id(reciter.id, "reciter ID")?;
        for number in &reciter.surah_numbers {
            require_surah(*number)?;
        }
        let allow_streams = reciter.access() != Access::NoAudio;
        normalize_optional_link(&mut reciter.photo_url);
        normalize_optional_link(&mut reciter.page);
        normalize_tracks(&mut reciter.collection_tracks, allow_streams)?;
        for moshaf in &mut reciter.moshafs {
            if allow_streams {
                normalize_link(&mut moshaf.server);
            } else {
                moshaf.server.clear();
            }
            if !moshaf.moshaf_type.is_number() && !moshaf.moshaf_type.is_string() {
                moshaf.moshaf_type = Value::Null;
            }
            require_unique(
                moshaf.surah_list.iter().map(|row| row.surah_number),
                "surah numbers in a moshaf",
            )?;
            for row in &moshaf.surah_list {
                require_surah(row.surah_number)?;
                require_id(row.surah_id, "moshaf surah ID")?;
            }
        }
    }
    for collection in &mut catalog.surah_collections {
        require_label(&collection.slug, "surah collection slug")?;
        normalize_optional_link(&mut collection.cover_url);
        normalize_link(&mut collection.page);
        normalize_tracks(&mut collection.tracks, true)?;
        if collection.track_count == 0 {
            collection.track_count = collection.tracks.len();
        }
    }
    for collection in &mut catalog.reciter_collections {
        require_label(&collection.slug, "reciter collection slug")?;
        normalize_link(&mut collection.page);
    }
    for story in &mut catalog.audio_stories {
        require_id(story.id, "story ID")?;
        normalize_optional_link(&mut story.cover_url);
        story.free_audio_urls.retain(|_, source| {
            if story.access == "gated" {
                return false;
            }
            normalize_link(source);
            !source.is_empty()
        });
        story.languages.retain_mut(normalize_story_language);
    }
    for provenance in [&mut catalog.source, &mut catalog.retrieved_from] {
        if provenance.contains("://") {
            normalize_link(provenance);
        }
    }
    catalog.stats.retain(|_, count| count.is_number());
    catalog.help_pages_en.retain_mut(normalize_article);
    catalog.blog_posts_en.retain_mut(normalize_article);
    Ok(())
}

fn invalid(message: impl Into<String>) -> CatalogError {
    CatalogError::InvalidCatalog(message.into())
}

fn require_unique<T: Eq + Hash>(
    values: impl IntoIterator<Item = T>,
    field: &str,
) -> Result<(), CatalogError> {
    let mut seen = HashSet::new();
    if values.into_iter().any(|value| !seen.insert(value)) {
        return Err(invalid(format!("Catalog contains duplicate {field}.")));
    }
    Ok(())
}

fn require_label(value: &str, field: &str) -> Result<(), CatalogError> {
    if value.trim().is_empty() {
        return Err(invalid(format!("Missing {field}.")));
    }
    Ok(())
}

fn require_id(value: i64, field: &str) -> Result<(), CatalogError> {
    if value < 1 {
        return Err(invalid(format!("{field} must be positive.")));
    }
    Ok(())
}

fn require_surah(number: u32) -> Result<(), CatalogError> {
    if !(1..=114).contains(&number) {
        return Err(invalid("Surah numbers must be between 1 and 114."));
    }
    Ok(())
}

fn normalize_link(link: &mut String) {
    *link = stable_https(link).map(String::from).unwrap_or_default();
}

fn normalize_optional_link(link: &mut Option<String>) {
    *link = link.as_deref().and_then(stable_https).map(String::from);
}

fn normalize_tracks(tracks: &mut [CollectionTrack], allow_streams: bool) -> Result<(), CatalogError> {
    for track in tracks {
        if let Some(number) = track.surah_number {
            require_surah(number)?;
        }
        if allow_streams {
            normalize_optional_link(&mut track.audio_url);
        } else {
            track.audio_url = None;
        }
    }
    Ok(())
}

fn normalize_story_language(value: &mut Value) -> bool {
    if let Some(fields) = value.as_object_mut() {
        fields.retain(|key, value| match key.as_str() {
            "code" | "title" | "name" | "native" => value.is_string(),
            "duration_ms" | "free_duration_ms" => value.is_u64(),
            _ => false,
        });
        !fields.is_empty()
    } else {
        value.is_string()
    }
}

fn normalize_article(value: &mut Value) -> bool {
    match value {
        Value::String(url) => {
            normalize_link(url);
            !url.is_empty()
        }
        Value::Object(fields) => {
            fields.retain(|key, value| match key.as_str() {
                "url" => {
                    let Some(url) = value.as_str().and_then(stable_https) else {
                        return false;
                    };
                    *value = Value::String(url.into());
                    true
                }
                "title" | "slug" | "description" => value.is_string(),
                _ => false,
            });
            !fields.is_empty()
        }
        _ => false,
    }
}
