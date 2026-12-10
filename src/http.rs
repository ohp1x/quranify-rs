//! HTTP: shared client, resumable downloads, and disk-space checks.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use futures_util::StreamExt;
use reqwest::header::{CONTENT_LENGTH, CONTENT_RANGE, RANGE};
use reqwest::{Client, StatusCode};
use tokio::io::AsyncWriteExt;

use crate::player::sources::{is_quranify_media_url, FORBIDDEN_DOWNLOAD_MSG};

pub const USER_AGENT: &str = concat!(
    "quranify-rs/",
    env!("CARGO_PKG_VERSION"),
    " (open educational downloader; +https://github.com/upiksaleh/quranify-rs; +https://mp3quran.net; +https://tanzil.net)"
);
pub const HTTP_TIMEOUT: Duration = Duration::from_secs(60);
pub const MAX_RETRIES: u32 = 5;

pub fn client() -> Client {
    Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::limited(8))
        .build()
        .expect("klien HTTP")
}

async fn backoff(attempt: u32) {
    tokio::time::sleep(Duration::from_millis(1500 * (attempt as u64 + 1))).await;
}

/// GET with retries; only status 200 is accepted.
pub async fn get_bytes(client: &Client, url: &str, timeout: Duration) -> Result<Vec<u8>> {
    let mut last = anyhow!("no attempts made");
    for attempt in 0..MAX_RETRIES {
        match client.get(url).timeout(timeout).send().await {
            Ok(resp) if resp.status() == StatusCode::OK => match resp.bytes().await {
                Ok(b) => return Ok(b.to_vec()),
                Err(e) => last = e.into(),
            },
            Ok(resp) => {
                let st = resp.status();
                last = anyhow!("HTTP {} for {url}", st.as_u16());
                if st == StatusCode::NOT_FOUND || st == StatusCode::FORBIDDEN {
                    break;
                }
            }
            Err(e) => last = e.into(),
        }
        backoff(attempt).await;
    }
    Err(last.context(format!("Failed to fetch {url}")))
}

/// POST a form (application/x-www-form-urlencoded) with retries.
pub async fn post_form(
    client: &Client,
    url: &str,
    fields: &[(&str, &str)],
    timeout: Duration,
) -> Result<Vec<u8>> {
    let body = fields
        .iter()
        .map(|(k, v)| format!("{}={}", urlencode(k), urlencode(v)))
        .collect::<Vec<_>>()
        .join("&");
    let mut last = anyhow!("no attempts made");
    for attempt in 0..MAX_RETRIES {
        let req = client
            .post(url)
            .timeout(timeout)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(body.clone());
        match req.send().await {
            Ok(resp) if resp.status() == StatusCode::OK => match resp.bytes().await {
                Ok(b) => return Ok(b.to_vec()),
                Err(e) => last = e.into(),
            },
            Ok(resp) => last = anyhow!("HTTP {} for {url}", resp.status().as_u16()),
            Err(e) => last = e.into(),
        }
        backoff(attempt).await;
    }
    Err(last.context(format!("Failed to send to {url}")))
}

pub fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn parse_total_from_content_range(v: &str) -> Option<u64> {
    v.rsplit_once('/').and_then(|(_, t)| t.trim().parse().ok())
}

/// Remote file size: HEAD, then GET Range 0-0 as a fallback.
pub async fn head_content_length(client: &Client, url: &str) -> Option<u64> {
    if let Ok(resp) = client.head(url).timeout(Duration::from_secs(30)).send().await {
        if resp.status() == StatusCode::OK {
            if let Some(n) = resp
                .headers()
                .get(CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse().ok())
            {
                return Some(n);
            }
        }
    }
    let resp = client
        .get(url)
        .header(RANGE, "bytes=0-0")
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .ok()?;
    if let Some(total) = resp
        .headers()
        .get(CONTENT_RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(parse_total_from_content_range)
    {
        return Some(total);
    }
    if resp.status() == StatusCode::OK {
        return resp
            .headers()
            .get(CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse().ok());
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DlStatus {
    Ok,
    Skip,
    Fail,
    Stopped,
}

impl DlStatus {
    /// English label (CLI).
    pub fn label(self) -> &'static str {
        self.label_in(crate::labels::Lang::En)
    }

    /// Label in the UI language (TUI download queue).
    pub fn label_in(self, lang: crate::labels::Lang) -> &'static str {
        use crate::labels::Lang::*;
        match (self, lang) {
            (DlStatus::Ok, En) => "done",
            (DlStatus::Ok, Id) => "selesai",
            (DlStatus::Skip, En) => "skipped (already complete)",
            (DlStatus::Skip, Id) => "dilewati (sudah lengkap)",
            (DlStatus::Fail, En) => "failed",
            (DlStatus::Fail, Id) => "gagal",
            (DlStatus::Stopped, En) => "stopped",
            (DlStatus::Stopped, Id) => "dihentikan",
        }
    }
}

pub fn part_path(dest: &Path) -> PathBuf {
    let mut name = dest.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    dest.with_file_name(name)
}

fn size_of(p: &Path) -> Option<u64> {
    std::fs::metadata(p).ok().filter(|m| m.is_file()).map(|m| m.len())
}

/// Download `url` to `dest` via `.part`, with Range resume, Content-Length
/// verification, and retries. `on_bytes` receives the number of new bytes.
pub async fn download_resumable(
    client: &Client,
    url: &str,
    dest: &Path,
    stop: Arc<AtomicBool>,
    mut expected: Option<u64>,
    on_bytes: &(dyn Fn(u64, Option<u64>) + Send + Sync),
) -> Result<(DlStatus, u64)> {
    if is_quranify_media_url(url) {
        bail!(FORBIDDEN_DOWNLOAD_MSG);
    }
    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let part = part_path(dest);
    let dest_size = size_of(dest);
    let part_size = size_of(&part);
    let existing = dest_size.or(part_size);
    if existing.is_some() && expected.is_none() {
        expected = head_content_length(client, url).await;
    }
    if let (Some(exp), Some(sz)) = (expected, dest_size) {
        if sz == exp {
            return Ok((DlStatus::Skip, 0));
        }
    }
    if dest_size.is_none() {
        if let (Some(exp), Some(sz)) = (expected, part_size) {
            if sz == exp {
                tokio::fs::rename(&part, dest).await?;
                return Ok((DlStatus::Skip, 0));
            }
        }
    }

    let mut last = anyhow!("no attempts made");
    let mut total_written = 0u64;
    for attempt in 0..MAX_RETRIES {
        if stop.load(Ordering::Relaxed) {
            return Ok((DlStatus::Stopped, total_written));
        }
        match try_once(client, url, dest, &part, &stop, &mut expected, on_bytes).await {
            Ok((status, written)) => return Ok((status, total_written + written)),
            Err((e, written)) => {
                total_written += written;
                last = e;
            }
        }
        backoff(attempt).await;
    }
    Err(last.context(format!("Failed to download {url}")))
}

async fn try_once(
    client: &Client,
    url: &str,
    dest: &Path,
    part: &Path,
    stop: &AtomicBool,
    expected: &mut Option<u64>,
    on_bytes: &(dyn Fn(u64, Option<u64>) + Send + Sync),
) -> std::result::Result<(DlStatus, u64), (anyhow::Error, u64)> {
    let wrap = |e: anyhow::Error| (e, 0u64);
    let mut start_at = size_of(part).unwrap_or(0);
    if start_at == 0 && size_of(dest).is_some() {
        std::fs::rename(dest, part).map_err(|e| wrap(e.into()))?;
        start_at = size_of(part).unwrap_or(0);
    }
    let mut req = client.get(url).timeout(Duration::from_secs(3600));
    if start_at > 0 {
        req = req.header(RANGE, format!("bytes={start_at}-"));
    }
    let resp = req.send().await.map_err(|e| wrap(e.into()))?;
    let status = resp.status();
    if status == StatusCode::RANGE_NOT_SATISFIABLE {
        if let (Some(exp), Some(sz)) = (*expected, size_of(part)) {
            if sz == exp {
                std::fs::rename(part, dest).map_err(|e| wrap(e.into()))?;
                return Ok((DlStatus::Skip, 0));
            }
        }
        // corrupt / oversized .part file: start over
        let _ = std::fs::remove_file(part);
        return Err(wrap(anyhow!("unexpected HTTP 416")));
    }
    if status != StatusCode::OK && status != StatusCode::PARTIAL_CONTENT {
        return Err(wrap(anyhow!("HTTP {}", status.as_u16())));
    }
    let append = start_at > 0 && status == StatusCode::PARTIAL_CONTENT;
    if expected.is_none() {
        let headers = resp.headers();
        if status == StatusCode::PARTIAL_CONTENT {
            *expected = headers
                .get(CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .and_then(parse_total_from_content_range);
        } else {
            *expected = headers
                .get(CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse().ok());
        }
    }
    let mut file = tokio::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(append)
        .truncate(!append)
        .open(part)
        .await
        .map_err(|e| wrap(e.into()))?;
    let mut written = 0u64;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        if stop.load(Ordering::Relaxed) {
            let _ = file.flush().await;
            return Ok((DlStatus::Stopped, written));
        }
        let chunk = chunk.map_err(|e| (e.into(), written))?;
        file.write_all(&chunk).await.map_err(|e| (e.into(), written))?;
        written += chunk.len() as u64;
        on_bytes(chunk.len() as u64, *expected);
    }
    file.flush().await.map_err(|e| (e.into(), written))?;
    drop(file);
    let final_size = size_of(part).unwrap_or(0);
    if let Some(exp) = *expected {
        if final_size != exp {
            return Err((
                anyhow!("size mismatch: got {final_size}, expected {exp}"),
                written,
            ));
        }
    }
    std::fs::rename(part, dest).map_err(|e| (e.into(), written))?;
    Ok((DlStatus::Ok, written))
}

/// Free space (bytes) on the filesystem that holds `path`.
pub fn free_bytes(path: &Path) -> Result<u64> {
    std::fs::create_dir_all(path).ok();
    fs4::available_space(path).with_context(|| format!("statvfs {}", path.display()))
}

pub fn fmt_bytes(n: u64) -> String {
    const UNITS: [(&str, u64); 3] = [("GiB", 1 << 30), ("MiB", 1 << 20), ("KiB", 1 << 10)];
    for (unit, size) in UNITS {
        if n >= size {
            return format!("{:.2} {unit}", n as f64 / size as f64);
        }
    }
    format!("{n} B")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_and_encoding() {
        assert_eq!(fmt_bytes(512), "512 B");
        assert_eq!(fmt_bytes(1536), "1.50 KiB");
        assert_eq!(fmt_bytes(3 << 30), "3.00 GiB");
        assert_eq!(urlencode("a b&c"), "a+b%26c");
        assert_eq!(parse_total_from_content_range("bytes 0-0/1234"), Some(1234));
        assert_eq!(
            part_path(Path::new("/x/108.mp3")),
            PathBuf::from("/x/108.mp3.part")
        );
    }

    #[tokio::test]
    async fn rejects_quranify_hosts() {
        let dir = tempfile::tempdir().unwrap();
        let err = download_resumable(
            &client(),
            "https://media.quranify.pro/audio/reciter_audios/92/92/1.mp3",
            &dir.path().join("x.mp3"),
            Arc::new(AtomicBool::new(false)),
            None,
            &|_, _| {},
        )
        .await
        .unwrap_err();
        assert!(err.to_string().contains("Refused"));
        assert!(!dir.path().join("x.mp3").exists());
    }
}
