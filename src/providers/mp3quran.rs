//! MP3Quran API v3 reciter catalog (per-surah download/stream source).

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::providers::http::get_bytes;
use crate::text::names::{is_hafs_murattal, names_match, style_of};

pub const API_RECITERS: &str = "https://mp3quran.net/api/v3/reciters?language=";
pub const API_RIWAYAT: &str = "https://mp3quran.net/api/v3/riwayat?language=";
const CACHE_TTL: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Moshaf {
    pub id: i64,
    pub name: String,
    pub riwayah: String,
    pub rewaya_id: Option<i64>,
    pub server: String,
    pub surah_list: Vec<u32>,
    pub surah_count: usize,
    pub surah_total: usize,
    pub complete: bool,
    pub style: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Mp3Reciter {
    pub id: i64,
    pub name: String,
    pub name_en: String,
    pub letter: Option<String>,
    pub moshafs: Vec<Moshaf>,
}

impl Mp3Reciter {
    pub fn has_complete(&self) -> bool {
        self.moshafs.iter().any(|m| m.complete)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Mp3Catalog {
    pub lang: String,
    pub riwayat: BTreeMap<i64, String>,
    pub reciters: Vec<Mp3Reciter>,
}

pub fn norm_lang(lang: &str) -> &'static str {
    if lang.to_lowercase().starts_with("ar") {
        "ar"
    } else {
        "eng"
    }
}

fn as_i64(v: &Value) -> Option<i64> {
    v.as_i64()
        .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
}

pub fn parse_riwayat(raw: &Value) -> BTreeMap<i64, String> {
    raw.get("riwayat")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|it| Some((as_i64(it.get("id")?)?, it.get("name")?.as_str()?.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

/// Parse the MP3Quran `reciters` response into a normalized structure.
pub fn parse_reciters(
    display: &Value,
    riwayat: &BTreeMap<i64, String>,
    eng_names: &BTreeMap<i64, String>,
) -> Vec<Mp3Reciter> {
    let full: HashSet<u32> = (1..=114).collect();
    let mut out = Vec::new();
    for raw in display
        .get("reciters")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(id) = raw.get("id").and_then(as_i64) else {
            continue;
        };
        let name = raw
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let name_en = eng_names.get(&id).cloned().unwrap_or_else(|| name.clone());
        let mut moshafs = Vec::new();
        for m in raw.get("moshaf").and_then(Value::as_array).into_iter().flatten() {
            let Some(mid) = m.get("id").and_then(as_i64) else {
                continue;
            };
            let mname = m
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let surah_list: Vec<u32> = match m.get("surah_list") {
                Some(Value::String(s)) => s.split(',').filter_map(|x| x.trim().parse().ok()).collect(),
                Some(Value::Array(a)) => a.iter().filter_map(|x| as_i64(x).map(|n| n as u32)).collect(),
                _ => Vec::new(),
            };
            let surah_total = m
                .get("surah_total")
                .and_then(as_i64)
                .map(|n| n as usize)
                .unwrap_or(surah_list.len());
            let set: HashSet<u32> = surah_list.iter().copied().collect();
            let complete = surah_total == 114 && set == full;
            let rewaya_id = m.get("rewaya_id").and_then(as_i64);
            let riwayah = rewaya_id
                .and_then(|r| riwayat.get(&r).cloned())
                .unwrap_or_else(|| mname.split(" - ").next().unwrap_or("").to_string());
            moshafs.push(Moshaf {
                id: mid,
                style: style_of(&mname).to_string(),
                name: mname,
                riwayah,
                rewaya_id,
                server: m
                    .get("server")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                surah_count: surah_list.len(),
                surah_list,
                surah_total,
                complete,
            });
        }
        out.push(Mp3Reciter {
            id,
            name,
            name_en,
            letter: raw.get("letter").and_then(Value::as_str).map(String::from),
            moshafs,
        });
    }
    out
}

async fn fetch_json(client: &Client, url: &str) -> Result<Value> {
    let bytes = get_bytes(client, url, Duration::from_secs(60)).await?;
    serde_json::from_slice(&bytes).with_context(|| format!("invalid JSON from {url}"))
}

/// Fetch the full catalog (all reciters + moshafs) from MP3Quran API v3.
async fn fetch_catalog(client: &Client, lang: &str) -> Result<Mp3Catalog> {
    let display = fetch_json(client, &format!("{API_RECITERS}{lang}")).await?;
    let riwayat_raw = fetch_json(client, &format!("{API_RIWAYAT}{lang}"))
        .await
        .unwrap_or(Value::Null);
    let riwayat = parse_riwayat(&riwayat_raw);
    let mut eng_names = BTreeMap::new();
    if lang != "eng" {
        if let Ok(eng) = fetch_json(client, &format!("{API_RECITERS}eng")).await {
            for r in eng
                .get("reciters")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if let (Some(id), Some(n)) = (
                    r.get("id").and_then(as_i64),
                    r.get("name").and_then(Value::as_str),
                ) {
                    eng_names.insert(id, n.to_string());
                }
            }
        }
    }
    let catalog = Mp3Catalog {
        lang: lang.to_string(),
        reciters: parse_reciters(&display, &riwayat, &eng_names),
        riwayat,
    };
    if catalog.reciters.is_empty() {
        bail!("MP3Quran returned an empty reciter catalog");
    }
    Ok(catalog)
}

fn read_cache(path: &Path, lang: &str) -> Option<(Mp3Catalog, bool)> {
    let mut file = fs::File::open(path).ok()?;
    let fresh = file.metadata().ok()?.modified().ok()?.elapsed().ok()? < CACHE_TTL;
    let catalog: Mp3Catalog = serde_json::from_reader(&mut file).ok()?;
    (catalog.lang == lang && !catalog.reciters.is_empty()).then_some((catalog, fresh))
}

fn write_cache(path: &Path, catalog: &Mp3Catalog) -> Result<()> {
    let parent = path.parent().context("missing MP3Quran cache directory")?;
    fs::create_dir_all(parent)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer(file.as_file_mut(), catalog)?;
    file.flush()?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

/// Load a cached catalog or refresh it from MP3Quran. Offline calls use disk only.
pub async fn load_catalog_for(client: &Client, lang: &str, offline: bool) -> Result<Mp3Catalog> {
    let lang = norm_lang(lang);
    let path = crate::paths::cache_dir()
        .join("catalog")
        .join(format!("mp3quran-v3-{lang}.json"));
    let cached = read_cache(&path, lang);
    if offline || cached.as_ref().is_some_and(|(_, fresh)| *fresh) {
        return cached
            .map(|(catalog, _)| catalog)
            .context("No cached MP3Quran catalog. Connect once to load it.");
    }
    match fetch_catalog(client, lang).await {
        Ok(catalog) => {
            let _ = write_cache(&path, &catalog);
            Ok(catalog)
        }
        Err(error) => cached.map(|(catalog, _)| catalog).ok_or(error),
    }
}

pub async fn load_catalog(client: &Client, lang: &str) -> Result<Mp3Catalog> {
    load_catalog_for(client, lang, false).await
}

/// Reciters matching an id or (part of) a name.
pub fn reciter_hits<'a>(catalog: &'a Mp3Catalog, query: &str) -> Vec<&'a Mp3Reciter> {
    let q = query.trim();
    if q.is_empty() {
        return catalog.reciters.iter().collect();
    }
    if let Ok(id) = q.parse::<i64>() {
        return catalog.reciters.iter().filter(|r| r.id == id).collect();
    }
    catalog
        .reciters
        .iter()
        .filter(|r| names_match(q, &[&r.name, &r.name_en]))
        .collect()
}

pub fn match_reciters<'a>(catalog: &'a Mp3Catalog, queries: &[String]) -> (Vec<&'a Mp3Reciter>, Vec<String>) {
    let mut found: Vec<&Mp3Reciter> = Vec::new();
    let mut seen = HashSet::new();
    let mut errors = Vec::new();
    for query in queries {
        let q = query.trim();
        if q.is_empty() {
            continue;
        }
        let hits = reciter_hits(catalog, q);
        let is_id = q.parse::<i64>().is_ok();
        if hits.is_empty() {
            errors.push(format!("No MP3Quran reciter matches {query:?}."));
        } else if hits.len() == 1 || is_id {
            if seen.insert(hits[0].id) {
                found.push(hits[0]);
            }
        } else {
            let mut lines = vec![format!(
                "{query:?} matches {} reciters; please be more specific or use an id:",
                hits.len()
            )];
            for r in hits {
                lines.push(format!("    {:>5}  {}", r.id, r.name));
            }
            errors.push(lines.join("\n"));
        }
    }
    (found, errors)
}

/// Choose moshafs: explicit ids, all, the only one, or a complete Hafs Murattal.
pub fn select_moshafs<'a>(
    reciter: &'a Mp3Reciter,
    moshaf_ids: &[i64],
    all_moshafs: bool,
) -> (Vec<&'a Moshaf>, Option<String>) {
    let available = &reciter.moshafs;
    if !moshaf_ids.is_empty() {
        let picked: Vec<&Moshaf> = available.iter().filter(|m| moshaf_ids.contains(&m.id)).collect();
        let mut missing: Vec<i64> = moshaf_ids
            .iter()
            .copied()
            .filter(|id| !picked.iter().any(|m| m.id == *id))
            .collect();
        missing.sort();
        missing.dedup();
        let note = (!missing.is_empty()).then(|| {
            format!(
                "{}: moshaf {:?} not found. Available: {}.",
                reciter.name,
                missing,
                available
                    .iter()
                    .map(|m| m.id.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        });
        return (picked, note);
    }
    if all_moshafs || available.len() == 1 {
        return (available.iter().collect(), None);
    }
    let mut preferred: Vec<&Moshaf> = available
        .iter()
        .filter(|m| m.complete && is_hafs_murattal(&m.name, m.rewaya_id))
        .collect();
    if preferred.len() != 1 {
        preferred = available
            .iter()
            .filter(|m| m.complete && m.style == "murattal" && m.rewaya_id == Some(1))
            .collect();
    }
    if preferred.len() == 1 {
        let chosen = preferred[0];
        let note = format!(
            "{}: automatically chose moshaf {} ({}, {} surahs). There are {} other moshafs; use --moshaf ID or --all-moshafs.",
            reciter.name,
            chosen.id,
            chosen.name,
            chosen.surah_count,
            available.len() - 1
        );
        return (vec![chosen], Some(note));
    }
    let mut lines = vec![format!(
        "{} has {} moshafs. Choose --moshaf ID or --all-moshafs:",
        reciter.name,
        available.len()
    )];
    for m in available {
        lines.push(format!(
            "    moshaf {:<6}  {} — {:<8}  {} surahs ({})",
            m.id,
            m.riwayah,
            m.style,
            m.surah_count,
            if m.complete { "complete" } else { "partial" }
        ));
    }
    (Vec::new(), Some(lines.join("\n")))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    pub fn sample_catalog() -> Mp3Catalog {
        let all: Vec<String> = (1..=114).map(|n| n.to_string()).collect();
        let display = json!({"reciters": [
            {"id": 123, "name": "Mishary Alafasy", "letter": "M", "moshaf": [
                {"id": 123, "name": "Rewayat Hafs A'n Assem - Murattal", "rewaya_id": 1,
                 "server": "https://server8.mp3quran.net/afs/", "surah_total": 114, "surah_list": all.join(",")},
                {"id": 999, "name": "Rewayat Hafs A'n Assem - Mojawwad", "rewaya_id": 1,
                 "server": "https://server8.mp3quran.net/afs/mj/", "surah_total": 3, "surah_list": "1,2,3"}
            ]},
            {"id": 54, "name": "Abdulrahman Alsudaes", "moshaf": [
                {"id": 54, "name": "Rewayat Hafs A'n Assem - Murattal", "rewaya_id": "1",
                 "server": "https://server11.mp3quran.net/sds/", "surah_total": 114, "surah_list": all.join(",")}
            ]},
            {"id": 92, "name": "Yasser Al-Dosari", "moshaf": [
                {"id": 92, "name": "Rewayat Hafs A'n Assem - Murattal", "rewaya_id": 1,
                 "server": "https://server11.mp3quran.net/yasser/", "surah_total": 114, "surah_list": all.join(",")}
            ]}
        ]});
        let riw = parse_riwayat(&json!({"riwayat": [{"id": 1, "name": "Rewayat Hafs A'n Assem"}]}));
        Mp3Catalog {
            lang: "eng".into(),
            reciters: parse_reciters(&display, &riw, &BTreeMap::new()),
            riwayat: riw,
        }
    }

    #[test]
    fn parse_and_complete() {
        let cat = sample_catalog();
        assert_eq!(cat.reciters.len(), 3);
        let a = &cat.reciters[0];
        assert!(a.moshafs[0].complete);
        assert!(!a.moshafs[1].complete);
        assert_eq!(a.moshafs[0].riwayah, "Rewayat Hafs A'n Assem");
        assert_eq!(a.moshafs[1].style, "mojawwad");
        assert_eq!(cat.reciters[1].moshafs[0].rewaya_id, Some(1));
    }

    #[test]
    fn hits_and_select() {
        let cat = sample_catalog();
        assert_eq!(reciter_hits(&cat, "alafasy").len(), 1);
        assert_eq!(reciter_hits(&cat, "54")[0].name, "Abdulrahman Alsudaes");
        let (found, errs) = match_reciters(&cat, &["alafasy".into(), "sudais".into(), "zzz".into()]);
        assert_eq!(found.len(), 2);
        assert_eq!(errs.len(), 1);
        let (picked, note) = select_moshafs(found[0], &[], false);
        assert_eq!(picked.len(), 1);
        assert_eq!(picked[0].id, 123);
        assert!(note.unwrap().contains("automatically"));
        let (picked, _) = select_moshafs(found[0], &[999], false);
        assert_eq!(picked[0].id, 999);
        let (picked, _) = select_moshafs(found[0], &[], true);
        assert_eq!(picked.len(), 2);
    }
}
