//! Bilah pemutar bawah (gaya 1): tinggi, keadaan, sasaran klik, tanpa luap.

mod common;

use common::*;
use quranify::player::engine::{PlayState, PlaybackStatus};
use quranify::tui::app::App;
use quranify::tui::layout;
use quranify::tui::mouse::{Ctrl, HitKind};
use quranify::tui::player_bar::{bar_state, BarState};
use ratatui::buffer::Buffer;

fn status(state: PlayState, pos: Option<f64>, dur: Option<f64>) -> PlaybackStatus {
    let mut s = PlaybackStatus::idle(70);
    s.state = state;
    s.position = pos;
    s.duration = dur;
    s.backend = Some("mpv".into());
    s
}

fn playing(a: &mut App) {
    a.status = Some(status(PlayState::Playing, Some(21.0), Some(55.0)));
}

/// Baris bilah pemutar (tinggi dari `chrome`).
fn bar_rows(buf: &Buffer, w: u16, h: u16) -> Vec<String> {
    let c = layout::chrome(w, h);
    let y0 = c.top_h + c.body_h(h);
    (y0..y0 + c.player_h).map(|y| row_text(buf, y)).collect()
}

fn bar(a: &mut App, w: u16, h: u16) -> Vec<String> {
    let (buf, _) = render(a, w, h);
    assert_no_overflow(&buf, w, h, "bar");
    bar_rows(&buf, w, h)
}

#[test]
fn heights_follow_width() {
    let d = tempfile::tempdir().unwrap();
    let mut a = app(d.path());
    load_player(&mut a);
    playing(&mut a);
    for (w, h, n) in [(140, 42, 4), (100, 30, 4), (64, 30, 3), (40, 24, 3), (80, 12, 1)] {
        let rows = bar(&mut a, w, h);
        assert_eq!(rows.len(), n, "{w}×{h}");
        if n > 1 {
            assert!(
                rows[0].contains('╭') && rows[0].contains('╮'),
                "{w}: {:?}",
                rows[0]
            );
            assert!(
                rows[n - 1].contains('╰') && rows[n - 1].contains('╯'),
                "{w}: {:?}",
                rows[n - 1]
            );
        }
    }
}

#[test]
fn four_line_anatomy_at_140() {
    let d = tempfile::tempdir().unwrap();
    let mut a = app(d.path());
    load_player(&mut a);
    playing(&mut a);
    let rows = bar(&mut a, 140, 42);
    for r in &rows {
        println!("{r}");
    }
    let top = &rows[0];
    assert!(top.contains("1 Al-Fatihah"), "{top}");
    assert!(top.contains("Yasser"), "{top}");
    assert!(top.contains("aliran Quranify · tidak diunduh"), "{top}");
    assert!(top.contains("≡ 3"), "{top}");
    assert!(top.contains("≈ ayat"), "{top}");
    // kluster tengah
    assert!(rows[2].contains("❚❚") && rows[2].contains("‹‹") && rows[2].contains("››"));
    assert!(rows[2].contains("Beruntun") && rows[2].contains("1.0×") && rows[2].contains("tidur"));
    assert!(rows[2].contains("70"));
    // waktu di bingkai bawah
    assert!(
        rows[3].contains("0:21") && rows[3].contains("−0:34"),
        "{}",
        rows[3]
    );
    // sasaran klik utama
    for c in [
        Ctrl::Shuffle,
        Ctrl::Prev,
        Ctrl::Play,
        Ctrl::Next,
        Ctrl::Repeat,
        Ctrl::Queue,
        Ctrl::Mute,
        Ctrl::Speed,
        Ctrl::Sleep,
        Ctrl::VolDown,
    ] {
        assert!(find(&a, |k| *k == HitKind::Ctrl(c)).is_some(), "{c:?}");
    }
    assert!(find(&a, |k| *k == HitKind::NowPlaying).is_some());
    assert!(find(&a, |k| matches!(k, HitKind::Volume { .. })).is_some());
    let pr = a.hits.progress_rect().unwrap();
    assert!(pr.width > 120, "progres penuh lebar: {pr:?}");
}

#[test]
fn three_line_at_64_and_40() {
    let d = tempfile::tempdir().unwrap();
    let mut a = app(d.path());
    load_player(&mut a);
    playing(&mut a);
    for w in [64u16, 40] {
        let rows = bar(&mut a, w, 30);
        for r in &rows {
            println!("{r}");
        }
        assert_eq!(rows.len(), 3);
        assert!(rows[0].contains("Al-Fatihah"), "{w}: {}", rows[0]);
        assert!(rows[0].contains("≡ 3"), "{w}: {}", rows[0]);
        assert!(
            rows[1].contains("0:21") && rows[1].contains("❚❚"),
            "{w}: {}",
            rows[1]
        );
        assert!(!rows[1].contains("tidur"), "chip tidak ada di 3 baris");
        assert!(rows.concat().contains("aliran"), "{w}: lencana aliran");
        for c in [Ctrl::Prev, Ctrl::Play, Ctrl::Next, Ctrl::Queue] {
            assert!(find(&a, |k| *k == HitKind::Ctrl(c)).is_some(), "{w}: {c:?}");
        }
        assert!(a.hits.progress_rect().is_some());
    }
}

#[test]
fn states_render() {
    let d = tempfile::tempdir().unwrap();
    // diam
    let mut a = app(d.path());
    assert_eq!(bar_state(&a), BarState::Idle);
    let rows = bar(&mut a, 140, 42);
    assert!(
        rows[0].contains("Pemutar") && rows[0].contains("≡ 0"),
        "{}",
        rows[0]
    );
    assert!(rows[3].contains("--:--"));
    // siap (antrean dimuat, belum diputar)
    load_player(&mut a);
    assert_eq!(bar_state(&a), BarState::Ready);
    assert!(bar(&mut a, 140, 42)[2].contains('▶'));
    // memutar
    playing(&mut a);
    assert_eq!(bar_state(&a), BarState::Playing);
    // jeda
    a.status = Some(status(PlayState::Paused, Some(21.0), Some(55.0)));
    assert_eq!(bar_state(&a), BarState::Paused);
    let rows = bar(&mut a, 140, 42);
    assert!(rows[0].contains("· jeda") && rows[2].contains('▶'), "{rows:?}");
    // memuat aliran
    a.status = Some(status(PlayState::Playing, None, None));
    assert_eq!(bar_state(&a), BarState::Loading);
    let rows = bar(&mut a, 140, 42);
    assert!(rows[3].contains("memuat aliran"), "{}", rows[3]);
    let mut s = status(PlayState::Playing, Some(3.0), Some(55.0));
    s.buffering = true;
    a.status = Some(s);
    assert_eq!(bar_state(&a), BarState::Loading);
    // galat
    let mut s = status(PlayState::Error, None, None);
    s.error = Some("mpv tidak ditemukan\nPasang mpv lalu coba lagi".into());
    a.status = Some(s);
    assert_eq!(bar_state(&a), BarState::Error);
    for (w, h) in [(140, 42), (64, 30), (40, 12)] {
        let rows = bar(&mut a, w, h);
        assert!(rows.concat().contains("! mpv"), "{w}: {rows:?}");
        if h > 12 {
            assert!(find(&a, |k| *k == HitKind::Ctrl(Ctrl::Retry)).is_some(), "{w}");
        }
    }
    // bisu
    let mut s = status(PlayState::Playing, Some(21.0), Some(55.0));
    s.muted = true;
    a.status = Some(s);
    let rows = bar(&mut a, 140, 42);
    assert!(rows[2].contains("bisu") && rows[2].contains('⨯'), "{}", rows[2]);
}

#[test]
fn mute_speed_sleep_clicks_and_keys() {
    let d = tempfile::tempdir().unwrap();
    let mut a = app(d.path());
    load_player(&mut a);
    playing(&mut a);
    render(&mut a, 140, 42);
    let (x, y) = at(&a, |k| *k == HitKind::Ctrl(Ctrl::Mute));
    a.on_mouse(click(x, y));
    a.on_mouse(up(x, y));
    assert!(a.status.as_ref().unwrap().muted);
    assert!(a.player.as_ref().unwrap().engine.muted);
    let rows = bar(&mut a, 140, 42);
    assert!(rows[2].contains("bisu"));
    key(&mut a, ratatui::crossterm::event::KeyCode::Char('M'));
    assert!(!a.player.as_ref().unwrap().engine.muted);

    // timer tidur
    render(&mut a, 140, 42);
    let (x, y) = at(&a, |k| *k == HitKind::Ctrl(Ctrl::Sleep));
    a.on_mouse(click(x, y));
    assert_eq!(a.sleep_remaining_mins(), Some(15));
    key(&mut a, ratatui::crossterm::event::KeyCode::Char('T'));
    assert_eq!(a.sleep_remaining_mins(), Some(30));
    assert!(bar(&mut a, 140, 42)[2].contains("tidur 30m"));
    key(&mut a, ratatui::crossterm::event::KeyCode::Char('T'));
    key(&mut a, ratatui::crossterm::event::KeyCode::Char('T'));
    assert_eq!(a.sleep_remaining_mins(), None);

    // kecepatan: chip hanya ada dengan backend mpv
    let mut s = status(PlayState::Playing, Some(21.0), Some(55.0));
    s.backend = Some("ffplay".into());
    a.status = Some(s);
    render(&mut a, 140, 42);
    assert!(find(&a, |k| *k == HitKind::Ctrl(Ctrl::Speed)).is_none());
}

#[test]
fn hover_and_press_do_not_break_layout() {
    let d = tempfile::tempdir().unwrap();
    let mut a = app(d.path());
    load_player(&mut a);
    playing(&mut a);
    render(&mut a, 140, 42);
    let (x, y) = at(&a, |k| *k == HitKind::Ctrl(Ctrl::Next));
    a.hover = Some((x, y));
    let before = bar(&mut a, 140, 42);
    a.pressed = Some((x, y));
    let after = bar(&mut a, 140, 42);
    assert_eq!(before, after, "hover/tekan hanya mengubah gaya");
}

#[test]
fn no_overflow_and_hits_inside_bar_at_many_widths() {
    let d = tempfile::tempdir().unwrap();
    let mut a = app(d.path());
    load_player(&mut a);
    let states = [
        status(PlayState::Playing, Some(21.0), Some(55.0)),
        status(PlayState::Paused, Some(21.0), Some(55.0)),
        status(PlayState::Playing, None, None),
        {
            let mut s = status(PlayState::Error, None, None);
            s.error = Some("gagal memuat aliran".into());
            s
        },
    ];
    for st in states {
        a.status = Some(st);
        for w in [40u16, 44, 52, 64, 80, 99, 100, 120, 140, 200] {
            for h in [12u16, 18, 24, 42] {
                let (buf, hits) = render(&mut a, w, h);
                assert_no_overflow(&buf, w, h, "bar");
                let c = layout::chrome(w, h);
                let y0 = c.top_h + c.body_h(h);
                let bar_rect = ratatui::layout::Rect::new(0, y0, w, c.player_h);
                for r in &hits.regions {
                    if r.rect.y >= y0 && r.rect.y < y0 + c.player_h {
                        assert!(
                            bar_rect.contains(ratatui::layout::Position::new(
                                r.rect.right() - 1,
                                r.rect.bottom() - 1
                            )),
                            "{w}×{h}: hit {:?} di luar bilah",
                            r
                        );
                    }
                }
            }
        }
    }
}
