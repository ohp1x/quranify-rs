//! Responsive layout: TestBackend at many sizes, with no overflow or overlapping hits.

mod common;

use common::*;
use quranify::labels::Lang;
use quranify::tui::app::{App, Focus, Overlay, Tab, COLL_CATALOG, COLL_MP3, LIB_DOWNLOADS, LIB_QUEUE};
use quranify::tui::layout::{self, display_width, width_class, WidthClass};
use quranify::tui::mouse::{Hit, Hits};
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;

const WIDTHS: [u16; 8] = [40, 52, 64, 80, 100, 120, 140, 200];
const HEIGHTS: [u16; 4] = [12, 18, 24, 42];

fn rects_overlap(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

fn is_container(hit: &Hit) -> bool {
    matches!(hit, Hit::Table { .. } | Hit::Area(_) | Hit::Absorb)
}

fn assert_no_hit_overlap(hits: &Hits, label: &str) {
    // Layers (palette/drawer) cover what is below on purpose: only check hits after the last Absorb.
    let start = hits
        .regions
        .iter()
        .rposition(|r| matches!(r.hit, Hit::Absorb))
        .map(|i| i + 1)
        .unwrap_or(0);
    let regions: Vec<_> = hits.regions[start..]
        .iter()
        .filter(|r| !is_container(&r.hit))
        .collect();
    for (i, a) in regions.iter().enumerate() {
        for b in regions.iter().skip(i + 1) {
            assert!(
                !rects_overlap(a.rect, b.rect),
                "{label}: overlapping hits {:?}@{:?} vs {:?}@{:?}",
                a.hit,
                a.rect,
                b.hit,
                b.rect
            );
        }
    }
}

fn assert_inside(hits: &Hits, w: u16, h: u16, label: &str) {
    for r in &hits.regions {
        assert!(
            r.rect.right() <= w && r.rect.bottom() <= h,
            "{label}: hit outside the screen {:?}",
            r
        );
    }
}

type Setup = Box<dyn Fn(&mut App)>;

/// Every screen to test: (name, setup).
fn scenes() -> Vec<(&'static str, Setup)> {
    vec![
        ("home", Box::new(|_a: &mut App| {})),
        ("reciter", Box::new(|a: &mut App| a.set_tab(Tab::Reciter))),
        (
            "reciter-detail",
            Box::new(|a: &mut App| {
                a.set_tab(Tab::Reciter);
                a.show_reciter(92);
                a.set_focus(Focus::Detail);
            }),
        ),
        ("surah", Box::new(|a: &mut App| a.set_tab(Tab::Surah))),
        (
            "surah-detail",
            Box::new(|a: &mut App| {
                a.set_tab(Tab::Surah);
                a.set_focus(Focus::Detail);
            }),
        ),
        ("collections", Box::new(|a: &mut App| a.set_tab(Tab::Collections))),
        (
            "mp3",
            Box::new(|a: &mut App| {
                a.set_tab(Tab::Collections);
                a.coll_sub = COLL_MP3;
            }),
        ),
        (
            "catalog",
            Box::new(|a: &mut App| {
                a.set_tab(Tab::Collections);
                a.coll_sub = COLL_CATALOG;
            }),
        ),
        ("library", Box::new(|a: &mut App| a.set_tab(Tab::Library))),
        (
            "queue",
            Box::new(|a: &mut App| {
                a.set_tab(Tab::Library);
                a.lib_sub = LIB_QUEUE;
            }),
        ),
        (
            "downloads",
            Box::new(|a: &mut App| {
                a.set_tab(Tab::Library);
                a.lib_sub = LIB_DOWNLOADS;
            }),
        ),
        ("settings", Box::new(|a: &mut App| a.set_tab(Tab::Settings))),
        ("now-playing", Box::new(|a: &mut App| a.set_tab(Tab::NowPlaying))),
        ("reading", Box::new(|a: &mut App| a.open_reading(1, None))),
        ("drawer", Box::new(|a: &mut App| a.overlay = Overlay::Drawer)),
        ("palette", Box::new(|a: &mut App| a.open_palette(""))),
        ("palette-search", Box::new(|a: &mut App| a.open_palette("al"))),
        ("help", Box::new(|a: &mut App| a.overlay = Overlay::Help)),
    ]
}

#[test]
fn too_small_shows_resize_message() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    let (buf, hits) = render(&mut a, 39, 12);
    assert!(hits.regions.is_empty(), "no hits while too small");
    assert_no_overflow(&buf, 39, 12, "39x12");
    let text: String = (0..12).map(|y| row_text(&buf, y)).collect();
    assert!(text.to_lowercase().contains("larger"), "{text}");
    let (_, hits) = render(&mut a, 40, 11);
    assert!(hits.regions.is_empty());
}

#[test]
fn every_scene_renders_without_overflow_across_breakpoints() {
    let dir = tempfile::tempdir().unwrap();
    // Both languages: Indonesian labels are often longer than English ones.
    for lang in Lang::ALL {
        for (name, setup) in scenes() {
            for &w in &WIDTHS {
                for &h in &HEIGHTS {
                    let mut a = app(dir.path());
                    a.set_lang_override(Some(lang));
                    load_player(&mut a);
                    setup(&mut a);
                    let label = format!("{} {name} {w}x{h}", lang.code());
                    let (buf, hits) = render(&mut a, w, h);
                    assert_no_overflow(&buf, w, h, &label);
                    assert_no_hit_overlap(&hits, &label);
                    assert_inside(&hits, w, h, &label);
                }
            }
        }
    }
}

#[test]
fn chrome_follows_breakpoints() {
    assert_eq!(width_class(40), WidthClass::S);
    assert_eq!(width_class(52), WidthClass::S);
    assert_eq!(width_class(64), WidthClass::M);
    assert_eq!(width_class(100), WidthClass::L);
    assert_eq!(width_class(140), WidthClass::XL);
    // height ≥ 24: 6-row card (also at narrow widths), no bottom nav when wide
    let c = layout::chrome(140, 42);
    assert_eq!((c.player_h, c.nav_h, c.hint_h), (6, 0, 1));
    let c = layout::chrome(64, 24);
    assert_eq!((c.player_h, c.nav_h), (6, 1));
    // 16–23 rows: compact 5-row card
    let c = layout::chrome(64, 20);
    assert_eq!(c.player_h, 5);
    let c = layout::chrome(140, 16);
    assert_eq!(c.player_h, 5);
    // very short: 1-row player, no hints
    let c = layout::chrome(80, 12);
    assert_eq!((c.player_h, c.hint_h), (1, 0));
    assert!(c.body_h(12) >= 1);
}

#[test]
fn wide_shows_tabs_and_master_detail_narrow_uses_bottom_nav() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    a.set_tab(Tab::Reciter);
    let s = screen(&mut a, 140, 42);
    let top = s.lines().next().unwrap();
    for t in ["Home", "Reciter", "Surah", "Collections", "Library", "Settings"] {
        assert!(top.contains(t), "tab {t} on the top row: {top}");
    }
    // master–detail: list + detail together
    assert!(s.contains("Play all"), "{s}");

    let s = screen(&mut a, 64, 24);
    let lines: Vec<&str> = s.lines().collect();
    let nav = lines[lines.len() - 2];
    assert!(
        nav.contains("Reciter") || nav.contains("Rec"),
        "bottom nav: {nav:?}"
    );
    // narrow: only the list (List focus)
    assert!(!s.contains("Play all"), "{s}");
    for l in &lines {
        assert!(display_width(l) <= 64);
    }
}

#[test]
fn hint_bar_fits_and_help_lists_groups() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    for w in [40u16, 64, 100, 140] {
        let (buf, _) = render(&mut a, w, 24);
        let hint = row_text(&buf, 23);
        assert!(display_width(hint.trim_end()) <= w as usize, "{w}: {hint:?}");
        if w >= 64 {
            assert!(hint.contains("help") || hint.contains('?'), "{w}: {hint:?}");
        }
    }
    key(&mut a, KeyCode::Char('?'));
    assert_eq!(a.overlay, Overlay::Help);
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("Ctrl+P") && s.contains("Q"), "{s}");
}

#[test]
fn arabic_rewrapped_when_narrower() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = now_playing_app(dir.path());
    let ar_lines = |s: &str| -> Vec<String> {
        s.lines()
            .filter(|l| l.chars().any(|c| ('\u{FE70}'..='\u{FEFF}').contains(&c)))
            .map(|l| l.trim().to_string())
            .collect()
    };
    let narrow = ar_lines(&screen(&mut a, 52, 40));
    let wide = ar_lines(&screen(&mut a, 160, 40));
    assert!(!narrow.is_empty() && !wide.is_empty());
    assert!(narrow.len() >= wide.len(), "{} vs {}", narrow.len(), wide.len());
    assert!(narrow.iter().all(|l| display_width(l) <= 52));
}

#[test]
fn now_playing_docks_queue_when_very_wide() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = now_playing_app(dir.path());
    let s = screen(&mut a, 160, 42);
    assert!(s.contains("Queue"), "docked drawer: {s}");
    let s = screen(&mut a, 100, 42);
    assert!(!s.contains("Queue  3"), "{s}");
}

/// Indonesian UI words that must not show up in the English UI.
fn indonesian_words() -> std::collections::BTreeSet<String> {
    let words = |s: &str| -> Vec<String> {
        s.split(|c: char| !c.is_alphabetic())
            .filter(|w| w.chars().count() >= 4)
            .map(str::to_lowercase)
            .collect()
    };
    let english: std::collections::BTreeSet<String> = quranify::labels::TABLE
        .iter()
        .flat_map(|(_, _, en)| words(en))
        .collect();
    let mut out: std::collections::BTreeSet<String> = quranify::labels::TABLE
        .iter()
        .flat_map(|(_, id, _)| words(id))
        .filter(|w| !english.contains(w))
        .collect();
    for w in [
        "antrean",
        "putar",
        "diputar",
        "setelan",
        "beranda",
        "pustaka",
        "koleksi",
        "tema",
        "unduhan",
        "jeda",
        "dijeda",
        "bisu",
        "tidur",
        "beruntun",
        "ulang",
        "mati",
        "aktif",
        "baca",
        "dengarkan",
        "cari",
        "kembali",
        "tutup",
        "pilih",
        "lihat",
        "semua",
        "memuat",
        "galat",
        "siap",
        "aliran",
        "diunduh",
        "ayat",
        "teks",
        "warna",
        "pintasan",
        "bantuan",
        "tombol",
        "suara",
        "latar",
        "perintah",
        "berikutnya",
        "sebelumnya",
        "pilihan",
        "tetikus",
        "bawaan",
        "tidak",
        "belum",
    ] {
        out.insert(w.to_string());
    }
    // Shared with English, part of names/data, or the native name "Bahasa Indonesia".
    for w in [
        "surah",
        "reciter",
        "moshaf",
        "mushaf",
        "quranify",
        "arab",
        "track",
        "bahasa",
        "indonesia",
    ] {
        out.remove(w);
    }
    out
}

#[test]
fn english_scenes_have_no_indonesian_ui_words() {
    let dir = tempfile::tempdir().unwrap();
    let id_words = indonesian_words();
    let mut found = Vec::new();
    for (name, setup) in scenes() {
        for (w, h) in [(140u16, 42u16), (64, 24)] {
            let mut a = app(dir.path());
            assert_eq!(a.lang, Lang::En);
            load_player(&mut a);
            setup(&mut a);
            let s = screen(&mut a, w, h);
            for word in s.split(|c: char| !c.is_alphabetic()) {
                let lw = word.to_lowercase();
                if id_words.contains(&lw) {
                    found.push(format!("{name} {w}x{h}: {word}"));
                }
            }
        }
    }
    found.dedup();
    assert!(found.is_empty(), "Indonesian words in the English UI: {found:#?}");
    // The check itself works: the Indonesian UI is flagged.
    let mut a = app(dir.path());
    a.set_lang_override(Some(Lang::Id));
    let s = screen(&mut a, 140, 42);
    assert!(s
        .split(|c: char| !c.is_alphabetic())
        .any(|w| id_words.contains(&w.to_lowercase())));
}
