//! Reciter and catalog listing commands.

use std::collections::BTreeMap;

use super::{ListQariArgs, ListQuranifyArgs};
use crate::http::client;
use crate::mapping::{build_reciter_maps, coverage_summary, map_track, ReciterMap};
use crate::mp3quran::{self, reciter_hits};
use crate::quranify::{self, canonical_type};
use crate::rtl;

pub(super) async fn cmd_list_qari(a: ListQariArgs, offline: bool) -> i32 {
    let cat = match mp3quran::load_catalog_for(&client(), &a.lang, offline).await {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Failed to load the MP3Quran catalog: {e:#}");
            return 1;
        }
    };
    let mut recs = reciter_hits(&cat, a.query.as_deref().unwrap_or(""));
    if a.complete {
        recs.retain(|r| r.has_complete());
    }
    if a.json {
        println!("{}", serde_json::to_string_pretty(&recs).unwrap_or_default());
        return if recs.is_empty() { 1 } else { 0 };
    }
    if recs.is_empty() {
        eprintln!("No matching reciters.");
        return 1;
    }
    let complete = recs.iter().filter(|r| r.has_complete()).count();
    let moshafs: usize = recs.iter().map(|r| r.moshafs.len()).sum();
    let mut header = format!(
        "{} MP3Quran reciters, {} moshafs ({} reciters have a complete mushaf)",
        recs.len(),
        moshafs,
        complete
    );
    if let Some(q) = &a.query {
        header.push_str(&format!("  [search: {q}]"));
    }
    println!("{header}");
    println!("{}", "-".repeat(72));
    for r in recs {
        println!("{:>5}  {}", r.id, r.name);
        for m in &r.moshafs {
            println!(
                "       moshaf {:<6}  {}  ·  {:<8}  {:>3} surah ({})",
                m.id,
                m.riwayah,
                m.style,
                m.surah_count,
                if m.complete { "complete" } else { "partial" }
            );
        }
    }
    0
}

pub(super) async fn cmd_list_quranify(a: ListQuranifyArgs, offline: bool) -> i32 {
    let Some(typ) = canonical_type(&a.r#type) else {
        eprintln!(
            "Unknown catalog type: {}. Choose: {} or all",
            a.r#type,
            quranify::TYPES.join(", ")
        );
        return 2;
    };
    let snapshot = match super::catalog::load(offline).await {
        Ok(snapshot) => snapshot,
        Err(error) => {
            eprintln!("Quranify catalog: {error}");
            return 1;
        }
    };
    let cat = &snapshot.catalog;
    let mut maps: Option<(BTreeMap<i64, ReciterMap>, mp3quran::Mp3Catalog)> = None;
    if a.map && matches!(typ, "all" | "reciters" | "collections") {
        eprintln!("Loading the MP3Quran catalog for mapping…");
        match mp3quran::load_catalog_for(&client(), "eng", offline).await {
            Ok(mp3) => maps = Some((build_reciter_maps(cat, &mp3), mp3)),
            Err(e) => eprintln!("Failed to load MP3Quran: {e:#} (continuing without mapping)"),
        }
    }
    if a.json {
        let v = if typ == "all" {
            let mut stats = serde_json::Value::Object(cat.stats.clone());
            if let Some((m, mp3)) = &maps {
                stats["mapping"] = serde_json::to_value(coverage_summary(cat, m, mp3)).unwrap_or_default();
            }
            serde_json::json!({"stats": stats, "types": quranify::TYPES})
        } else if typ == "reciters" && maps.is_some() {
            let (m, _) = maps.as_ref().unwrap();
            serde_json::Value::Array(
                cat.reciters
                    .iter()
                    .map(|r| {
                        let mut v = serde_json::to_value(r).unwrap_or_default();
                        v["mapping"] = serde_json::to_value(m.get(&r.id)).unwrap_or_default();
                        v
                    })
                    .collect(),
            )
        } else {
            quranify::items_json(cat, typ)
        };
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return 0;
    }
    let opts = rtl::current();
    match typ {
        "all" => {
            println!("Quranify metadata catalog (not media)");
            println!("Source: configured catalog feed. Audio is streamed in memory.");
            println!("{}", "-".repeat(72));
            for (k, v) in &cat.stats {
                println!("  {k:28}  {v}");
            }
            if let Some((m, mp3)) = &maps {
                let c = coverage_summary(cat, m, mp3);
                println!("\nMP3Quran mapping:");
                if let serde_json::Value::Object(o) = serde_json::to_value(c).unwrap_or_default() {
                    for (k, v) in o {
                        println!("  {k:28}  {v}");
                    }
                }
            }
            println!("\nListable types: {}", quranify::TYPES.join(", "));
        }
        "reciters" => {
            println!("reciters: {} item", cat.reciters.len());
            println!("{}", "-".repeat(72));
            for r in &cat.reciters {
                let flag = match maps.as_ref().and_then(|(m, _)| m.get(&r.id)) {
                    Some(ReciterMap::Mapped {
                        mp3quran_reciter_id,
                        mp3quran_reciter_name,
                        ..
                    }) => format!("  → MP3Quran {mp3quran_reciter_id} {mp3quran_reciter_name}"),
                    Some(_) => "  → quranify only, view on quranify.pro".into(),
                    None => String::new(),
                };
                let access = match r.access() {
                    quranify::Access::Stream => "stream",
                    quranify::Access::StreamCollection => "collection",
                    quranify::Access::NoAudio => "no audio",
                };
                println!(
                    "{:>6}  {:5}  {:<34} [{}]{}",
                    r.id,
                    r.country_code.as_deref().unwrap_or("?"),
                    r.name,
                    access,
                    flag
                );
            }
        }
        "collections" => {
            println!("collections: {} item", cat.surah_collections.len());
            println!("{}", "-".repeat(72));
            for c in &cat.surah_collections {
                println!(
                    "  {:<32}  {}  ({} track, special={})",
                    c.slug, c.title, c.track_count, c.is_special
                );
                println!("    {}", c.page);
                if let Some((m, mp3)) = &maps {
                    let mapped = c
                        .tracks
                        .iter()
                        .filter(|t| map_track(t, &c.page, mp3, m).is_mapped())
                        .count();
                    let clips = c.tracks.iter().filter(|t| t.is_clip_or_special).count();
                    println!(
                        "    mapped to MP3Quran: {mapped}/{}  (special clips: {clips})",
                        c.track_count
                    );
                }
            }
        }
        "reciter-collections" => {
            println!("reciter-collections: {} item", cat.reciter_collections.len());
            println!("{}", "-".repeat(72));
            for g in &cat.reciter_collections {
                println!(
                    "  {:<20}  {}  ({} qari)  {}",
                    g.slug,
                    g.title,
                    g.reciter_ids.len(),
                    g.page
                );
            }
        }
        "stories" => {
            println!("stories: {} item", cat.audio_stories.len());
            println!("{}", "-".repeat(72));
            for s in &cat.audio_stories {
                let st = if s.is_free_preview() {
                    "free preview"
                } else {
                    "requires quranify login/premium"
                };
                println!("  {}. {}  [{st}]", s.id, s.title);
                println!("     {}", s.description.chars().take(160).collect::<String>());
                println!("     quranify only, view on quranify.pro  →  https://quranify.pro/en");
            }
        }
        "surahs" => {
            println!("surahs: {} item", cat.surahs.len());
            println!("{}", "-".repeat(72));
            for s in &cat.surahs {
                println!(
                    "  {:>3}  {:<16}  {}  ({}, {} ayahs)",
                    s.id,
                    s.transliteration,
                    rtl::shape_arabic(&s.name_arabic, opts),
                    s.revelation_type,
                    s.total_verses
                );
            }
        }
        "languages" => {
            for l in &cat.site_languages {
                println!(
                    "  {:<4}  {:<12}  {:<20}  {}",
                    l.code,
                    l.name,
                    rtl::shape_arabic(&l.native, opts),
                    l.url
                );
            }
        }
        _ => {
            let items = quranify::items_json(cat, typ);
            let arr = items.as_array().cloned().unwrap_or_default();
            println!("{typ}: {} item", arr.len());
            for it in arr {
                println!(
                    "  {}",
                    it.get("url").and_then(|u| u.as_str()).unwrap_or(&it.to_string())
                );
            }
        }
    }
    0
}
