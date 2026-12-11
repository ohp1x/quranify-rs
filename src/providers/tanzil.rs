//! Tanzil endpoints and parsers for Quran text, translations, and chapter metadata.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::Duration;

use anyhow::{bail, Result};
use regex::Regex;
use reqwest::Client;
use serde::{Deserialize, Serialize};

use super::http::{get_bytes, post_form};
use crate::text::Verses;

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

pub(crate) async fn fetch_metadata(client: &Client) -> Result<Vec<u8>> {
    get_bytes(client, TANZIL_META, Duration::from_secs(60)).await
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
