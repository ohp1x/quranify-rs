//! Arabic text (Uthmani / simple / simple-clean) and translations from Tanzil.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use anyhow::{bail, Result};
use regex::Regex;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::http::{get_bytes, post_form};
use crate::paths::{cache_dir, Settings};

pub const TANZIL_TEXT: &str = "https://tanzil.net/pub/download/index.php";
pub const TANZIL_META: &str = "https://tanzil.net/res/text/metadata/quran-data.xml";
pub const SCRIPT_TYPES: &[&str] = &["uthmani", "simple", "simple-clean"];

/// id Tanzil → (url, label)
pub const TRANSLATIONS: &[(&str, &str, &str)] = &[
    (
        "en.sahih",
        "https://tanzil.net/trans/en.sahih",
        "English — Saheeh International",
    ),
    (
        "id.indonesian",
        "https://tanzil.net/trans/id.indonesian",
        "Indonesian — Ministry of Religious Affairs (Kemenag RI)",
    ),
    (
        "en.pickthall",
        "https://tanzil.net/trans/en.pickthall",
        "English — Pickthall",
    ),
    (
        "en.yusufali",
        "https://tanzil.net/trans/en.yusufali",
        "English — Yusuf Ali",
    ),
    (
        "id.muntakhab",
        "https://tanzil.net/trans/id.muntakhab",
        "Indonesian — Quraish Shihab (if available)",
    ),
];

pub type Verses = BTreeMap<(u32, u32), String>;

pub fn translation_info(id: &str) -> Option<(&'static str, &'static str)> {
    TRANSLATIONS
        .iter()
        .find(|(t, _, _)| *t == id)
        .map(|(_, u, l)| (*u, *l))
}

/// Parse the `surah|ayah|text` format (`#` lines are ignored).
pub fn parse_tanzil_verses(text: &str) -> Verses {
    let mut out = Verses::new();
    for line in text.lines() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.splitn(3, '|');
        let (Some(s), Some(a), Some(t)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        let (Ok(s), Ok(a)) = (s.trim().trim_start_matches('\u{feff}').parse(), a.trim().parse()) else {
            continue;
        };
        out.insert((s, a), t.trim_end_matches('\r').to_string());
    }
    out
}

pub async fn fetch_quran_text(client: &Client, quran_type: &str) -> Result<Vec<u8>> {
    let qt = quran_type.trim().to_lowercase();
    let mut fields: Vec<(&str, &str)> = vec![("quranType", &qt), ("outType", "txt-2"), ("agree", "true")];
    if qt == "uthmani" {
        fields.extend([("marks", "true"), ("sajdah", "true"), ("rub", "true")]);
    }
    post_form(client, TANZIL_TEXT, &fields, Duration::from_secs(90)).await
}

pub async fn fetch_translation(client: &Client, id: &str) -> Result<Vec<u8>> {
    let Some((url, _)) = translation_info(id) else {
        bail!("Unknown translation: {id}");
    };
    get_bytes(client, url, Duration::from_secs(90)).await
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SurahMeta {
    pub id: u32,
    pub name_ar: String,
    pub name_en: String,
    pub name_transliteration: String,
    pub revelation_type: String,
    pub revelation_order: u32,
    pub ayah_count: u32,
    pub rukus: u32,
}

/// Parse `quran-data.xml` (`<sura .../>` elements inside `<suras>`).
pub fn parse_metadata(xml: &str) -> Vec<SurahMeta> {
    static TAG: OnceLock<Regex> = OnceLock::new();
    static ATTR: OnceLock<Regex> = OnceLock::new();
    let tag = TAG.get_or_init(|| Regex::new(r"<sura\s+([^>]*?)/?>").unwrap());
    let attr = ATTR.get_or_init(|| Regex::new(r#"(\w+)\s*=\s*"([^"]*)""#).unwrap());
    let section = xml
        .find("<suras")
        .and_then(|s| xml[s..].find("</suras>").map(|e| &xml[s..s + e]))
        .unwrap_or(xml);
    let mut out = Vec::new();
    for cap in tag.captures_iter(section) {
        let attrs: HashMap<&str, &str> = attr
            .captures_iter(cap.get(1).unwrap().as_str())
            .map(|c| (c.get(1).unwrap().as_str(), c.get(2).unwrap().as_str()))
            .collect();
        let num = |k: &str| attrs.get(k).and_then(|v| v.parse().ok()).unwrap_or(0);
        let s = |k: &str| attrs.get(k).map(|v| v.to_string()).unwrap_or_default();
        if num("index") == 0 {
            continue;
        }
        out.push(SurahMeta {
            id: num("index"),
            name_ar: s("name"),
            name_en: s("ename"),
            name_transliteration: s("tname"),
            revelation_type: s("type"),
            revelation_order: num("order"),
            ayah_count: num("ayas"),
            rukus: num("rukus"),
        });
    }
    out
}

pub fn script_source_filename(quran_type: &str) -> String {
    format!("tanzil-quran-{quran_type}.txt")
}

fn corpus_cache() -> &'static Mutex<HashMap<String, std::sync::Arc<Verses>>> {
    static C: OnceLock<Mutex<HashMap<String, std::sync::Arc<Verses>>>> = OnceLock::new();
    C.get_or_init(Default::default)
}

/// Negative cache: do not scan the disk every frame when the corpus is missing.
fn misses() -> &'static Mutex<HashMap<String, std::time::Instant>> {
    static M: OnceLock<Mutex<HashMap<String, std::time::Instant>>> = OnceLock::new();
    M.get_or_init(Default::default)
}

const MISS_TTL: std::time::Duration = std::time::Duration::from_secs(30);

fn extra_roots() -> &'static Mutex<Vec<PathBuf>> {
    static R: OnceLock<Mutex<Vec<PathBuf>>> = OnceLock::new();
    R.get_or_init(Default::default)
}

/// Register the text data folder (the user's out_dir) so the corpus is found.
pub fn add_text_root(p: &Path) {
    let mut roots = extra_roots().lock().unwrap();
    if !roots.iter().any(|r| r == p) {
        roots.push(p.to_path_buf());
        corpus_cache().lock().unwrap().clear();
        misses().lock().unwrap().clear();
    }
}

/// Folders where `tanzil-quran-*.txt` may be stored.
pub fn source_dirs(extra: Option<&Path>) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(e) = extra {
        roots.push(e.to_path_buf());
    }
    roots.extend(extra_roots().lock().unwrap().iter().cloned());
    roots.push(Settings::load().out_path());
    roots.push(cache_dir().join("text"));
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd.join("quran-data"));
    }
    let mut out: Vec<PathBuf> = Vec::new();
    for r in roots {
        for d in [r.join("text").join("sources"), r.join("sources"), r.clone()] {
            if !out.contains(&d) {
                out.push(d);
            }
        }
    }
    out
}

/// Corpus for one script from local files (no network).
pub fn load_script_corpus(quran_type: &str, extra: Option<&Path>) -> Option<std::sync::Arc<Verses>> {
    let qt = quran_type.trim().to_lowercase();
    if !SCRIPT_TYPES.contains(&qt.as_str()) {
        return None;
    }
    if let Some(c) = corpus_cache().lock().unwrap().get(&qt) {
        return Some(c.clone());
    }
    if extra.is_none() {
        if let Some(t) = misses().lock().unwrap().get(&qt) {
            if t.elapsed() < MISS_TTL {
                return None;
            }
        }
    }
    let name = script_source_filename(&qt);
    for dir in source_dirs(extra) {
        let p = dir.join(&name);
        if let Ok(m) = std::fs::metadata(&p) {
            if m.len() > 1000 {
                if let Ok(raw) = std::fs::read_to_string(&p) {
                    let v = parse_tanzil_verses(&raw);
                    if !v.is_empty() {
                        let arc = std::sync::Arc::new(v);
                        corpus_cache().lock().unwrap().insert(qt, arc.clone());
                        return Some(arc);
                    }
                }
            }
        }
    }
    misses().lock().unwrap().insert(qt, std::time::Instant::now());
    None
}

pub fn store_corpus(quran_type: &str, verses: Verses) {
    misses().lock().unwrap().remove(quran_type);
    corpus_cache()
        .lock()
        .unwrap()
        .insert(quran_type.to_string(), std::sync::Arc::new(verses));
}

/// Ayahs in a given script (None for uthmani: the ayahs.json text is already Uthmani).
pub fn lookup_script_ayah(quran_type: &str, surah: u32, ayah: u32) -> Option<String> {
    if quran_type.is_empty() || quran_type == "uthmani" {
        return None;
    }
    load_script_corpus(quran_type, None)?.get(&(surah, ayah)).cloned()
}

/// Download the Tanzil text bundle and write `ayahs.json`, `surahs.json`,
/// `quran.json`, and `by-surah/NNN.json` to `<out>/text/`.
pub async fn write_text_bundle(
    client: &Client,
    out_dir: &Path,
    translation_ids: &[String],
    log: &(dyn Fn(String) + Send + Sync),
) -> Result<PathBuf> {
    let text_dir = out_dir.join("text");
    let sources = text_dir.join("sources");
    let by_surah = text_dir.join("by-surah");
    std::fs::create_dir_all(&sources)?;
    std::fs::create_dir_all(&by_surah)?;

    log("Downloading Uthmani Arabic text from Tanzil…".into());
    let uthmani_raw = fetch_quran_text(client, "uthmani").await?;
    std::fs::write(sources.join("tanzil-quran-uthmani.txt"), &uthmani_raw)?;
    let arabic = parse_tanzil_verses(&String::from_utf8_lossy(&uthmani_raw));

    for (qt, label) in [
        ("simple", "simple (recommended for terminals)"),
        ("simple-clean", "simple without harakat"),
    ] {
        log(format!("Downloading Tanzil Arabic text {label}…"));
        match fetch_quran_text(client, qt).await {
            Ok(raw) => {
                std::fs::write(sources.join(script_source_filename(qt)), &raw)?;
                let parsed = parse_tanzil_verses(&String::from_utf8_lossy(&raw));
                if !parsed.is_empty() {
                    store_corpus(qt, parsed);
                }
            }
            Err(e) => log(format!(
                "Failed to download {qt}: {e} (display modes will normalize the Uthmani text)."
            )),
        }
    }

    let mut translations: BTreeMap<String, Verses> = BTreeMap::new();
    for tid in translation_ids {
        let Some((_, label)) = translation_info(tid) else {
            log(format!("Skipping unknown translation: {tid}"));
            continue;
        };
        log(format!("Downloading translation {label}…"));
        let raw = fetch_translation(client, tid).await?;
        std::fs::write(sources.join(format!("tanzil-{tid}.txt")), &raw)?;
        translations.insert(tid.clone(), parse_tanzil_verses(&String::from_utf8_lossy(&raw)));
    }

    log("Downloading Tanzil chapter metadata…".into());
    let meta_raw = get_bytes(client, TANZIL_META, Duration::from_secs(60)).await?;
    std::fs::write(sources.join("tanzil-quran-data.xml"), &meta_raw)?;
    if arabic.len() != 6236 {
        bail!("Uthmani text is incomplete ({} ayahs).", arabic.len());
    }
    let surahs = parse_metadata(&String::from_utf8_lossy(&meta_raw));
    if surahs.len() != 114 {
        bail!("Tanzil metadata does not contain 114 surahs ({}).", surahs.len());
    }
    let empty = Verses::new();
    let indonesian = translations.get("id.indonesian").unwrap_or(&empty);
    let english = translations
        .get("en.sahih")
        .or_else(|| translations.get("en.pickthall"))
        .unwrap_or(&empty);

    let mut ayahs: Vec<Value> = Vec::with_capacity(arabic.len());
    for ((s, a), text) in &arabic {
        let mut row = serde_json::Map::new();
        row.insert("surah".into(), json!(s));
        row.insert("ayah".into(), json!(a));
        row.insert("arabic".into(), json!(text));
        row.insert(
            "id".into(),
            json!(indonesian.get(&(*s, *a)).cloned().unwrap_or_default()),
        );
        row.insert(
            "en".into(),
            json!(english.get(&(*s, *a)).cloned().unwrap_or_default()),
        );
        for (tid, verses) in &translations {
            if tid == "id.indonesian" || tid == "en.sahih" {
                continue;
            }
            row.insert(
                tid.clone(),
                json!(verses.get(&(*s, *a)).cloned().unwrap_or_default()),
            );
        }
        ayahs.push(Value::Object(row));
    }
    std::fs::write(text_dir.join("ayahs.json"), serde_json::to_string_pretty(&ayahs)?)?;
    std::fs::write(
        text_dir.join("surahs.json"),
        serde_json::to_string_pretty(&surahs)?,
    )?;
    let trans_labels: serde_json::Map<String, Value> = translations
        .keys()
        .filter_map(|t| translation_info(t).map(|(_, l)| (t.clone(), json!(l))))
        .collect();
    let combined = json!({
        "source": {
            "arabic": "Tanzil Project (https://tanzil.net) — Uthmani. Verbatim copy; the text must not be modified. Credit the source and link to tanzil.net.",
            "translations": trans_labels,
            "metadata": "Tanzil quran-data.xml (CC BY)",
        },
        "surahs": surahs,
        "ayahs": ayahs,
    });
    std::fs::write(text_dir.join("quran.json"), serde_json::to_string(&combined)?)?;
    for s in &surahs {
        let rows: Vec<&Value> = ayahs
            .iter()
            .filter(|r| r["surah"].as_u64() == Some(s.id as u64))
            .collect();
        let mut doc = serde_json::to_value(s)?;
        doc["ayahs"] = json!(rows);
        std::fs::write(
            by_surah.join(format!("{:03}.json", s.id)),
            serde_json::to_string_pretty(&doc)?,
        )?;
    }
    log(format!(
        "Text ready: {} ayahs, 114 surahs → {}",
        ayahs.len(),
        text_dir.display()
    ));
    Ok(text_dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_verses_and_meta() {
        let v = parse_tanzil_verses("1|1|بسم\n1|2|الحمد\n# comment\nbad line\n108|3|x\r\n");
        assert_eq!(v.len(), 3);
        assert_eq!(v[&(1, 2)], "الحمد");
        assert_eq!(v[&(108, 3)], "x");
        let xml = r#"<quran><suras alias="chapters">
<sura index="1" ayas="7" start="0" name="الفاتحة" tname="Al-Faatiha" ename="The Opening" type="Meccan" order="5" rukus="1" />
<sura index="2" ayas="286" start="7" name="البقرة" tname="Al-Baqara" ename="The Cow" type="Medinan" order="87" rukus="40" />
</suras><juzs><juz index="1" sura="1" aya="1"/></juzs></quran>"#;
        let m = parse_metadata(xml);
        assert_eq!(m.len(), 2);
        assert_eq!(m[1].ayah_count, 286);
        assert_eq!(m[0].name_en, "The Opening");
        assert_eq!(m[1].revelation_type, "Medinan");
    }
}
