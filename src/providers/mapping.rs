//! Mapping Quranify items to open-source equivalents (MP3Quran).

use std::collections::BTreeMap;

use serde::Serialize;

use crate::catalog::{CollectionTrack, QfCatalog, QfReciter};
use crate::providers::mp3quran::{Moshaf, Mp3Catalog, Mp3Reciter};
use crate::text::names::{is_hafs_murattal, last_names_match, similarity};

pub const NAME_THRESHOLD: f64 = 0.45;
pub const QURANIFY_ONLY_NOTE: &str = "quranify only, view on quranify.pro";

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ReciterMap {
    Mapped {
        source: &'static str,
        score: f64,
        reason: String,
        mp3quran_reciter_id: i64,
        mp3quran_reciter_name: String,
        moshaf_id: Option<i64>,
        moshaf_name: Option<String>,
        surah_count: Option<usize>,
        complete: Option<bool>,
        server: Option<String>,
    },
    QuranifyOnly {
        score: f64,
        reason: String,
        page: String,
        note: &'static str,
    },
}

impl ReciterMap {
    pub fn is_mapped(&self) -> bool {
        matches!(self, ReciterMap::Mapped { .. })
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum TrackMap {
    Mapped {
        source: &'static str,
        mp3quran_reciter_id: i64,
        mp3quran_reciter_name: String,
        moshaf_id: Option<i64>,
        surah_number: u32,
        url: String,
        reason: String,
    },
    QuranifyOnly {
        reason: String,
        page: String,
        note: &'static str,
    },
}

impl TrackMap {
    pub fn is_mapped(&self) -> bool {
        matches!(self, TrackMap::Mapped { .. })
    }
}

fn round3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

pub fn preferred_moshaf(rec: &Mp3Reciter) -> Option<&Moshaf> {
    let pref: Vec<&Moshaf> = rec
        .moshafs
        .iter()
        .filter(|m| m.complete && is_hafs_murattal(&m.name, m.rewaya_id))
        .collect();
    if pref.len() == 1 {
        return Some(pref[0]);
    }
    if let Some(m) = rec.moshafs.iter().find(|m| m.complete && m.style == "murattal") {
        return Some(m);
    }
    rec.moshafs.iter().max_by_key(|m| m.surah_count)
}

pub fn qf_reciter_page(r: &QfReciter) -> String {
    r.page
        .clone()
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| "https://quranify.pro/en/reciters".into())
}

/// Find the most similar MP3Quran reciter (the id is used only if the name is similar too).
pub fn map_reciter(qf: &QfReciter, mp3: &Mp3Catalog) -> ReciterMap {
    let name = qf.name.as_str();
    let placeholder = qf.name_is_placeholder;
    let mut best: Option<&Mp3Reciter> = None;
    let mut best_score = 0.0;
    let mut reason = String::new();
    if let Some(cand) = mp3.reciters.iter().find(|r| r.id == qf.id) {
        if !name.is_empty() && !placeholder {
            let score = similarity(name, &cand.name);
            if score >= 0.35 {
                best = Some(cand);
                best_score = score.max(0.85);
                reason = "same id+name as MP3Quran".into();
            }
        }
    }
    if !name.is_empty() && !placeholder {
        for rec in &mp3.reciters {
            let mut score = similarity(name, &rec.name);
            if !rec.name_en.is_empty() {
                score = score.max(similarity(name, &rec.name_en));
            }
            if score > best_score {
                best = Some(rec);
                best_score = score;
                reason = "name match".into();
            }
        }
    }
    let last_ok = best.map(|b| last_names_match(name, &b.name)).unwrap_or(false);
    let mut accept = false;
    if best.is_some() && reason.starts_with("same id+name") && best_score >= 0.35 {
        accept = true;
    } else if best.is_some() && last_ok && best_score >= NAME_THRESHOLD {
        accept = true;
        reason = format!("{reason} + family name");
    } else if best.is_some() && best_score >= 0.93 {
        accept = true;
    }
    match best {
        Some(b) if accept => {
            let p = preferred_moshaf(b);
            ReciterMap::Mapped {
                source: "mp3quran",
                score: round3(best_score),
                reason,
                mp3quran_reciter_id: b.id,
                mp3quran_reciter_name: b.name.clone(),
                moshaf_id: p.map(|m| m.id),
                moshaf_name: p.map(|m| m.name.clone()),
                surah_count: p.map(|m| m.surah_count),
                complete: p.map(|m| m.complete),
                server: p.map(|m| m.server.clone()),
            }
        }
        _ => ReciterMap::QuranifyOnly {
            score: if best.is_some() { round3(best_score) } else { 0.0 },
            reason: "no confident name match on MP3Quran".into(),
            page: qf_reciter_page(qf),
            note: QURANIFY_ONLY_NOTE,
        },
    }
}

pub fn build_reciter_maps(qf: &QfCatalog, mp3: &Mp3Catalog) -> BTreeMap<i64, ReciterMap> {
    qf.reciters.iter().map(|r| (r.id, map_reciter(r, mp3))).collect()
}

/// Map a collection track to a full surah on MP3Quran, if possible.
pub fn map_track(
    track: &CollectionTrack,
    page: &str,
    mp3: &Mp3Catalog,
    maps: &BTreeMap<i64, ReciterMap>,
) -> TrackMap {
    let only = |reason: &str| TrackMap::QuranifyOnly {
        reason: reason.into(),
        page: if page.is_empty() {
            "https://quranify.pro/en/collections".into()
        } else {
            page.into()
        },
        note: QURANIFY_ONLY_NOTE,
    };
    if track.is_clip_or_special {
        return only("clip / ayah range / special version (e.g. 'in salah', Ayatul Kursi)");
    }
    let mapping = track.reciter_id.and_then(|id| maps.get(&id));
    let Some(ReciterMap::Mapped {
        mp3quran_reciter_id,
        mp3quran_reciter_name,
        moshaf_id,
        server,
        ..
    }) = mapping
    else {
        return only("reciter not mapped to MP3Quran");
    };
    let (Some(surah), Some(server)) = (track.surah_number, server.as_ref()) else {
        return only("surah or server incomplete");
    };
    let moshaf = mp3
        .reciters
        .iter()
        .find(|r| r.id == *mp3quran_reciter_id)
        .and_then(|r| r.moshafs.iter().find(|m| Some(m.id) == *moshaf_id));
    if let Some(m) = moshaf {
        if !m.surah_list.contains(&surah) {
            return only(&format!("surah {surah} is not in the selected MP3Quran moshaf"));
        }
    }
    let base = if server.ends_with('/') {
        server.clone()
    } else {
        format!("{server}/")
    };
    TrackMap::Mapped {
        source: "mp3quran",
        mp3quran_reciter_id: *mp3quran_reciter_id,
        mp3quran_reciter_name: mp3quran_reciter_name.clone(),
        moshaf_id: *moshaf_id,
        surah_number: surah,
        url: format!("{base}{surah:03}.mp3"),
        reason: "full surah from a mapped reciter".into(),
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Coverage {
    pub reciters_total: usize,
    pub reciters_mapped: usize,
    pub reciters_quranify_only: usize,
    pub collection_tracks_total: usize,
    pub collection_tracks_mapped: usize,
    pub collection_tracks_clips: usize,
    pub stories_total: usize,
    pub stories_mapped: usize,
    pub stories_quranify_only: usize,
}

pub fn coverage_summary(qf: &QfCatalog, maps: &BTreeMap<i64, ReciterMap>, mp3: &Mp3Catalog) -> Coverage {
    let mapped = qf
        .reciters
        .iter()
        .filter(|r| maps.get(&r.id).map(ReciterMap::is_mapped).unwrap_or(false))
        .count();
    let mut total = 0;
    let mut tm = 0;
    let mut clips = 0;
    for c in &qf.surah_collections {
        for t in &c.tracks {
            total += 1;
            if map_track(t, &c.page, mp3, maps).is_mapped() {
                tm += 1;
            } else if t.is_clip_or_special {
                clips += 1;
            }
        }
    }
    Coverage {
        reciters_total: qf.reciters.len(),
        reciters_mapped: mapped,
        reciters_quranify_only: qf.reciters.len() - mapped,
        collection_tracks_total: total,
        collection_tracks_mapped: tm,
        collection_tracks_clips: clips,
        stories_total: qf.audio_stories.len(),
        stories_mapped: 0,
        stories_quranify_only: qf.audio_stories.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::mp3quran::tests::sample_catalog;

    fn qf(id: i64, name: &str) -> QfReciter {
        QfReciter {
            id,
            name: name.into(),
            ..Default::default()
        }
    }

    #[test]
    fn map_known_by_id_and_name() {
        let mp3 = sample_catalog();
        let a = map_reciter(&qf(123, "Mishary Rashid Alafasy"), &mp3);
        assert!(matches!(
            a,
            ReciterMap::Mapped {
                mp3quran_reciter_id: 123,
                ..
            }
        ));
        let s = map_reciter(&qf(54, "Abdulrahman Al-Sudais"), &mp3);
        assert!(matches!(
            s,
            ReciterMap::Mapped {
                mp3quran_reciter_id: 54,
                ..
            }
        ));
    }

    #[test]
    fn unknown_is_quranify_only() {
        let mp3 = sample_catalog();
        let r = map_reciter(&qf(99999, "Someone Completely Fictional Qari"), &mp3);
        match r {
            ReciterMap::QuranifyOnly { note, page, .. } => {
                assert!(note.contains("quranify.pro") || page.contains("quranify.pro"))
            }
            _ => panic!("expected quranify_only"),
        }
    }

    #[test]
    fn shared_first_names_not_confused() {
        let mut mp3 = sample_catalog();
        let mut ab = mp3.reciters[0].clone();
        ab.id = 51;
        ab.name = "Abdulbasit Abdulsamad".into();
        ab.name_en = ab.name.clone();
        mp3.reciters.push(ab);
        assert!(!map_reciter(&qf(1033, "Abdulbasit Qobilov"), &mp3).is_mapped());
    }

    #[test]
    fn clip_tracks_stay_quranify_only() {
        let mp3 = sample_catalog();
        let mut maps = BTreeMap::new();
        maps.insert(123, map_reciter(&qf(123, "Mishary Rashid Alafasy"), &mp3));
        let clip = CollectionTrack {
            title: "Al-Baqarah 257-274".into(),
            surah_number: Some(2),
            reciter_id: Some(123),
            is_clip_or_special: true,
            ..Default::default()
        };
        assert!(!map_track(&clip, "https://quranify.pro/en/collections/x", &mp3, &maps).is_mapped());
        let full = CollectionTrack {
            title: "Al-Kahf".into(),
            surah_number: Some(18),
            reciter_id: Some(123),
            ..Default::default()
        };
        match map_track(&full, "", &mp3, &maps) {
            TrackMap::Mapped { url, .. } => {
                assert!(url.ends_with("018.mp3"));
                assert!(!url.contains("quranify.pro"));
            }
            _ => panic!("expected mapped"),
        }
    }
}
