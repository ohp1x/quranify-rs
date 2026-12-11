//! Resumable audio download queue from MP3Quran (never from Quranify).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use anyhow::{bail, Result};
use reqwest::Client;
use serde_json::json;
use tokio::sync::{mpsc, Semaphore};

use crate::player::sources::is_quranify_media_url;
use crate::providers::http::{download_resumable, free_bytes, DlStatus};
use crate::providers::mp3quran::{Moshaf, Mp3Reciter};
use crate::text::names::slugify;

/// `<reciter_id>_<moshaf_id>_<slug>` (same as the Python version).
pub fn folder_name(reciter: &Mp3Reciter, moshaf: &Moshaf) -> String {
    let base = if reciter.name_en.is_empty() {
        &reciter.name
    } else {
        &reciter.name_en
    };
    let style = if moshaf.style.is_empty() {
        "moshaf"
    } else {
        &moshaf.style
    };
    let slug = slugify(&format!("{base}-{style}"), &format!("r{}", reciter.id));
    format!("{}_{}_{}", reciter.id, moshaf.id, slug)
}

#[derive(Debug, Clone)]
pub struct Job {
    pub url: String,
    pub path: PathBuf,
    pub folder: PathBuf,
    pub reciter: Arc<Mp3Reciter>,
    pub moshaf: Arc<Moshaf>,
    pub surah: u32,
}

impl Job {
    pub fn display(&self) -> String {
        format!(
            "{}/{:03}.mp3",
            self.folder
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default(),
            self.surah
        )
    }
}

/// Plan jobs `<out>/audio/<folder>/NNN.mp3`. Quranify servers are refused.
pub fn plan_moshaf_jobs(
    reciter: &Mp3Reciter,
    moshaf: &Moshaf,
    surahs: &[u32],
    out_dir: &Path,
) -> Result<Vec<Job>> {
    let mut server = moshaf.server.clone();
    if !server.ends_with('/') {
        server.push('/');
    }
    if is_quranify_media_url(&server) || server.to_lowercase().contains("quranify.") {
        bail!("Refused: Quranify servers must not be used for downloads. Use the Quranify tab / play-quranify to stream only.");
    }
    let folder = out_dir.join("audio").join(folder_name(reciter, moshaf));
    let (rec, mos) = (Arc::new(reciter.clone()), Arc::new(moshaf.clone()));
    Ok(surahs
        .iter()
        .map(|&s| Job {
            url: format!("{server}{s:03}.mp3"),
            path: folder.join(format!("{s:03}.mp3")),
            folder: folder.clone(),
            reciter: rec.clone(),
            moshaf: mos.clone(),
            surah: s,
        })
        .collect())
}

pub fn dedup_jobs(jobs: Vec<Job>) -> Vec<Job> {
    let mut map: BTreeMap<PathBuf, Job> = BTreeMap::new();
    let mut order = Vec::new();
    for j in jobs {
        if !map.contains_key(&j.path) {
            order.push(j.path.clone());
        }
        map.insert(j.path.clone(), j);
    }
    order.into_iter().filter_map(|p| map.remove(&p)).collect()
}

pub fn write_meta(folder: &Path, reciter: &Mp3Reciter, moshaf: &Moshaf, surahs: &[u32]) -> Result<()> {
    std::fs::create_dir_all(folder)?;
    let mut files = serde_json::Map::new();
    let mut downloaded = Vec::new();
    for s in surahs {
        let p = folder.join(format!("{s:03}.mp3"));
        if let Ok(m) = std::fs::metadata(&p) {
            files.insert(
                format!("{s:03}"),
                json!({"filename": format!("{s:03}.mp3"), "bytes": m.len()}),
            );
            downloaded.push(*s);
        }
    }
    let meta = json!({
        "reciter_id": reciter.id,
        "reciter_name": reciter.name,
        "reciter_name_en": reciter.name_en,
        "moshaf_id": moshaf.id,
        "moshaf_name": moshaf.name,
        "riwayah": moshaf.riwayah,
        "style": moshaf.style,
        "server": moshaf.server,
        "source": "https://mp3quran.net/api/v3/reciters",
        "available_surahs": moshaf.surah_list,
        "requested_surahs": surahs,
        "downloaded_surahs": downloaded,
        "complete_moshaf": moshaf.complete,
        "files": files,
    });
    std::fs::write(folder.join("meta.json"), serde_json::to_string_pretty(&meta)?)?;
    Ok(())
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Counts {
    pub ok: usize,
    pub skip: usize,
    pub fail: usize,
    pub stopped: usize,
    pub bytes: u64,
    pub total: usize,
}

#[derive(Debug, Clone)]
pub enum Progress {
    /// New bytes for job `index` (with the total size if known).
    Bytes {
        index: usize,
        delta: u64,
        expected: Option<u64>,
    },
    Started {
        index: usize,
    },
    Done {
        index: usize,
        done: usize,
        total: usize,
        status: DlStatus,
        written: u64,
        error: Option<String>,
    },
    Log(String),
}

type FolderMeta = (Arc<Mp3Reciter>, Arc<Moshaf>, Vec<u32>);

/// Run jobs in parallel (1–16 workers), stopping when free space drops below the threshold.
pub async fn run_jobs(
    client: Client,
    jobs: Vec<Job>,
    workers: usize,
    min_free_gb: Option<f64>,
    stop: Arc<AtomicBool>,
    progress: mpsc::UnboundedSender<Progress>,
) -> Counts {
    let total = jobs.len();
    let mut counts = Counts {
        total,
        ..Default::default()
    };
    if jobs.is_empty() {
        return counts;
    }
    let hint = jobs[0].folder.clone();
    let min_bytes = min_free_gb.map(|g| (g.max(0.0) * 1024f64.powi(3)) as u64);
    let disk_ok = move |hint: &Path| -> bool {
        match min_bytes {
            None => true,
            Some(min) => free_bytes(hint).map(|f| f >= min).unwrap_or(true),
        }
    };
    if !disk_ok(&hint) {
        let _ = progress.send(Progress::Log(format!(
            "Stopped: free space is below --min-free-gb {}.",
            min_free_gb.unwrap_or_default()
        )));
        counts.stopped = total;
        return counts;
    }
    let sem = Arc::new(Semaphore::new(workers.clamp(1, 16)));
    let mut set = tokio::task::JoinSet::new();
    for (index, job) in jobs.iter().cloned().enumerate() {
        let sem = sem.clone();
        let stop = stop.clone();
        let client = client.clone();
        let tx = progress.clone();
        let hint = hint.clone();
        set.spawn(async move {
            let _permit = sem.acquire_owned().await;
            if stop.load(Ordering::Relaxed) {
                return (index, DlStatus::Stopped, 0, None);
            }
            if !disk_ok(&hint) {
                stop.store(true, Ordering::Relaxed);
                let _ = tx.send(Progress::Log(
                    "Stopped: free space is below the --min-free-gb threshold.".into(),
                ));
                return (
                    index,
                    DlStatus::Stopped,
                    0,
                    Some("not enough disk space".to_string()),
                );
            }
            let _ = tx.send(Progress::Started { index });
            let txb = tx.clone();
            let cb = move |delta: u64, expected: Option<u64>| {
                let _ = txb.send(Progress::Bytes {
                    index,
                    delta,
                    expected,
                });
            };
            match download_resumable(&client, &job.url, &job.path, stop.clone(), None, &cb).await {
                Ok((st, w)) => (index, st, w, None),
                Err(e) => (index, DlStatus::Fail, 0, Some(format!("{e:#}"))),
            }
        });
    }
    let mut done = 0;
    while let Some(res) = set.join_next().await {
        let Ok((index, status, written, error)) = res else {
            counts.fail += 1;
            continue;
        };
        done += 1;
        match status {
            DlStatus::Ok => counts.ok += 1,
            DlStatus::Skip => counts.skip += 1,
            DlStatus::Fail => counts.fail += 1,
            DlStatus::Stopped => counts.stopped += 1,
        }
        counts.bytes += written;
        let _ = progress.send(Progress::Done {
            index,
            done,
            total,
            status,
            written,
            error,
        });
    }
    // meta.json for each folder
    let mut folders: BTreeMap<PathBuf, FolderMeta> = BTreeMap::new();
    for j in &jobs {
        folders
            .entry(j.folder.clone())
            .or_insert_with(|| (j.reciter.clone(), j.moshaf.clone(), Vec::new()))
            .2
            .push(j.surah);
    }
    for (folder, (rec, mos, surahs)) in folders {
        if let Err(e) = write_meta(&folder, &rec, &mos, &surahs) {
            let _ = progress.send(Progress::Log(format!("Failed to write meta.json: {e}")));
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::mp3quran::tests::sample_catalog;

    #[test]
    fn plan_layout_and_reject() {
        let cat = sample_catalog();
        let rec = &cat.reciters[0];
        let jobs = plan_moshaf_jobs(rec, &rec.moshafs[0], &[1, 108], Path::new("/tmp/q")).unwrap();
        assert_eq!(jobs.len(), 2);
        assert_eq!(jobs[1].url, "https://server8.mp3quran.net/afs/108.mp3");
        assert_eq!(
            jobs[1].path,
            PathBuf::from("/tmp/q/audio/123_123_mishary-alafasy-murattal/108.mp3")
        );
        let mut bad = rec.moshafs[0].clone();
        bad.server = "https://media.quranify.pro/audio/reciter_audios/123/123/".into();
        assert!(plan_moshaf_jobs(rec, &bad, &[1], Path::new("/tmp/q")).is_err());
        let d = dedup_jobs([jobs.clone(), jobs].concat());
        assert_eq!(d.len(), 2);
    }

    #[test]
    fn meta_json_written() {
        let cat = sample_catalog();
        let rec = &cat.reciters[0];
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("audio").join(folder_name(rec, &rec.moshafs[0]));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("108.mp3"), b"abc").unwrap();
        write_meta(&folder, rec, &rec.moshafs[0], &[1, 108]).unwrap();
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(folder.join("meta.json")).unwrap()).unwrap();
        assert_eq!(v["downloaded_surahs"], json!([108]));
        assert_eq!(v["files"]["108"]["bytes"], 3);
    }
}
