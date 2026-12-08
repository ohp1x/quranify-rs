//! Tata letak responsif: TestBackend pada banyak ukuran, tanpa luapan atau hit tumpang tindih.

mod common;

use common::*;
use quranify::tui::app::{App, Focus, Overlay, Tab, KOL_KATALOG, KOL_MP3, PUS_DOWNLOADS, PUS_QUEUE};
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
    // Lapisan (palet/laci) sengaja menutupi bawahnya: hanya periksa hit setelah Absorb terakhir.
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
                "{label}: hit tumpang tindih {:?}@{:?} vs {:?}@{:?}",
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
            "{label}: hit di luar layar {:?}",
            r
        );
    }
}

type Setup = Box<dyn Fn(&mut App)>;

/// Semua layar yang perlu diuji: (nama, penyiap).
fn scenes() -> Vec<(&'static str, Setup)> {
    vec![
        ("beranda", Box::new(|_a: &mut App| {})),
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
        ("koleksi", Box::new(|a: &mut App| a.set_tab(Tab::Koleksi))),
        (
            "mp3",
            Box::new(|a: &mut App| {
                a.set_tab(Tab::Koleksi);
                a.kol_sub = KOL_MP3;
            }),
        ),
        (
            "katalog",
            Box::new(|a: &mut App| {
                a.set_tab(Tab::Koleksi);
                a.kol_sub = KOL_KATALOG;
            }),
        ),
        ("pustaka", Box::new(|a: &mut App| a.set_tab(Tab::Pustaka))),
        (
            "antrean",
            Box::new(|a: &mut App| {
                a.set_tab(Tab::Pustaka);
                a.pus_sub = PUS_QUEUE;
            }),
        ),
        (
            "unduhan",
            Box::new(|a: &mut App| {
                a.set_tab(Tab::Pustaka);
                a.pus_sub = PUS_DOWNLOADS;
            }),
        ),
        ("setelan", Box::new(|a: &mut App| a.set_tab(Tab::Settings))),
        (
            "sedang-diputar",
            Box::new(|a: &mut App| a.set_tab(Tab::NowPlaying)),
        ),
        ("baca", Box::new(|a: &mut App| a.open_reading(1, None))),
        ("laci", Box::new(|a: &mut App| a.overlay = Overlay::Drawer)),
        ("palet", Box::new(|a: &mut App| a.open_palette(""))),
        ("palet-cari", Box::new(|a: &mut App| a.open_palette("al"))),
        ("bantuan", Box::new(|a: &mut App| a.overlay = Overlay::Help)),
    ]
}

#[test]
fn too_small_shows_resize_message() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    let (buf, hits) = render(&mut a, 39, 12);
    assert!(hits.regions.is_empty(), "hit tidak boleh ada saat terlalu kecil");
    assert_no_overflow(&buf, 39, 12, "39x12");
    let text: String = (0..12).map(|y| row_text(&buf, y)).collect();
    assert!(text.to_lowercase().contains("perbesar"), "{text}");
    let (_, hits) = render(&mut a, 40, 11);
    assert!(hits.regions.is_empty());
}

#[test]
fn every_scene_renders_without_overflow_across_breakpoints() {
    let dir = tempfile::tempdir().unwrap();
    for (name, setup) in scenes() {
        for &w in &WIDTHS {
            for &h in &HEIGHTS {
                let mut a = app(dir.path());
                load_player(&mut a);
                setup(&mut a);
                let label = format!("{name} {w}x{h}");
                let (buf, hits) = render(&mut a, w, h);
                assert_no_overflow(&buf, w, h, &label);
                assert_no_hit_overlap(&hits, &label);
                assert_inside(&hits, w, h, &label);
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
    // tinggi ≥ 24: kartu 6 baris (juga di lebar sempit), tanpa nav bawah pada lebar
    let c = layout::chrome(140, 42);
    assert_eq!((c.player_h, c.nav_h, c.hint_h), (6, 0, 1));
    let c = layout::chrome(64, 24);
    assert_eq!((c.player_h, c.nav_h), (6, 1));
    // 16–23 baris: kartu ringkas 5 baris
    let c = layout::chrome(64, 20);
    assert_eq!(c.player_h, 5);
    let c = layout::chrome(140, 16);
    assert_eq!(c.player_h, 5);
    // sangat pendek: pemutar 1 baris, tanpa petunjuk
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
    for t in ["Beranda", "Reciter", "Surah", "Koleksi", "Pustaka", "Setelan"] {
        assert!(top.contains(t), "tab {t} di baris atas: {top}");
    }
    // master–detail: daftar + detail sekaligus
    assert!(s.contains("Putar semua") || s.contains("Play all"), "{s}");

    let s = screen(&mut a, 64, 24);
    let lines: Vec<&str> = s.lines().collect();
    let nav = lines[lines.len() - 2];
    assert!(
        nav.contains("Reciter") || nav.contains("Rec"),
        "nav bawah: {nav:?}"
    );
    // sempit: hanya daftar (fokus List)
    assert!(!s.contains("Putar semua"), "{s}");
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
            assert!(hint.contains("bantuan") || hint.contains('?'), "{w}: {hint:?}");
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
    assert!(s.contains("Antrean"), "laci tertempel: {s}");
    let s = screen(&mut a, 100, 42);
    assert!(!s.contains("Antrean  3"), "{s}");
}
