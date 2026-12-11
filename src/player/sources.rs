//! Audio source policy: local files, MP3Quran URLs, and Quranify streams
//! (stream only; downloads always refuse Quranify hosts).

use std::path::{Path, PathBuf};

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

use crate::download::folder_name;
use crate::providers::mp3quran::{Moshaf, Mp3Reciter};

pub const FORBIDDEN_HOSTS: &[&str] = &[
    "quranify.pro",
    "www.quranify.pro",
    "media.quranify.pro",
    "media-gateway.quranify.pro",
    "hls.quranify.pro",
    "cdn.quranify.pro",
    "api.quranify.pro",
    "quranify.com",
    "www.quranify.com",
    "media.quranify.com",
];

pub const FORBIDDEN_DOWNLOAD_MSG: &str = "Refused: Quranify media (media.quranify.pro) must not be downloaded, saved, or mirrored. Use the Quranify tab / play-quranify to stream only.";

/// Lowercase host of an http(s) URL, without port/credentials.
pub fn host_of(url: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    let host = if authority.starts_with('[') {
        authority.split(']').next().unwrap_or("").trim_start_matches('[')
    } else {
        authority.split(':').next().unwrap_or("")
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    (!host.is_empty()).then_some(host)
}

/// True if the URL points at a Quranify site/media host.
pub fn is_quranify_media_url(url: &str) -> bool {
    let Some(host) = host_of(url) else {
        return false;
    };
    FORBIDDEN_HOSTS.contains(&host.as_str())
        || host.ends_with(".quranify.pro")
        || host.ends_with(".quranify.com")
        // Also recognize Quranify-branded object storage URLs.
        || (host.ends_with(".r2.dev") && url.to_ascii_lowercase().contains("quranify"))
}

/// The Quranify `/api/` endpoint is never called (robots.txt Disallow).
pub fn is_quranify_api_url(url: &str) -> bool {
    match host_of(url) {
        Some(h) if h == "quranify.pro" || h == "www.quranify.pro" => {
            let path = url.split_once("://").map(|x| x.1).unwrap_or("");
            let path = &path[path.find('/').unwrap_or(path.len())..];
            path == "/api" || path.starts_with("/api/") || path.starts_with("/api?")
        }
        Some(h) => h.starts_with("api") && h.ends_with(".quranify.pro"),
        None => false,
    }
}

/// Make sure the source may be used. Quranify URLs are for streaming only.
pub fn assert_playable(source: &str, allow_quranify_stream: bool) -> Result<()> {
    if is_quranify_media_url(source) && !allow_quranify_stream {
        bail!(
            "Refused: Quranify media must not be downloaded or mirrored. Direct streaming is only via the Quranify tab / the play-quranify command (no files saved)."
        );
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    Local,
    Stream,
    Quranify,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub reciter_id: i64,
    pub reciter_name: String,
    pub moshaf_id: i64,
    pub moshaf_name: String,
    pub surah: u32,
    pub surah_name: String,
    pub surah_name_ar: String,
    pub source: String,
    pub origin: Origin,
    #[serde(default)]
    pub riwayah: String,
    #[serde(default)]
    pub style: String,
}

impl Track {
    /// English label (CLI).
    pub fn label(&self) -> String {
        self.label_in(crate::text::labels::Lang::En)
    }

    /// Label in the UI language (TUI toasts).
    pub fn label_in(&self, lang: crate::text::labels::Lang) -> String {
        use crate::text::labels;
        let origin = match self.origin {
            Origin::Local => "player.local",
            Origin::Quranify => "player.quranify_stream",
            Origin::Stream => "player.mp3_stream",
        };
        let title = if self.surah_name.is_empty() {
            labels::format(
                "reading.surah_number",
                lang,
                &[("surah", &self.surah.to_string())],
            )
        } else {
            self.surah_name.clone()
        };
        format!(
            "{}  ·  {:03} {}  ({})",
            self.reciter_name,
            self.surah,
            title,
            labels::t(origin, lang)
        )
    }

    pub fn is_quranify(&self) -> bool {
        self.origin == Origin::Quranify || is_quranify_media_url(&self.source)
    }
}

/// MP3Quran URL `{server}NNN.mp3` (refuses Quranify servers).
pub fn stream_url(server: &str, surah: u32) -> Result<String> {
    let mut s = server.to_string();
    if !s.ends_with('/') {
        s.push('/');
    }
    let url = format!("{s}{surah:03}.mp3");
    assert_playable(&url, false)?;
    Ok(url)
}

fn nonempty_file(p: &Path) -> bool {
    std::fs::metadata(p)
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false)
}

/// Find `NNN.mp3` in the download folder (standard or loose layout).
pub fn find_local(
    local_dir: Option<&Path>,
    reciter: &Mp3Reciter,
    moshaf: &Moshaf,
    surah: u32,
) -> Option<PathBuf> {
    let root = local_dir?;
    if !root.exists() {
        return None;
    }
    let name = format!("{surah:03}.mp3");
    let folder = folder_name(reciter, moshaf);
    for cand in [
        root.join("audio").join(&folder).join(&name),
        root.join(&folder).join(&name),
        root.join(&name),
    ] {
        if nonempty_file(&cand) {
            return Some(cand.canonicalize().unwrap_or(cand));
        }
    }
    let prefix = format!("{}_{}_", reciter.id, moshaf.id);
    for base in [root.join("audio"), root.to_path_buf()] {
        if let Ok(rd) = std::fs::read_dir(&base) {
            let mut hits: Vec<PathBuf> = rd
                .flatten()
                .filter(|e| e.file_name().to_string_lossy().starts_with(&prefix))
                .map(|e| e.path().join(&name))
                .filter(|p| nonempty_file(p))
                .collect();
            hits.sort();
            if let Some(h) = hits.into_iter().next() {
                return Some(h);
            }
        }
    }
    None
}

/// MP3Quran track: the local file if present, otherwise a stream.
pub fn resolve_track(
    reciter: &Mp3Reciter,
    moshaf: &Moshaf,
    surah: u32,
    local_dir: Option<&Path>,
    surah_name: &str,
    surah_name_ar: &str,
) -> Result<Track> {
    let (source, origin) = match find_local(local_dir, reciter, moshaf, surah) {
        Some(p) => (p.to_string_lossy().into_owned(), Origin::Local),
        None => (stream_url(&moshaf.server, surah)?, Origin::Stream),
    };
    Ok(Track::mp3quran(
        reciter,
        moshaf,
        surah,
        surah_name,
        surah_name_ar,
        source,
        origin,
    ))
}

impl Track {
    pub(crate) fn mp3quran(
        reciter: &Mp3Reciter,
        moshaf: &Moshaf,
        surah: u32,
        surah_name: &str,
        surah_name_ar: &str,
        source: String,
        origin: Origin,
    ) -> Self {
        Self {
            reciter_id: reciter.id,
            reciter_name: if reciter.name.is_empty() {
                reciter.name_en.clone()
            } else {
                reciter.name.clone()
            },
            moshaf_id: moshaf.id,
            moshaf_name: moshaf.name.clone(),
            surah,
            surah_name: surah_name.to_string(),
            surah_name_ar: surah_name_ar.to_string(),
            source,
            origin,
            riwayah: moshaf.riwayah.clone(),
            style: moshaf.style.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_detection() {
        assert!(is_quranify_media_url(
            "https://media.quranify.pro/audio/reciter_audios/92/92/1.mp3"
        ));
        assert!(is_quranify_media_url("https://QURANIFY.pro/en"));
        assert!(is_quranify_media_url("https://x.quranify.com/a.mp3"));
        assert!(is_quranify_media_url("https://hls.quranify.pro:443/a.m3u8"));
        assert!(!is_quranify_media_url("https://server8.mp3quran.net/afs/001.mp3"));
        assert!(!is_quranify_media_url("https://notquranify.pro/x"));
        assert!(!is_quranify_media_url("/home/user/001.mp3"));
        assert!(is_quranify_api_url("https://quranify.pro/api/reciters"));
        assert!(is_quranify_api_url("https://quranify.pro/api"));
        assert!(is_quranify_api_url("https://api-web.quranify.pro/x"));
        assert!(!is_quranify_api_url("https://quranify.pro/en/reciters"));
    }

    #[test]
    fn stream_url_building() {
        assert_eq!(
            stream_url("https://server8.mp3quran.net/afs", 1).unwrap(),
            "https://server8.mp3quran.net/afs/001.mp3"
        );
        assert_eq!(
            stream_url("https://server8.mp3quran.net/afs/", 108).unwrap(),
            "https://server8.mp3quran.net/afs/108.mp3"
        );
        assert!(stream_url("https://media.quranify.pro/audio/reciter_audios/92/92/", 1).is_err());
        assert!(assert_playable("https://media.quranify.pro/a.mp3", true).is_ok());
        assert!(assert_playable("https://media.quranify.pro/a.mp3", false).is_err());
    }
}
