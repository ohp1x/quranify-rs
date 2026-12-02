//! Katalog metadata Quranify (snapshot dibundel dari halaman publik) dan
//! resolusi aliran seperti pemutar web mereka — **hanya aliran**.
//!
//! Tidak mengunduh `media.quranify.pro` (audio, gambar, transkrip .json.gz)
//! dan tidak memanggil `/api/` (robots.txt Disallow).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use reqwest::Client;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::names::names_match;
use crate::player::sources::{is_quranify_media_url, Origin, Track};
use crate::qf_pages::{self, GatedContent, GATED_MESSAGE};

pub const CATALOG_JSON: &str = include_str!("../data/quranify_catalog.json");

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
    #[serde(rename = "audio_URL", default)]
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

    /// Nama surah tersedia (moshaf + koleksi).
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

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct QfSurah {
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
        self.is_free || self.access == "free"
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
            .unwrap_or_default()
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

/// Katalog dibundel (diurai sekali).
pub fn catalog() -> &'static QfCatalog {
    static C: OnceLock<QfCatalog> = OnceLock::new();
    C.get_or_init(|| serde_json::from_str(CATALOG_JSON).expect("quranify_catalog.json valid"))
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

/// Kanonisasi tipe `list-quranify`.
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

/// Cari reciter katalog dari id atau nama (utamakan indeks utama).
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResStatus {
    Ok,
    Gated,
    NotFound,
    Error,
}

#[derive(Debug, Clone)]
pub struct StreamResolution {
    pub status: ResStatus,
    pub tracks: Vec<Track>,
    pub message: Option<String>,
    pub missing: Vec<u32>,
}

impl StreamResolution {
    pub fn ok(&self) -> bool {
        self.status == ResStatus::Ok && !self.tracks.is_empty()
    }
    fn fail(status: ResStatus, msg: impl Into<String>) -> Self {
        Self {
            status,
            tracks: vec![],
            message: Some(msg.into()),
            missing: vec![],
        }
    }
}

/// Track aliran Quranify (URL dari pemutar web; hanya host Quranify/publik).
#[allow(clippy::too_many_arguments)]
pub fn qf_track(
    reciter_id: i64,
    reciter_name: &str,
    moshaf_id: i64,
    moshaf_name: &str,
    surah: u32,
    surah_name: &str,
    surah_name_ar: &str,
    source: &str,
) -> Track {
    Track {
        reciter_id,
        reciter_name: if reciter_name.is_empty() {
            "Quranify".into()
        } else {
            reciter_name.into()
        },
        moshaf_id,
        moshaf_name: moshaf_name.into(),
        surah,
        surah_name: surah_name.into(),
        surah_name_ar: surah_name_ar.into(),
        source: source.into(),
        origin: Origin::Quranify,
        riwayah: moshaf_name.into(),
        style: String::new(),
    }
}

fn tracks_from_collection(rec: &QfReciter, surahs: Option<&[u32]>, cat: &QfCatalog) -> StreamResolution {
    let mut tracks = Vec::new();
    for t in &rec.collection_tracks {
        let Some(url) = t.audio_url.as_deref().filter(|u| !u.is_empty()) else {
            continue;
        };
        let num = t.surah_number.unwrap_or(0);
        if let Some(w) = surahs {
            if !w.contains(&num) {
                continue;
            }
        }
        let (trans, ar) = cat.surah_names(num);
        let title = if t.title.is_empty() {
            trans
        } else {
            t.title.clone()
        };
        tracks.push(qf_track(
            rec.id,
            &rec.name,
            0,
            t.collection_title.as_deref().unwrap_or("koleksi"),
            num,
            &title,
            &ar,
            url,
        ));
    }
    if tracks.is_empty() {
        return StreamResolution::fail(
            ResStatus::NotFound,
            format!("Tidak ada track koleksi publik untuk {}.", rec.name),
        );
    }
    StreamResolution {
        status: ResStatus::Ok,
        tracks,
        message: None,
        missing: vec![],
    }
}

/// Moshaf reciter dari katalog; jika kosong, dari cache/halaman HTML publik.
pub async fn reciter_moshafs(
    client: &Client,
    rec: &QfReciter,
    cat: &QfCatalog,
) -> anyhow::Result<Vec<QfMoshaf>> {
    if !rec.moshafs.is_empty() || rec.access.is_some() {
        return Ok(rec.moshafs.clone());
    }
    let cache_key = format!("reciters/{}.json", rec.id);
    if let Some(v) = qf_pages::load_cached_json(&cache_key) {
        if let Ok(m) =
            serde_json::from_value::<Vec<QfMoshaf>>(v.get("moshafs").cloned().unwrap_or(Value::Null))
        {
            if !m.is_empty() {
                return Ok(m);
            }
        }
    }
    let Some(slug) = qf_pages::guess_reciter_slug(rec, &cat.reciter_page_slugs) else {
        anyhow::bail!(rec.reason.clone().unwrap_or_else(|| format!(
            "Tidak ada halaman publik reciter untuk {:?} (id {}).",
            rec.name, rec.id
        )));
    };
    let html = qf_pages::fetch_html(
        client,
        &qf_pages::reciter_page_url(&slug, "en"),
        Some(&format!("reciter-{slug}")),
    )
    .await?;
    let (_, _, moshafs) = qf_pages::parse_reciter_page(&html)?;
    let _ = qf_pages::save_cached_json(
        &cache_key,
        &serde_json::json!({"id": rec.id, "slug": slug, "moshafs": moshafs}),
    );
    Ok(moshafs)
}

/// Resolusi sinkron dari katalog dibundel (tanpa jaringan).
pub fn resolve_reciter_offline(
    rec: &QfReciter,
    surahs: Option<&[u32]>,
    moshaf_id: Option<i64>,
    cat: &QfCatalog,
) -> StreamResolution {
    resolve_with_moshafs(rec, &rec.moshafs, surahs, moshaf_id, cat)
}

fn resolve_with_moshafs(
    rec: &QfReciter,
    moshafs: &[QfMoshaf],
    surahs: Option<&[u32]>,
    moshaf_id: Option<i64>,
    cat: &QfCatalog,
) -> StreamResolution {
    if rec.access() == Access::NoAudio && moshafs.is_empty() {
        return StreamResolution::fail(
            ResStatus::NotFound,
            rec.reason
                .clone()
                .unwrap_or_else(|| "Tidak ada audio publik (no audio found).".into()),
        );
    }
    let usable: Vec<&QfMoshaf> = moshafs
        .iter()
        .filter(|m| !m.server.is_empty() && !m.surah_list.is_empty())
        .collect();
    if usable.is_empty() {
        if !rec.collection_tracks.is_empty() {
            return tracks_from_collection(rec, surahs, cat);
        }
        return StreamResolution::fail(
            ResStatus::NotFound,
            rec.reason
                .clone()
                .unwrap_or_else(|| "Tidak ada audio publik (no audio found).".into()),
        );
    }
    let moshaf = moshaf_id
        .and_then(|id| usable.iter().find(|m| m.id == Some(id)).copied())
        .unwrap_or(usable[0]);
    let by_num: BTreeMap<u32, &SurahEntry> = moshaf.surah_list.iter().map(|s| (s.surah_number, s)).collect();
    let wanted: Vec<u32> = match surahs {
        Some(w) if !w.is_empty() => w.to_vec(),
        _ => by_num.keys().copied().collect(),
    };
    let mut tracks = Vec::new();
    let mut missing = Vec::new();
    for n in wanted {
        let Some(row) = by_num.get(&n) else {
            missing.push(n);
            continue;
        };
        let url = qf_pages::reciter_stream_url(&moshaf.server, row.surah_id);
        let (trans, ar) = cat.surah_names(n);
        tracks.push(qf_track(
            rec.id,
            &rec.name,
            moshaf.id.unwrap_or(0),
            &moshaf.name,
            n,
            &trans,
            &ar,
            &url,
        ));
    }
    if tracks.is_empty() {
        let mut msg = format!("Surah tidak tersedia untuk {}.", rec.name);
        if !missing.is_empty() {
            msg.push_str(&format!(" Tidak ada: {missing:?}."));
        }
        let mut r = StreamResolution::fail(ResStatus::NotFound, msg);
        r.missing = missing;
        return r;
    }
    StreamResolution {
        status: ResStatus::Ok,
        tracks,
        message: (!missing.is_empty()).then(|| format!("Surah tidak tersedia: {missing:?}")),
        missing,
    }
}

/// Resolusi reciter + surah (katalog → cache → HTML publik bila perlu).
pub async fn resolve_reciter_surahs(
    client: &Client,
    query: &str,
    surahs: Option<&[u32]>,
    moshaf_id: Option<i64>,
) -> StreamResolution {
    let cat = catalog();
    let Some(rec) = find_reciter(query, cat) else {
        return StreamResolution::fail(
            ResStatus::NotFound,
            format!("Reciter Quranify tidak ditemukan: {query:?}"),
        );
    };
    if rec.access() == Access::NoAudio && rec.moshafs.is_empty() && rec.access.is_some() {
        return resolve_reciter_offline(rec, surahs, moshaf_id, cat);
    }
    if rec.access() == Access::StreamCollection && rec.moshafs.is_empty() {
        return tracks_from_collection(rec, surahs, cat);
    }
    match reciter_moshafs(client, rec, cat).await {
        Ok(m) => resolve_with_moshafs(rec, &m, surahs, moshaf_id, cat),
        Err(e) if e.downcast_ref::<GatedContent>().is_some() => {
            StreamResolution::fail(ResStatus::Gated, GATED_MESSAGE)
        }
        Err(e) => {
            if !rec.collection_tracks.is_empty() {
                tracks_from_collection(rec, surahs, cat)
            } else {
                StreamResolution::fail(ResStatus::NotFound, e.to_string())
            }
        }
    }
}

/// Track koleksi dari katalog (atau halaman HTML jika katalog tidak punya URL).
pub fn collection_tracks_offline(col: &SurahCollection, cat: &QfCatalog) -> (Vec<Track>, usize) {
    let mut gated = 0;
    let mut out = Vec::new();
    for t in &col.tracks {
        let Some(url) = t.audio_url.as_deref().filter(|u| !u.is_empty()) else {
            gated += 1;
            continue;
        };
        let n = t.surah_number.unwrap_or(0);
        let (trans, ar) = cat.surah_names(n);
        let title = if t.title.is_empty() {
            trans
        } else {
            t.title.clone()
        };
        out.push(qf_track(
            t.reciter_id.unwrap_or(0),
            t.reciter_name.as_deref().unwrap_or(""),
            0,
            &col.title,
            n,
            &title,
            &ar,
            url,
        ));
    }
    (out, gated)
}

pub async fn resolve_collection(client: &Client, slug: &str) -> StreamResolution {
    let cat = catalog();
    let mut col = cat.collection(slug).cloned();
    let needs_fetch = col
        .as_ref()
        .map(|c| c.tracks.iter().all(|t| t.audio_url.is_none()))
        .unwrap_or(true);
    if needs_fetch {
        let key = format!("collections/{slug}.json");
        let cached = qf_pages::load_cached_json(&key)
            .and_then(|v| serde_json::from_value::<SurahCollection>(v).ok())
            .filter(|c| !c.tracks.is_empty());
        let fetched = match cached {
            Some(c) => Ok(c),
            None => {
                let url = qf_pages::collection_page_url(slug, "en");
                match qf_pages::fetch_html(client, &url, Some(&format!("collection-{slug}"))).await {
                    Ok(html) => {
                        qf_pages::parse_collection_page(&html).map(|(s, t, tracks)| SurahCollection {
                            slug: if s.is_empty() { slug.to_string() } else { s },
                            title: if t.is_empty() { slug.to_string() } else { t },
                            track_count: tracks.len(),
                            tracks,
                            page: url.clone(),
                            ..Default::default()
                        })
                    }
                    Err(e) => Err(e),
                }
            }
        };
        match fetched {
            Ok(c) => {
                let _ = qf_pages::save_cached_json(&key, &serde_json::to_value(&c).unwrap_or_default());
                col = Some(c);
            }
            Err(e) if e.downcast_ref::<GatedContent>().is_some() => {
                return StreamResolution::fail(ResStatus::Gated, GATED_MESSAGE)
            }
            Err(e) => {
                if col.is_none() {
                    return StreamResolution::fail(ResStatus::Error, e.to_string());
                }
            }
        }
    }
    let Some(col) = col else {
        return StreamResolution::fail(ResStatus::NotFound, format!("Koleksi tidak ditemukan: {slug:?}"));
    };
    let (tracks, gated) = collection_tracks_offline(&col, cat);
    if tracks.is_empty() {
        return if gated > 0 {
            StreamResolution::fail(ResStatus::Gated, GATED_MESSAGE)
        } else {
            StreamResolution::fail(
                ResStatus::NotFound,
                format!("Koleksi {slug:?} tidak punya URL audio publik."),
            )
        };
    }
    StreamResolution {
        status: ResStatus::Ok,
        tracks,
        message: None,
        missing: vec![],
    }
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

/// Cuplikan gratis cerita nabi (cerita lain: login/premium Quranify).
pub fn resolve_story_offline(story: &Story, audio_lang: &str) -> StreamResolution {
    let url = story
        .free_audio_urls
        .get(audio_lang)
        .or_else(|| story.free_audio_urls.get("en"))
        .or_else(|| story.free_audio_urls.values().next());
    let Some(url) = url else {
        return StreamResolution::fail(ResStatus::Gated, GATED_MESSAGE);
    };
    let t = qf_track(
        0,
        "Quranify Stories",
        0,
        "audio-stories",
        0,
        &format!("{} (cuplikan gratis)", story.title),
        "",
        url,
    );
    StreamResolution {
        status: ResStatus::Ok,
        tracks: vec![t],
        message: Some("Cuplikan gratis (bukan episode penuh).".into()),
        missing: vec![],
    }
}

pub async fn resolve_story(client: &Client, query: &str, audio_lang: &str) -> StreamResolution {
    let cat = catalog();
    let mut stories = cat.audio_stories.clone();
    if stories.is_empty() {
        let cached = qf_pages::load_cached_json("stories.json")
            .and_then(|v| serde_json::from_value::<Vec<Story>>(v).ok())
            .filter(|s| !s.is_empty());
        stories = match cached {
            Some(s) => s,
            None => match qf_pages::fetch_html(client, &qf_pages::home_url("en"), Some("home-en")).await {
                Ok(html) => {
                    let s = qf_pages::parse_stories_from_home(&html);
                    let _ = qf_pages::save_cached_json(
                        "stories.json",
                        &serde_json::to_value(&s).unwrap_or_default(),
                    );
                    s
                }
                Err(e) if e.downcast_ref::<GatedContent>().is_some() => {
                    return StreamResolution::fail(ResStatus::Gated, GATED_MESSAGE)
                }
                Err(e) => return StreamResolution::fail(ResStatus::Error, e.to_string()),
            },
        };
    }
    match find_story(query, &stories) {
        Some(s) => resolve_story_offline(s, audio_lang),
        None => StreamResolution::fail(
            ResStatus::NotFound,
            format!("Cerita nabi tidak ditemukan: {query:?}"),
        ),
    }
}

/// Semua URL di katalog yang dipakai untuk aliran harus host Quranify/publik
/// (dipakai tes untuk memastikan tidak ada jalur unduh).
pub fn all_stream_urls(cat: &QfCatalog) -> Vec<String> {
    let mut v = Vec::new();
    for r in &cat.reciters {
        for m in &r.moshafs {
            for s in &m.surah_list {
                v.push(qf_pages::reciter_stream_url(&m.server, s.surah_id));
            }
        }
    }
    for c in &cat.surah_collections {
        v.extend(c.tracks.iter().filter_map(|t| t.audio_url.clone()));
    }
    v.retain(|u| is_quranify_media_url(u));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_catalog_counts() {
        let c = catalog();
        assert_eq!(c.reciters.len(), 89);
        assert_eq!(c.surahs.len(), 114);
        assert_eq!(c.surah_collections.len(), 11);
        assert_eq!(c.reciter_collections.len(), 9);
        assert_eq!(c.audio_stories.len(), 5);
        assert_eq!(c.site_languages.len(), 8);
        let tracks: usize = c.surah_collections.iter().map(|x| x.tracks.len()).sum();
        assert_eq!(tracks, 159);
        assert_eq!(c.reciters.iter().filter(|r| r.playable()).count(), 75);
        assert_eq!(c.reciters.iter().filter(|r| r.in_main_index).count(), 72);
    }

    #[test]
    fn find_and_resolve_yasser() {
        let c = catalog();
        let r = find_reciter("yasser", c).unwrap();
        assert_eq!(r.id, 92);
        assert_eq!(find_reciter("92", c).unwrap().id, 92);
        let res = resolve_reciter_offline(r, Some(&[108, 1]), None, c);
        assert!(res.ok());
        assert_eq!(res.tracks.len(), 2);
        assert_eq!(res.tracks[0].surah, 108);
        assert!(res.tracks[0]
            .source
            .starts_with("https://media.quranify.pro/audio/reciter_audios/92/"));
        assert!(res.tracks[0].source.ends_with(".mp3"));
        assert_eq!(res.tracks[0].origin, Origin::Quranify);
        assert_eq!(res.tracks[0].surah_name, "Al-Kawthar");
    }

    #[test]
    fn collection_only_and_no_audio() {
        let c = catalog();
        let umair = c.reciter(1030).unwrap();
        assert_eq!(umair.access(), Access::StreamCollection);
        let res = resolve_reciter_offline(umair, None, None, c);
        assert_eq!(res.tracks.len(), 29);
        let annuri = c.reciter(1040).unwrap();
        assert!(!annuri.playable());
        let res = resolve_reciter_offline(annuri, None, None, c);
        assert_eq!(res.status, ResStatus::NotFound);
    }

    #[test]
    fn stories_free_and_gated() {
        let c = catalog();
        let y = find_story("yunus", &c.audio_stories).unwrap();
        assert!(resolve_story_offline(y, "en").ok());
        let lut = find_story("lut", &c.audio_stories).unwrap();
        let r = resolve_story_offline(lut, "en");
        assert_eq!(r.status, ResStatus::Gated);
        assert_eq!(r.message.as_deref(), Some(GATED_MESSAGE));
    }

    #[test]
    fn collections_resolve_offline() {
        let c = catalog();
        let sleep = c.collection("sleep-mode").unwrap();
        let (tracks, gated) = collection_tracks_offline(sleep, c);
        assert_eq!(tracks.len(), 4);
        assert_eq!(gated, 0);
        assert!(all_stream_urls(c).len() > 7000);
        assert_eq!(canonical_type("qari"), Some("reciters"));
        assert_eq!(canonical_type("nope"), None);
    }
}
