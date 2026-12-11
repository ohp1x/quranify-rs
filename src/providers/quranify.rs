//! Resolve authorized Quranify catalog entries into playable streams.

use std::collections::BTreeMap;

use crate::catalog::{Access, QfCatalog, QfMoshaf, QfReciter, Story, SurahCollection, SurahEntry};
use crate::player::sources::{Origin, Track};

pub const GATED_MESSAGE: &str = "requires quranify login/premium";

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

/// A stream track from an authorized Quranify catalog.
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
            t.collection_title.as_deref().unwrap_or("collection"),
            num,
            &title,
            &ar,
            url,
        ));
    }
    if tracks.is_empty() {
        return StreamResolution::fail(
            ResStatus::NotFound,
            format!("No collection streams available for {}.", rec.name),
        );
    }
    StreamResolution {
        status: ResStatus::Ok,
        tracks,
        message: None,
        missing: vec![],
    }
}

/// Resolve reciter streams using the loaded catalog.
pub fn resolve_reciter_offline(
    rec: &QfReciter,
    surahs: Option<&[u32]>,
    moshaf_id: Option<i64>,
    cat: &QfCatalog,
) -> StreamResolution {
    if rec.access() == Access::NoAudio {
        return StreamResolution::fail(
            ResStatus::NotFound,
            rec.reason.clone().unwrap_or_else(|| "No audio available.".into()),
        );
    }
    let usable: Vec<&QfMoshaf> = rec
        .moshafs
        .iter()
        .filter(|m| !m.server.is_empty() && !m.surah_list.is_empty())
        .collect();
    if usable.is_empty() {
        if !rec.collection_tracks.is_empty() {
            return tracks_from_collection(rec, surahs, cat);
        }
        return StreamResolution::fail(
            ResStatus::NotFound,
            rec.reason.clone().unwrap_or_else(|| "No audio available.".into()),
        );
    }
    let moshaf = moshaf_id
        .and_then(|id| usable.iter().find(|m| m.id == Some(id)).copied())
        .unwrap_or(usable[0]);
    let separator = if moshaf.server.ends_with('/') { "" } else { "/" };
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
        let url = format!("{}{separator}{}.mp3", moshaf.server, row.surah_id);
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
        let mut msg = format!("Surah not available for {}.", rec.name);
        if !missing.is_empty() {
            msg.push_str(&format!(" Missing: {missing:?}."));
        }
        let mut r = StreamResolution::fail(ResStatus::NotFound, msg);
        r.missing = missing;
        return r;
    }
    StreamResolution {
        status: ResStatus::Ok,
        tracks,
        message: (!missing.is_empty()).then(|| format!("Surah not available: {missing:?}")),
        missing,
    }
}

/// Return the collection streams and the number of tracks without a stream.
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

pub fn resolve_collection_offline(col: &SurahCollection, cat: &QfCatalog) -> StreamResolution {
    let (tracks, gated) = collection_tracks_offline(col, cat);
    if tracks.is_empty() {
        return if gated > 0 {
            StreamResolution::fail(ResStatus::Gated, GATED_MESSAGE)
        } else {
            StreamResolution::fail(
                ResStatus::NotFound,
                format!("Collection {:?} has no available stream.", col.slug),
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

/// Free preview of a prophet story (other stories: Quranify login/premium).
pub fn resolve_story_offline(story: &Story, audio_lang: &str) -> StreamResolution {
    if !story.is_free_preview() {
        return StreamResolution::fail(ResStatus::Gated, GATED_MESSAGE);
    }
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
        &format!("{} (free preview)", story.title),
        "",
        url,
    );
    StreamResolution {
        status: ResStatus::Ok,
        tracks: vec![t],
        message: Some("Free preview.".into()),
        missing: vec![],
    }
}
