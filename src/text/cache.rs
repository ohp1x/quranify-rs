//! Arabic text + translations (Tanzil) for the player panel, with an XDG cache.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use anyhow::{bail, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::paths::{cache_dir, Settings};
use crate::providers::tanzil::{self, parse_tanzil_verses};

use super::corpus::{self, script_source_filename};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Verse {
    pub surah: u32,
    pub ayah: u32,
    #[serde(default)]
    pub arabic: String,
    /// Indonesian translation (Kemenag).
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub en: String,
}

fn memory() -> &'static Mutex<HashMap<u32, Vec<Verse>>> {
    static M: OnceLock<Mutex<HashMap<u32, Vec<Verse>>>> = OnceLock::new();
    M.get_or_init(Default::default)
}

fn text_roots(extra: Option<&Path>) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(e) = extra {
        roots.push(e.to_path_buf());
    }
    roots.push(Settings::load().out_path());
    roots.push(cache_dir().join("text"));
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd.join("quran-data"));
    }
    roots.dedup();
    roots
}

fn rows_from_value(v: &Value, surah: u32) -> Vec<Verse> {
    let arr = match v {
        Value::Array(a) => a.clone(),
        Value::Object(o) => o
            .get("ayahs")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    arr.into_iter()
        .filter_map(|r| serde_json::from_value::<Verse>(r).ok())
        .filter(|r| r.surah == surah)
        .collect()
}

/// Find surah text in a local folder (by-surah or ayahs.json).
pub fn lookup_local(surah: u32, extra: Option<&Path>) -> Option<Vec<Verse>> {
    for root in text_roots(extra) {
        for p in [
            root.join("text")
                .join("by-surah")
                .join(format!("{surah:03}.json")),
            root.join("by-surah").join(format!("{surah:03}.json")),
            root.join("text").join("ayahs.json"),
            root.join("ayahs.json"),
        ] {
            let Ok(raw) = std::fs::read_to_string(&p) else {
                continue;
            };
            let Ok(v) = serde_json::from_str::<Value>(&raw) else {
                continue;
            };
            let rows = rows_from_value(&v, surah);
            if !rows.is_empty() {
                return Some(rows);
            }
        }
    }
    None
}

/// Surah text from memory or disk (no network).
pub fn load_surah_verses(surah: u32, extra: Option<&Path>) -> Option<Vec<Verse>> {
    if let Some(extra) = extra {
        corpus::add_text_root(extra);
    }
    if let Some(v) = memory().lock().unwrap().get(&surah) {
        return Some(v.clone());
    }
    let rows = lookup_local(surah, extra)?;
    memory().lock().unwrap().insert(surah, rows.clone());
    Some(rows)
}

/// Download once (Uthmani, simple, Indonesian, English), then cache all 114 surahs in XDG.
pub async fn fetch_and_cache(client: &Client, surah: u32) -> Result<Vec<Verse>> {
    let arabic = parse_tanzil_verses(&String::from_utf8_lossy(
        &tanzil::fetch_quran_text(client, "uthmani").await?,
    ));
    if arabic.is_empty() {
        bail!("Tanzil text is empty");
    }
    let indonesian = match tanzil::fetch_translation(client, "id.indonesian").await {
        Ok(b) => parse_tanzil_verses(&String::from_utf8_lossy(&b)),
        Err(_) => Default::default(),
    };
    let english = match tanzil::fetch_translation(client, "en.sahih").await {
        Ok(b) => parse_tanzil_verses(&String::from_utf8_lossy(&b)),
        Err(_) => Default::default(),
    };
    let text_dir = cache_dir().join("text");
    let src_dir = text_dir.join("sources");
    let by = text_dir.join("by-surah");
    std::fs::create_dir_all(&src_dir)?;
    std::fs::create_dir_all(&by)?;
    if let Ok(raw) = tanzil::fetch_quran_text(client, "simple").await {
        let _ = std::fs::write(src_dir.join(script_source_filename("simple")), &raw);
        let parsed = parse_tanzil_verses(&String::from_utf8_lossy(&raw));
        if !parsed.is_empty() {
            corpus::store_corpus("simple", parsed);
        }
    }
    let mut grouped: HashMap<u32, Vec<Verse>> = HashMap::new();
    for ((s, a), text) in &arabic {
        grouped.entry(*s).or_default().push(Verse {
            surah: *s,
            ayah: *a,
            arabic: text.clone(),
            id: indonesian.get(&(*s, *a)).cloned().unwrap_or_default(),
            en: english.get(&(*s, *a)).cloned().unwrap_or_default(),
        });
    }
    for (s, rows) in &grouped {
        let doc = json!({"id": s, "ayahs": rows});
        let _ = std::fs::write(
            by.join(format!("{s:03}.json")),
            serde_json::to_string_pretty(&doc).unwrap_or_default(),
        );
    }
    let mut mem = memory().lock().unwrap();
    for (s, rows) in grouped {
        mem.insert(s, rows);
    }
    Ok(mem.get(&surah).cloned().unwrap_or_default())
}

pub fn clear_memory_cache() {
    memory().lock().unwrap().clear();
}
