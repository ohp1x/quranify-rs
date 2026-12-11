//! Shared helpers for TUI tests (TestBackend, no network/audio).
#![allow(dead_code)]

use quranify::catalog::QfCatalog;
use quranify::paths::Settings;
use quranify::providers::quranify::resolve_reciter_offline;
use quranify::rtl::RtlOverrides;
use quranify::textcache::Verse;
use quranify::tui::app::{App, Tab};
use quranify::tui::layout::display_width;
use quranify::tui::mouse::{HitKind, Hits};
use quranify::tui::render::draw;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::Terminal;
use unicode_width::UnicodeWidthStr;

#[path = "../fixtures/fatihah.rs"]
mod fatihah;

pub use fatihah::FATIHAH;

pub fn catalog() -> QfCatalog {
    serde_json::from_str(include_str!("../fixtures/quranify.json")).expect("valid test catalog")
}

pub fn app(dir: &std::path::Path) -> App {
    app_with_catalog(dir, catalog())
}

pub fn app_with_catalog(dir: &std::path::Path, catalog: QfCatalog) -> App {
    let settings = Settings {
        out_dir: dir.join("out").to_string_lossy().into_owned(),
        ..Settings::default()
    };
    App::with_catalog(
        settings,
        RtlOverrides::default(),
        dir.join("library.json"),
        None,
        catalog,
    )
}

pub fn fatihah_verses() -> Vec<Verse> {
    FATIHAH
        .iter()
        .enumerate()
        .map(|(i, a)| Verse {
            surah: 1,
            ayah: i as u32 + 1,
            arabic: a.to_string(),
            id: format!("Indonesian translation of ayah {}", i + 1),
            en: format!("Translation {}", i + 1),
        })
        .collect()
}

/// Load the Yasser queue (1, 2, 36) without playing audio + Al-Fatihah text.
pub fn load_player(a: &mut App) {
    let catalog = a.catalog();
    let rec = catalog.reciter(92).unwrap();
    let res = resolve_reciter_offline(rec, Some(&[1, 2, 36]), None, catalog);
    assert!(res.ok());
    a.load_playlist(res.tracks, 0);
    a.set_verses(1, fatihah_verses());
}

pub fn now_playing_app(dir: &std::path::Path) -> App {
    let mut a = app(dir);
    load_player(&mut a);
    a.set_tab(Tab::NowPlaying);
    a
}

pub fn render(a: &mut App, w: u16, h: u16) -> (Buffer, Hits) {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| draw(f, a)).unwrap();
    (term.backend().buffer().clone(), a.hits.clone())
}

pub fn row_text(buf: &Buffer, y: u16) -> String {
    let mut s = String::new();
    let mut x = 0u16;
    while x < buf.area.width {
        let sym = buf[(x, y)].symbol();
        if !sym.is_empty() {
            s.push_str(sym);
            x = x.saturating_add(UnicodeWidthStr::width(sym).max(1) as u16);
        } else {
            x += 1;
        }
    }
    s
}

pub fn screen(a: &mut App, w: u16, h: u16) -> String {
    let (buf, _) = render(a, w, h);
    (0..h).map(|y| row_text(&buf, y) + "\n").collect()
}

pub fn assert_no_overflow(buf: &Buffer, w: u16, h: u16, label: &str) {
    assert_eq!(buf.area.width, w);
    assert_eq!(buf.area.height, h);
    for y in 0..h {
        let mut x = 0u16;
        while x < w {
            let sym = buf[(x, y)].symbol();
            if sym.is_empty() {
                x += 1;
                continue;
            }
            let sw = UnicodeWidthStr::width(sym) as u16;
            assert!(
                x.saturating_add(sw) <= w,
                "{label}: grapheme {sym:?} (width {sw}) overflows at ({x},{y}) on {w}×{h}"
            );
            x = x.saturating_add(sw.max(1));
        }
        let line = row_text(buf, y);
        assert!(
            display_width(&line) <= w as usize,
            "{label}: row {y} too wide: {line:?}"
        );
    }
}

pub fn key(a: &mut App, c: KeyCode) {
    a.on_key(KeyEvent::new(c, KeyModifiers::NONE));
}

pub fn ctrl(a: &mut App, c: char) {
    a.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL));
}

pub fn typ(a: &mut App, s: &str) {
    for c in s.chars() {
        key(a, KeyCode::Char(c));
    }
}

pub fn click(x: u16, y: u16) -> MouseEvent {
    MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: x,
        row: y,
        modifiers: KeyModifiers::NONE,
    }
}

pub fn up(x: u16, y: u16) -> MouseEvent {
    MouseEvent {
        kind: MouseEventKind::Up(MouseButton::Left),
        column: x,
        row: y,
        modifiers: KeyModifiers::NONE,
    }
}

pub fn drag(x: u16, y: u16) -> MouseEvent {
    MouseEvent {
        kind: MouseEventKind::Drag(MouseButton::Left),
        column: x,
        row: y,
        modifiers: KeyModifiers::NONE,
    }
}

pub fn wheel(x: u16, y: u16, down: bool) -> MouseEvent {
    MouseEvent {
        kind: if down {
            MouseEventKind::ScrollDown
        } else {
            MouseEventKind::ScrollUp
        },
        column: x,
        row: y,
        modifiers: KeyModifiers::NONE,
    }
}

/// First coordinate (from the last hit) matching the predicate.
pub fn find(a: &App, pred: impl Fn(&HitKind) -> bool) -> Option<(u16, u16)> {
    let (w, h) = a.size;
    (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .find(|(x, y)| a.hits.at(*x, *y).is_some_and(|k| pred(&k)))
}

pub fn at(a: &App, pred: impl Fn(&HitKind) -> bool) -> (u16, u16) {
    find(a, pred).expect("hit not found")
}

/// Hover over every button/chip in the player bar; there must be no underline.
/// Returns the number of buttons tested.
pub fn assert_bar_hover_not_underlined(a: &mut App, w: u16, h: u16, label: &str) -> usize {
    use ratatui::style::Modifier;
    let c = quranify::tui::layout::chrome(w, h);
    let y0 = c.top_h + c.body_h(h);
    let y1 = y0 + c.player_h;
    a.hover = None;
    a.pressed = None;
    render(a, w, h);
    let rects: Vec<_> = a
        .hits
        .regions
        .iter()
        .map(|r| r.rect)
        .filter(|r| r.y >= y0 && r.y < y1)
        .collect();
    assert!(!rects.is_empty(), "{label}: no buttons in the bar");
    for r in &rects {
        a.hover = Some((r.x + r.width / 2, r.y));
        let (buf, _) = render(a, w, h);
        for y in y0..y1 {
            for x in 0..w {
                assert!(
                    !buf[(x, y)].modifier.contains(Modifier::UNDERLINED),
                    "{label}: underline on hover {r:?} at ({x},{y})"
                );
            }
        }
    }
    a.hover = None;
    rects.len()
}
