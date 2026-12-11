//! Download and export Quran text, translations, and chapter metadata.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{bail, Result};
use reqwest::Client;
use serde_json::{json, Value};

use crate::providers::tanzil::{
    fetch_metadata, fetch_quran_text, fetch_translation, parse_metadata, parse_tanzil_verses,
    translation_info,
};

use super::corpus::{script_source_filename, store_corpus};
use super::Verses;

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
    let meta_raw = fetch_metadata(client).await?;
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
