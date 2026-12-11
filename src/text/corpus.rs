//! Locate and cache the local Arabic text for each supported script.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use crate::paths::{cache_dir, Settings};
use crate::providers::tanzil::{parse_tanzil_verses, SCRIPT_TYPES};

use super::Verses;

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
