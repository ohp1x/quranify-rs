//! Ambil dan uraikan halaman publik Quranify (metadata/HTML saja, bukan audio).
//!
//! URL audio disusun seperti pemutar web: `server` moshaf + `surah_id`,
//! `audio_URL` track koleksi, atau `free_audio_url` cuplikan cerita.
//! Tidak memanggil `https://quranify.pro/api/` (robots.txt Disallow /api/).
//! Berkas audio tidak pernah disimpan; yang di-cache hanya HTML/JSON metadata.

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime};

use anyhow::{anyhow, bail, Result};
use regex::Regex;
use reqwest::{Client, StatusCode};
use serde_json::{json, Value};
use tokio::sync::Mutex;

use crate::names::{names_match, slugify};
use crate::paths::cache_dir;
use crate::player::sources::{is_quranify_api_url, is_quranify_media_url};
use crate::quranify::{CollectionTrack, QfMoshaf, QfReciter, Story, SurahEntry};

pub const BASE: &str = "https://quranify.pro";
pub const GATED_MESSAGE: &str = "requires quranify login/premium";
/// Jeda minimum antar permintaan HTML (±2 req/detik).
pub const MIN_INTERVAL: Duration = Duration::from_millis(500);
pub const CACHE_TTL: Duration = Duration::from_secs(24 * 3600);

#[derive(Debug)]
pub struct GatedContent;

impl std::fmt::Display for GatedContent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(GATED_MESSAGE)
    }
}
impl std::error::Error for GatedContent {}

pub fn meta_dir() -> PathBuf {
    let p = cache_dir().join("quranify-meta");
    let _ = std::fs::create_dir_all(&p);
    p
}

fn pace_lock() -> &'static Mutex<Option<Instant>> {
    static L: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();
    L.get_or_init(|| Mutex::new(None))
}

fn safe_name(s: &str) -> String {
    let re = Regex::new(r"[^a-zA-Z0-9._-]+").unwrap();
    re.replace_all(s, "_").chars().take(120).collect()
}

/// GET halaman HTML publik Quranify (bukan /api/, bukan media), cache 24 jam.
pub async fn fetch_html(client: &Client, url: &str, cache_name: Option<&str>) -> Result<String> {
    if is_quranify_api_url(url) {
        bail!("Ditolak: endpoint /api/ Quranify tidak dipanggil (robots.txt).");
    }
    if crate::player::sources::host_of(url).as_deref() != Some("quranify.pro") && is_quranify_media_url(url) {
        bail!("Ditolak: hanya halaman HTML publik quranify.pro yang dibaca, bukan media.");
    }
    let cache_path = cache_name.map(|n| meta_dir().join("html").join(format!("{}.html", safe_name(n))));
    if let Some(p) = &cache_path {
        if let Ok(m) = std::fs::metadata(p) {
            let fresh = m
                .modified()
                .ok()
                .and_then(|t| SystemTime::now().duration_since(t).ok())
                .map(|age| age < CACHE_TTL)
                .unwrap_or(false);
            if m.len() > 200 && fresh {
                if let Ok(s) = std::fs::read_to_string(p) {
                    return Ok(s);
                }
            }
        }
    }
    {
        let mut last = pace_lock().lock().await;
        if let Some(t) = *last {
            let el = t.elapsed();
            if el < MIN_INTERVAL {
                tokio::time::sleep(MIN_INTERVAL - el).await;
            }
        }
        *last = Some(Instant::now());
    }
    let resp = client
        .get(url)
        .timeout(Duration::from_secs(30))
        .header(
            "Accept",
            "text/html,application/xhtml+xml,application/json;q=0.9,*/*;q=0.8",
        )
        .header("Accept-Language", "en,id;q=0.8")
        .header("Referer", format!("{BASE}/en"))
        .send()
        .await?;
    let st = resp.status();
    if st == StatusCode::UNAUTHORIZED || st == StatusCode::FORBIDDEN {
        return Err(GatedContent.into());
    }
    if st != StatusCode::OK {
        bail!("HTTP {} untuk {url}", st.as_u16());
    }
    let text = resp.text().await?;
    if let Some(p) = &cache_path {
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(p, &text);
    }
    Ok(text)
}

/// Data flight Next.js memakai `\"` dan `\/` di dalam string skrip.
pub fn unescape_flight(html: &str) -> String {
    html.replace("\\\"", "\"").replace("\\/", "/")
}

fn scan_balanced(text: &str, start: usize, open: u8, close: u8) -> Option<&str> {
    let bytes = text.as_bytes();
    let (mut depth, mut in_str, mut esc) = (0i32, false, false);
    for (n, &ch) in bytes.iter().enumerate().skip(start) {
        if in_str {
            if esc {
                esc = false;
            } else if ch == b'\\' {
                esc = true;
            } else if ch == b'"' {
                in_str = false;
            }
            continue;
        }
        if ch == b'"' {
            in_str = true;
        } else if ch == open {
            depth += 1;
        } else if ch == close {
            depth -= 1;
            if depth == 0 {
                return text.get(start..=n);
            }
        }
    }
    None
}

/// Array JSON pertama setelah `"key":` (lewati nilai non-array).
pub fn extract_bracket_array(text: &str, key: &str) -> Option<Value> {
    let token = format!("\"{key}\":");
    let mut from = 0;
    while let Some(pos) = text[from..].find(&token).map(|p| p + from) {
        let mut i = pos + token.len();
        while i < text.len() && text.as_bytes()[i].is_ascii_whitespace() {
            i += 1;
        }
        if text.as_bytes().get(i) == Some(&b'[') {
            let raw = scan_balanced(text, i, b'[', b']')?;
            return serde_json::from_str(raw).ok();
        }
        from = pos + token.len();
    }
    None
}

pub fn extract_object_after(text: &str, key: &str) -> Option<Value> {
    let token = format!("\"{key}\":");
    let pos = text.find(&token)?;
    let mut i = pos + token.len();
    while i < text.len() && text.as_bytes()[i].is_ascii_whitespace() {
        i += 1;
    }
    if text.as_bytes().get(i) != Some(&b'{') {
        return None;
    }
    serde_json::from_str(scan_balanced(text, i, b'{', b'}')?).ok()
}

pub fn looks_like_login_wall(html: &str) -> bool {
    let low = html.to_lowercase();
    let auth = [
        "sign in to continue",
        "login to continue",
        "subscribe to listen",
        "requires premium",
        "premium-only",
        "unlock this recitation",
    ]
    .iter()
    .any(|s| low.contains(s));
    let player = html.contains("surah_list") || html.contains("audio_URL") || html.contains("reciter_audios");
    auth && !player
}

fn i64_of(v: Option<&Value>) -> Option<i64> {
    let v = v?;
    v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))
}

/// Moshaf (server + surah_list) dari halaman reciter.
pub fn parse_reciter_page(html: &str) -> Result<(Option<i64>, Option<String>, Vec<QfMoshaf>)> {
    if looks_like_login_wall(html) {
        return Err(GatedContent.into());
    }
    let text = unescape_flight(html);
    let re = Regex::new(r#"(?s)"id"\s*:\s*(\d+)\s*,\s*"name"\s*:\s*"((?:\\.|[^"\\])*)""#).unwrap();
    let moshaf_pos = text.find("\"moshaf\":");
    let mut id = None;
    let mut name = None;
    if let Some(mp) = moshaf_pos {
        // objek reciter terdekat sebelum "moshaf"
        let window_start = mp.saturating_sub(20000);
        let window_start = (window_start..mp)
            .find(|i| text.is_char_boundary(*i))
            .unwrap_or(mp);
        if let Some(c) = re.captures_iter(&text[window_start..mp]).last() {
            id = c.get(1).and_then(|m| m.as_str().parse().ok());
            let raw = c.get(2).map(|m| m.as_str()).unwrap_or("");
            name = serde_json::from_str::<String>(&format!("\"{raw}\""))
                .ok()
                .or(Some(raw.to_string()));
        }
    }
    let mut out = Vec::new();
    if let Some(Value::Array(arr)) = extract_bracket_array(&text, "moshaf") {
        for m in arr {
            let mut server = m
                .get("server")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            if !server.is_empty() && !server.ends_with('/') {
                server.push('/');
            }
            let surah_list: Vec<SurahEntry> = m
                .get("surah_list")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|s| {
                    Some(SurahEntry {
                        surah_id: i64_of(s.get("surah_id"))?,
                        surah_number: i64_of(s.get("surah_number"))? as u32,
                        hls_ready: s.get("hls_ready").and_then(Value::as_bool).unwrap_or(false),
                    })
                })
                .collect();
            out.push(QfMoshaf {
                id: i64_of(m.get("id")),
                name: m.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
                server,
                moshaf_type: m.get("moshaf_type").cloned().unwrap_or(Value::Null),
                surah_count: Some(surah_list.len() as u32),
                surah_list,
            });
        }
    }
    Ok((id, name, out))
}

fn clip_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?i)\d+\s*-\s*\d+|in salah|ayah|ayat|kursi").unwrap())
}

pub fn is_clip_title(title: &str) -> bool {
    clip_re().is_match(title)
}

/// Track koleksi termasuk audio_URL (metadata; audio tidak diunduh).
pub fn parse_collection_page(html: &str) -> Result<(String, String, Vec<CollectionTrack>)> {
    if looks_like_login_wall(html) {
        return Err(GatedContent.into());
    }
    let text = unescape_flight(html);
    let re = Regex::new(r#""slug"\s*:\s*"([^"]+)"\s*,\s*"title"\s*:\s*"((?:\\.|[^"\\])*)""#).unwrap();
    let (mut slug, mut title) = (String::new(), String::new());
    if let Some(c) = re.captures(&text) {
        slug = c[1].to_string();
        title =
            serde_json::from_str::<String>(&format!("\"{}\"", &c[2])).unwrap_or_else(|_| c[2].to_string());
    }
    let mut tracks = Vec::new();
    if let Some(Value::Array(arr)) = extract_bracket_array(&text, "surahs") {
        for t in arr {
            if !t.is_object() {
                continue;
            }
            let rec = t.get("reciter").cloned().unwrap_or(Value::Null);
            let ttitle = t.get("title").and_then(Value::as_str).unwrap_or("").to_string();
            let url = ["audio_URL", "audio_url", "audioUrl"]
                .iter()
                .find_map(|k| t.get(*k).and_then(Value::as_str))
                .map(String::from);
            tracks.push(CollectionTrack {
                id: i64_of(t.get("id")),
                is_clip_or_special: is_clip_title(&ttitle),
                title: ttitle,
                title_other_languages: Vec::new(),
                surah_number: i64_of(t.get("surah_number")).map(|n| n as u32),
                audio_url: url,
                reciter_id: i64_of(rec.get("id")),
                reciter_name: rec.get("name").and_then(Value::as_str).map(String::from),
                collection_slug: None,
                collection_title: None,
            });
        }
    }
    Ok((slug, title, tracks))
}

/// Daftar cerita + cuplikan gratis dari beranda.
pub fn parse_stories_from_home(html: &str) -> Vec<Story> {
    let text = unescape_flight(html);
    let free = extract_object_after(&text, "freeStory");
    let mut meta: Vec<Value> = Vec::new();
    let mut pos = 0;
    while let Some(i) = text[pos..].find("\"stories\":").map(|p| p + pos) {
        if let Some(Value::Array(arr)) = extract_bracket_array(&text[i..], "stories") {
            if arr.first().map(|f| f.get("is_free").is_some()).unwrap_or(false) {
                meta = arr;
                break;
            }
        }
        pos = i + 10;
    }
    let mut out: Vec<Story> = Vec::new();
    for s in meta {
        let Some(id) = i64_of(s.get("id")) else { continue };
        let is_free = s.get("is_free").and_then(Value::as_bool).unwrap_or(false);
        out.push(Story {
            id,
            title: s.get("title").and_then(Value::as_str).unwrap_or("").into(),
            description: s.get("description").and_then(Value::as_str).unwrap_or("").into(),
            is_free,
            cover_url: s.get("cover_url").and_then(Value::as_str).map(String::from),
            slug: s.get("slug").and_then(Value::as_str).map(String::from),
            languages: Vec::new(),
            free_audio_urls: Default::default(),
            access: if is_free { "free".into() } else { "gated".into() },
        });
    }
    if let Some(free) = free {
        let sid = i64_of(free.get("id"));
        let idx = out.iter().position(|s| Some(s.id) == sid);
        let mut item = idx.map(|i| out[i].clone()).unwrap_or(Story {
            id: sid.unwrap_or(0),
            is_free: true,
            access: "free".into(),
            ..Default::default()
        });
        if let Some(slug) = free.get("slug").and_then(Value::as_str) {
            item.slug = Some(slug.into());
        }
        item.is_free = true;
        item.access = "free".into();
        for ep in free
            .get("episodes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let Some(tracks) = ep.get("tracks").and_then(Value::as_object) {
                for (lang, tr) in tracks {
                    if let Some(fa) = tr.get("free_audio_url").and_then(Value::as_str) {
                        item.free_audio_urls.insert(lang.clone(), fa.into());
                        item.languages.push(json!({
                            "code": lang,
                            "title": tr.get("title").cloned().unwrap_or(Value::Null),
                            "free_duration_ms": tr.get("free_duration_ms").cloned().unwrap_or(Value::Null),
                            "duration_ms": tr.get("duration_ms").cloned().unwrap_or(Value::Null),
                        }));
                    }
                }
            }
        }
        match idx {
            Some(i) => out[i] = item,
            None if sid.is_some() => out.push(item),
            None => {}
        }
    }
    out
}

pub fn reciter_page_url(slug: &str, lang: &str) -> String {
    format!("{BASE}/{lang}/reciters/{slug}")
}
pub fn collection_page_url(slug: &str, lang: &str) -> String {
    format!("{BASE}/{lang}/collections/{slug}")
}
pub fn home_url(lang: &str) -> String {
    format!("{BASE}/{lang}")
}

/// URL MP3 seperti pemutar web: `{server}{surah_id}.mp3`.
pub fn reciter_stream_url(server: &str, surah_id: i64) -> String {
    if server.ends_with('/') {
        format!("{server}{surah_id}.mp3")
    } else {
        format!("{server}/{surah_id}.mp3")
    }
}

/// Cocokkan reciter ke slug halaman dari daftar katalog.
pub fn guess_reciter_slug(rec: &QfReciter, slugs: &[String]) -> Option<String> {
    if let Some(s) = rec.slug.as_ref().filter(|s| !s.is_empty()) {
        return Some(s.clone());
    }
    let cc = rec.country_code.clone().unwrap_or_default().to_lowercase();
    let base = slugify(&rec.name, "");
    let compact = slugify(&rec.name.replace(['\'', '’'], ""), "");
    let mut stems = vec![base.clone()];
    if compact != base {
        stems.push(compact.clone());
    }
    for stem in stems.iter().filter(|s| !s.is_empty()) {
        if !cc.is_empty() {
            let c = format!("{stem}-{cc}");
            if slugs.contains(&c) {
                return Some(c);
            }
        }
        if slugs.contains(stem) {
            return Some(stem.clone());
        }
    }
    for stem in [&compact, &base] {
        if stem.is_empty() {
            continue;
        }
        let hits: Vec<&String> = slugs
            .iter()
            .filter(|s| *s == stem || s.starts_with(&format!("{stem}-")))
            .collect();
        if hits.len() == 1 {
            return Some(hits[0].clone());
        }
    }
    let hits: Vec<&String> = slugs
        .iter()
        .filter(|s| names_match(&rec.name, &[&s.replace('-', " ")]))
        .collect();
    (hits.len() == 1).then(|| hits[0].clone())
}

pub fn load_cached_json(name: &str) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(meta_dir().join(name)).ok()?).ok()
}

pub fn save_cached_json(name: &str, data: &Value) -> Result<()> {
    let p = meta_dir().join(name);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(p, serde_json::to_string_pretty(data)?).map_err(|e| anyhow!(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECITER_HTML: &str = r#"<script>self.__next_f.push([1,"{\"reciter\":{\"id\":92,\"name\":\"Yasser Al-Dosari\",\"name_other_languages\":[\"x\"],\"moshaf\":[{\"id\":92,\"name\":\"Rewayat Hafs A'n Assem\",\"server\":\"https:\/\/media.quranify.pro\/audio\/reciter_audios\/92\/92\",\"moshaf_type\":11,\"surah_list\":[{\"surah_id\":5001,\"surah_number\":1,\"hls_ready\":true},{\"surah_id\":5108,\"surah_number\":108,\"hls_ready\":false}]}]}}"])</script>"#;

    #[test]
    fn parse_reciter_flight() {
        let (id, name, moshafs) = parse_reciter_page(RECITER_HTML).unwrap();
        assert_eq!(id, Some(92));
        assert_eq!(name.as_deref(), Some("Yasser Al-Dosari"));
        assert_eq!(moshafs.len(), 1);
        assert!(moshafs[0].server.ends_with("/92/92/"));
        assert_eq!(moshafs[0].surah_list[1].surah_id, 5108);
        assert_eq!(
            reciter_stream_url(&moshafs[0].server, 5108),
            "https://media.quranify.pro/audio/reciter_audios/92/92/5108.mp3"
        );
    }

    #[test]
    fn parse_collection_and_clips() {
        let html = r#"{\"slug\":\"sleep-mode\",\"title\":\"Sleep Mode\",\"surahs\":[{\"id\":1,\"title\":\"Al-Mulk\",\"surah_number\":67,\"audio_URL\":\"https:\/\/media.quranify.pro\/audio\/c\/1.mp3\",\"reciter\":{\"id\":92,\"name\":\"Yasser\"}},{\"id\":2,\"title\":\"Al-Baqarah 255-257\",\"surah_number\":2,\"reciter\":{\"id\":5}}]}"#;
        let (slug, title, tracks) = parse_collection_page(html).unwrap();
        assert_eq!(slug, "sleep-mode");
        assert_eq!(title, "Sleep Mode");
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].reciter_id, Some(92));
        assert!(!tracks[0].is_clip_or_special);
        assert!(tracks[1].is_clip_or_special);
        assert!(tracks[1].audio_url.is_none());
        assert!(is_clip_title("Ayatul Kursi") && is_clip_title("Al-Fatihah in salah version"));
    }

    #[test]
    fn parse_stories_free_preview() {
        let html = r#"{\"stories\":[{\"id\":4,\"title\":\"Yunus (A.S.)\",\"is_free\":true},{\"id\":2,\"title\":\"Lut (A.S.)\",\"is_free\":false}],\"freeStory\":{\"id\":4,\"slug\":\"prophet-yunus\",\"episodes\":[{\"tracks\":{\"en\":{\"title\":\"Yunus\",\"free_audio_url\":\"https:\/\/media.quranify.pro\/s\/yunus-free.mp3\"}}}]}}"#;
        let s = parse_stories_from_home(html);
        assert_eq!(s.len(), 2);
        let y = s.iter().find(|x| x.id == 4).unwrap();
        assert_eq!(
            y.free_audio_urls["en"],
            "https://media.quranify.pro/s/yunus-free.mp3"
        );
        assert_eq!(s.iter().find(|x| x.id == 2).unwrap().access, "gated");
    }

    #[test]
    fn login_wall_and_arrays() {
        assert!(looks_like_login_wall("<p>Sign in to continue</p>"));
        assert!(!looks_like_login_wall("Sign in to continue surah_list"));
        assert!(parse_reciter_page("<p>Subscribe to listen</p>").is_err());
        let v = extract_bracket_array(r#""a":"x","a":[1,"]",{"b":[2]}]"#, "a").unwrap();
        assert_eq!(v, json!([1, "]", {"b": [2]}]));
    }
}
