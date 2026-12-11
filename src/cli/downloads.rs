//! Text and audio download commands.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use indicatif::{ProgressBar, ProgressStyle};
use tokio::sync::mpsc;

use super::{DownloadArgs, TextArgs};
use crate::download::{dedup_jobs, plan_moshaf_jobs, run_jobs, Progress};
use crate::paths::Settings;
use crate::providers::http::{client, fmt_bytes};
use crate::providers::mapping::{build_reciter_maps, map_track, TrackMap};
use crate::providers::mp3quran::{self, match_reciters, select_moshafs};
use crate::text::bundle::write_text_bundle;
use crate::text::names::parse_surah_spec;

fn resolve_out(out: &Option<PathBuf>, settings: &Settings) -> PathBuf {
    let p = out.clone().unwrap_or_else(|| settings.out_path());
    std::fs::create_dir_all(&p).ok();
    p.canonicalize().unwrap_or(p)
}

pub(super) async fn cmd_text(a: TextArgs, settings: &Settings, offline: bool) -> i32 {
    if offline {
        eprintln!("Downloading Quran text requires a network connection.");
        return 1;
    }
    let out = resolve_out(&a.out, settings);
    let trans = if a.translation.is_empty() {
        vec!["id.indonesian".to_string(), "en.sahih".to_string()]
    } else {
        a.translation
    };
    match write_text_bundle(&client(), &out, &trans, &|m| println!("{m}")).await {
        Ok(_) => 0,
        Err(e) => {
            eprintln!("Failed to download text: {e:#}");
            1
        }
    }
}

pub(super) async fn cmd_download(a: DownloadArgs, settings: &Settings, offline: bool) -> i32 {
    if offline {
        eprintln!("Downloading audio or text requires a network connection.");
        return 1;
    }
    let out = resolve_out(&a.out, settings);
    let workers = a.workers.unwrap_or(settings.workers as usize);
    let min_free = a.min_free_gb.or(Some(settings.min_free_gb));
    let client = client();
    if a.text {
        let trans = vec!["id.indonesian".to_string(), "en.sahih".to_string()];
        if let Err(e) = write_text_bundle(&client, &out, &trans, &|m| println!("{m}")).await {
            eprintln!("Failed to download text: {e:#}");
            return 1;
        }
    }
    if a.reciter.is_empty() && a.collection.is_none() {
        if a.text {
            return 0;
        }
        eprintln!("Specify --reciter and/or --collection, or --text.");
        return 2;
    }
    let wanted = match a.surah.as_deref().map(parse_surah_spec) {
        None => None,
        Some(Ok(v)) => Some(v),
        Some(Err(e)) => {
            eprintln!("invalid --surah: {e}");
            return 2;
        }
    };
    let cat = match mp3quran::load_catalog(&client, &a.lang).await {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Failed to load the MP3Quran catalog: {e:#}");
            return 1;
        }
    };
    let mut jobs = Vec::new();
    if let Some(slug) = &a.collection {
        let snapshot = match super::catalog::load(false).await {
            Ok(snapshot) => snapshot,
            Err(error) => {
                eprintln!("Quranify catalog: {error}");
                return 1;
            }
        };
        let qf = &snapshot.catalog;
        let Some(col) = qf.collection(slug) else {
            eprintln!("Collection not found: {slug}");
            eprintln!(
                "Existing slugs: {}",
                qf.surah_collections
                    .iter()
                    .map(|c| c.slug.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            return 1;
        };
        let maps = build_reciter_maps(qf, &cat);
        println!(
            "Collection {} — {} tracks (only tracks mapped to MP3Quran are downloaded)",
            col.title, col.track_count
        );
        let mut skipped = 0;
        for t in &col.tracks {
            match map_track(t, &col.page, &cat, &maps) {
                TrackMap::Mapped {
                    mp3quran_reciter_id,
                    moshaf_id,
                    surah_number,
                    ..
                } => {
                    let Some(rec) = cat.reciters.iter().find(|r| r.id == mp3quran_reciter_id) else {
                        continue;
                    };
                    let Some(m) = rec.moshafs.iter().find(|m| Some(m.id) == moshaf_id) else {
                        continue;
                    };
                    match plan_moshaf_jobs(rec, m, &[surah_number], &out) {
                        Ok(j) => jobs.extend(j),
                        Err(e) => eprintln!("{e}"),
                    }
                }
                TrackMap::QuranifyOnly { reason, .. } => {
                    skipped += 1;
                    println!("  skipped: {}  ({reason})  → quranify.pro", t.title);
                }
            }
        }
        println!("Skipped quranify-only tracks: {skipped}");
    }
    if !a.reciter.is_empty() {
        let (recs, errors) = match_reciters(&cat, &a.reciter);
        for e in errors {
            eprintln!("{e}");
        }
        if recs.is_empty() && jobs.is_empty() {
            return 1;
        }
        for rec in recs {
            let (picked, note) = select_moshafs(rec, &a.moshaf, a.all_moshafs);
            if let Some(n) = note {
                eprintln!("{n}");
            }
            for m in picked {
                let surahs: Vec<u32> = match &wanted {
                    None => m.surah_list.clone(),
                    Some(w) => w.iter().copied().filter(|s| m.surah_list.contains(s)).collect(),
                };
                if let Some(w) = &wanted {
                    let missing: Vec<u32> = w.iter().copied().filter(|s| !m.surah_list.contains(s)).collect();
                    if !missing.is_empty() {
                        eprintln!(
                            "{} moshaf {}: surahs {:?} not available.",
                            rec.name, m.id, missing
                        );
                    }
                }
                if surahs.is_empty() {
                    continue;
                }
                match plan_moshaf_jobs(rec, m, &surahs, &out) {
                    Ok(j) => jobs.extend(j),
                    Err(e) => eprintln!("{e}"),
                }
            }
        }
    }
    let jobs = dedup_jobs(jobs);
    if jobs.is_empty() {
        eprintln!("No audio files to download from open sources.");
        return 1;
    }
    println!(
        "Downloading {} files to {}  (workers: {workers})",
        jobs.len(),
        out.join("audio").display()
    );
    let stop = Arc::new(AtomicBool::new(false));
    {
        let stop = stop.clone();
        tokio::spawn(async move {
            if tokio::signal::ctrl_c().await.is_ok() {
                stop.store(true, Ordering::Relaxed);
            }
        });
    }
    let (tx, mut rx) = mpsc::unbounded_channel();
    let names: Vec<String> = jobs.iter().map(|j| j.display()).collect();
    let paths: Vec<PathBuf> = jobs.iter().map(|j| j.path.clone()).collect();
    let pb = ProgressBar::new(jobs.len() as u64);
    pb.set_style(
        ProgressStyle::with_template("{bar:30.cyan/blue} {pos}/{len} files  {msg}")
            .unwrap()
            .progress_chars("█▉░"),
    );
    let task = tokio::spawn(run_jobs(
        client.clone(),
        jobs,
        workers,
        min_free,
        stop.clone(),
        tx,
    ));
    let mut bytes = 0u64;
    while let Some(ev) = rx.recv().await {
        match ev {
            Progress::Bytes { delta, .. } => {
                bytes += delta;
                pb.set_message(fmt_bytes(bytes));
            }
            Progress::Done {
                index,
                done,
                total,
                status,
                error,
                ..
            } => {
                pb.set_position(done as u64);
                let size = std::fs::metadata(&paths[index])
                    .map(|m| format!("  {}", fmt_bytes(m.len())))
                    .unwrap_or_default();
                let err = error.map(|e| format!("  ({e})")).unwrap_or_default();
                pb.println(format!(
                    "[{done}/{total}] {}  {}{size}{err}",
                    names[index],
                    status.label()
                ));
            }
            Progress::Log(m) => {
                if pb.is_hidden() {
                    println!("{m}");
                } else {
                    pb.println(m);
                }
            }
            Progress::Started { .. } => {}
        }
    }
    pb.finish_and_clear();
    let counts = task.await.unwrap_or_default();
    if stop.load(Ordering::Relaxed) && counts.stopped > 0 {
        println!("Stopped. Run the same command again to resume.");
    }
    println!("{}", "-".repeat(72));
    println!(
        "Done: {} new, {} already present, {} failed, {} stopped, {} written.",
        counts.ok,
        counts.skip,
        counts.fail,
        counts.stopped,
        fmt_bytes(counts.bytes)
    );
    if counts.fail > 0 || counts.stopped > 0 {
        1
    } else {
        0
    }
}
