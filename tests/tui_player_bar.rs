//! Bottom player bar (style 1): height, states, click targets, no overflow.

mod common;

use common::*;
use quranify::player::engine::{PlayState, PlaybackStatus};
use quranify::tui::app::{App, InputTarget, Overlay};
use quranify::tui::layout;
use quranify::tui::mouse::{Ctrl, HitKind};
use quranify::tui::player_bar::{bar_state, BarState};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;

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

/// Player bar rows (height from `chrome`).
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
fn heights_follow_height_not_width() {
    let d = tempfile::tempdir().unwrap();
    let mut a = app(d.path());
    load_player(&mut a);
    playing(&mut a);
    for (w, h, n) in [
        (140, 42, 6),
        (100, 30, 6),
        (64, 30, 6),
        (40, 24, 6),
        (140, 20, 5),
        (64, 16, 5),
        (80, 15, 1),
        (80, 12, 1),
    ] {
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
fn six_line_anatomy_at_140() {
    let d = tempfile::tempdir().unwrap();
    let mut a = app(d.path());
    load_player(&mut a);
    playing(&mut a);
    let rows = bar(&mut a, 140, 42);
    for r in &rows {
        println!("{r}");
    }
    // frame: only a short status title on the left, no tag on the right
    let top = &rows[0];
    assert!(top.contains("╭─ ▶ Now playing ─"), "{top}");
    assert!(
        !top.contains("stream") && !top.contains("≡") && !top.contains("0:21"),
        "{top}"
    );
    assert!(top.trim_end().ends_with("─╮"), "{top}");
    let bot = &rows[5];
    assert!(!bot.contains("0:21") && !bot.contains("paused"), "{bot}");
    // row 1: identity on the left, chips + volume on the right
    assert!(rows[1].contains("1 Al-Fatihah"), "{}", rows[1]);
    assert!(
        rows[1].contains("Continuous") && rows[1].contains("1.0×") && rows[1].contains("sleep"),
        "{}",
        rows[1]
    );
    assert!(rows[1].contains("70"), "{}", rows[1]);
    assert!(!rows[1].contains("stream"), "the badge is on the bottom row");
    // row 2: ONLY the transport
    assert!(rows[2].contains("❚❚") && rows[2].contains("‹‹") && rows[2].contains("››"));
    assert!(
        !rows[2].contains("Continuous") && !rows[2].contains("0:21") && !rows[2].contains("70"),
        "{}",
        rows[2]
    );
    // row 3: full-width progress, fixed-width times
    assert!(
        rows[3].contains("0:21") && rows[3].contains("−0:34"),
        "{}",
        rows[3]
    );
    // row 4: meta + stream badge + queue position
    assert!(rows[4].contains("The Opening"), "{}", rows[4]);
    assert!(rows[4].contains("≈ ayah"), "{}", rows[4]);
    assert!(rows[4].contains("Yasser"), "{}", rows[4]);
    assert!(
        rows[4].contains("Quranify stream · not downloaded"),
        "{}",
        rows[4]
    );
    assert!(rows[4].contains("≡ 1/3"), "{}", rows[4]);
    // main click targets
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
    assert!(pr.width > 110, "full-width progress: {pr:?}");
    // padding: progress does not touch the left/right frame (≥ 2 columns of padding + time)
    assert!(pr.x > 4 + 6, "{pr:?}");
    assert!(pr.right() + 1 + 6 <= 139, "{pr:?}");
}

#[test]
fn transport_is_centered_on_the_card() {
    let d = tempfile::tempdir().unwrap();
    let mut a = app(d.path());
    load_player(&mut a);
    playing(&mut a);
    for w in [140u16, 100, 64, 52, 44, 40] {
        render(&mut a, w, 30);
        let first = a
            .hits
            .rect_of(&quranify::tui::mouse::Hit::Ctrl(Ctrl::Prev))
            .unwrap();
        let play = a
            .hits
            .rect_of(&quranify::tui::mouse::Hit::Ctrl(Ctrl::Play))
            .unwrap();
        let last = a
            .hits
            .rect_of(&quranify::tui::mouse::Hit::Ctrl(Ctrl::Next))
            .unwrap();
        let (lo, hi) = if let (Some(s), Some(r)) = (
            a.hits.rect_of(&quranify::tui::mouse::Hit::Ctrl(Ctrl::Shuffle)),
            a.hits.rect_of(&quranify::tui::mouse::Hit::Ctrl(Ctrl::Repeat)),
        ) {
            // Repeat is also a chip on the top row; take the one on the transport row
            let rr = a
                .hits
                .regions
                .iter()
                .filter(|g| g.hit == quranify::tui::mouse::Hit::Ctrl(Ctrl::Repeat) && g.rect.y == play.y)
                .map(|g| g.rect)
                .next()
                .unwrap_or(r);
            (s.x, rr.right())
        } else {
            (first.x, last.right())
        };
        let inset = u16::from(w >= 44);
        // 2 × card center (card = width − 2·inset, starting at inset)
        let card_mid2 = (2 * inset + (w - 2 * inset)) as i32;
        let mid2 = (lo + hi) as i32;
        assert!(
            (mid2 - card_mid2).abs() <= 2,
            "{w}: cluster [{lo},{hi}) not centered in the card (2·center {mid2} vs {card_mid2})"
        );
        // a single row with only the transport
        let rows = bar_rows(&render(&mut a, w, 30).0, w, 30);
        assert!(
            !rows[2].contains("Continuous") && !rows[2].contains("0:21"),
            "{w}: {}",
            rows[2]
        );
    }
}

#[test]
fn collapse_at_64_and_40() {
    let d = tempfile::tempdir().unwrap();
    let mut a = app(d.path());
    load_player(&mut a);
    playing(&mut a);
    // 64: full title, volume without a track, no chips, meta + short badge
    let rows = bar(&mut a, 64, 30);
    for r in &rows {
        println!("{r}");
    }
    assert_eq!(rows.len(), 6);
    assert!(rows[0].contains("▶ Now playing"), "{}", rows[0]);
    assert!(
        rows[1].contains("Al-Fatihah") && rows[1].contains("70"),
        "{}",
        rows[1]
    );
    assert!(!rows[1].contains("Continuous"), "no chips at 64");
    assert!(rows[2].contains("⇄") && rows[2].contains("↻") && rows[2].contains("❚❚"));
    assert!(
        rows[3].contains("0:21") && rows[3].contains("−0:34"),
        "{}",
        rows[3]
    );
    assert!(
        rows[4].contains("Yasser") && rows[4].contains("stream"),
        "{}",
        rows[4]
    );
    assert!(rows[4].contains("≡ 1/3"), "{}", rows[4]);
    // 40: short title, compact transport, short badge + queue
    let rows = bar(&mut a, 40, 30);
    for r in &rows {
        println!("{r}");
    }
    assert!(rows[0].contains("╭─ ▶ Playing ─"), "{}", rows[0]);
    assert!(!rows[0].contains("Now"), "{}", rows[0]);
    assert!(rows[1].contains("Al-Fatihah"), "{}", rows[1]);
    assert!(rows[2].contains("❚❚") && !rows[2].contains("⇄"), "{}", rows[2]);
    assert!(
        rows[3].contains("0:21") && rows[3].contains("−0:34"),
        "{}",
        rows[3]
    );
    assert!(
        rows[4].contains("stream") && rows[4].contains("≡ 1/3"),
        "{}",
        rows[4]
    );
    for w in [64u16, 40] {
        render(&mut a, w, 30);
        for c in [Ctrl::Prev, Ctrl::Play, Ctrl::Next, Ctrl::Queue] {
            assert!(find(&a, |k| *k == HitKind::Ctrl(c)).is_some(), "{w}: {c:?}");
        }
        assert!(a.hits.progress_rect().is_some());
    }
}

#[test]
fn compact_card_on_short_terminals_and_one_line_below_16() {
    let d = tempfile::tempdir().unwrap();
    let mut a = app(d.path());
    load_player(&mut a);
    playing(&mut a);
    for w in [140u16, 100, 64, 40] {
        let rows = bar(&mut a, w, 20);
        for r in &rows {
            println!("{r}");
        }
        assert_eq!(rows.len(), 5, "{w}");
        assert!(rows[0].contains("▶"), "{w}: {}", rows[0]);
        assert!(rows[1].contains("Al-Fatihah"), "{w}: {}", rows[1]);
        assert!(rows[1].contains("≡ 1/3"), "{w}: {}", rows[1]);
        assert!(rows[2].contains("❚❚"), "{w}: {}", rows[2]);
        assert!(
            rows[3].contains("0:21") && rows[3].contains("−0:34"),
            "{w}: {}",
            rows[3]
        );
        assert!(a.hits.progress_rect().is_some());
    }
    let rows = bar(&mut a, 80, 14);
    assert_eq!(rows.len(), 1);
    assert!(
        rows[0].contains("Al-Fatihah") && rows[0].contains("≡ 1/3"),
        "{}",
        rows[0]
    );
    assert!(find(&a, |k| *k == HitKind::Ctrl(Ctrl::Play)).is_some());
}

#[test]
fn volume_is_a_continuous_track_and_progress_has_no_stair() {
    use ratatui::style::Color;
    let d = tempfile::tempdir().unwrap();
    let mut a = app(d.path());
    load_player(&mut a);
    playing(&mut a);
    let (buf, hits) = render(&mut a, 140, 42);
    let c = layout::chrome(140, 42);
    let y0 = c.top_h + c.body_h(42);
    // volume track: every track cell has a filled/track background (not the card background)
    let vr = hits
        .regions
        .iter()
        .find_map(|r| matches!(r.hit, quranify::tui::mouse::Hit::Volume { .. }).then_some(r.rect))
        .unwrap();
    let card_bg = buf[(vr.x - 3, vr.y)].bg;
    for x in vr.x..vr.right() {
        let bg = buf[(x, vr.y)].bg;
        assert_ne!(bg, card_bg, "volume cell {x} without a track background");
        assert!(matches!(bg, Color::Rgb(..)));
    }
    // progress: not the first content row, and not touching the frame (the ┃ column and frame cells have no track background)
    let pr = hits.progress_rect().unwrap();
    assert!(pr.y > y0 + 1, "progress is not on the first content row: {pr:?}");
    let track = buf[(pr.right() - 1, pr.y)].bg;
    for x in 0..pr.x {
        assert_ne!(buf[(x, pr.y)].bg, track, "track background leaks left at x={x}");
    }
    for x in pr.right()..140 {
        assert_ne!(buf[(x, pr.y)].bg, track, "track background leaks right at x={x}");
    }
    // fixed-width times: the track starts at the same column for 0:21 and 12:34 / 1:02:05
    let x1 = pr.x;
    a.status = Some(status(PlayState::Playing, Some(754.0), Some(1200.0)));
    render(&mut a, 140, 42);
    assert_eq!(a.hits.progress_rect().unwrap().x, x1);
}

#[test]
fn states_render() {
    let d = tempfile::tempdir().unwrap();
    // idle
    let mut a = app(d.path());
    assert_eq!(bar_state(&a), BarState::Idle);
    let (buf, hits) = render(&mut a, 64, 24);
    let r = hits
        .rect_of(&quranify::tui::mouse::Hit::Ctrl(Ctrl::Queue))
        .unwrap();
    assert_eq!(r.y, 21);
    assert!(row_text(&buf, r.y).contains("Nothing playing"));
    assert!(hits.progress_rect().is_none());
    // ready (queue loaded, not playing yet)
    load_player(&mut a);
    assert_eq!(bar_state(&a), BarState::Ready);
    let rows = bar(&mut a, 140, 42);
    assert!(rows[0].contains("Ready") && rows[2].contains('▶'), "{rows:?}");
    // playing
    playing(&mut a);
    assert_eq!(bar_state(&a), BarState::Playing);
    assert!(bar(&mut a, 140, 42)[0].contains("▶ Now playing"));
    // paused: frame title, identity without "· paused"
    a.status = Some(status(PlayState::Paused, Some(21.0), Some(55.0)));
    assert_eq!(bar_state(&a), BarState::Paused);
    let rows = bar(&mut a, 140, 42);
    assert!(rows[0].contains("╭─ ❚❚ Paused ─"), "{rows:?}");
    assert!(!rows[1].contains("paused") && rows[2].contains('▶'), "{rows:?}");
    // loading the stream
    a.status = Some(status(PlayState::Playing, None, None));
    assert_eq!(bar_state(&a), BarState::Loading);
    let rows = bar(&mut a, 140, 42);
    assert!(rows[0].contains("◌ Loading"), "{}", rows[0]);
    assert!(rows[3].contains("loading stream"), "{}", rows[3]);
    let mut s = status(PlayState::Playing, Some(3.0), Some(55.0));
    s.buffering = true;
    a.status = Some(s);
    assert_eq!(bar_state(&a), BarState::Loading);
    // error
    let mut s = status(PlayState::Error, None, None);
    s.error = Some("mpv not found\nInstall mpv, then try again".into());
    a.status = Some(s);
    assert_eq!(bar_state(&a), BarState::Error);
    for (w, h) in [(140, 42), (64, 30), (40, 20), (40, 12)] {
        let rows = bar(&mut a, w, h);
        assert!(rows.concat().contains("! mpv"), "{w}: {rows:?}");
        if h > 12 {
            assert!(rows[0].contains("✕ Error"), "{w}: {}", rows[0]);
            assert!(find(&a, |k| *k == HitKind::Ctrl(Ctrl::Retry)).is_some(), "{w}");
        }
    }
    // muted
    let mut s = status(PlayState::Playing, Some(21.0), Some(55.0));
    s.muted = true;
    a.status = Some(s);
    let rows = bar(&mut a, 140, 42);
    assert!(rows[0].contains("▶ Now playing"), "{}", rows[0]);
    assert!(rows[1].contains("muted") && rows[1].contains('⨯'), "{}", rows[1]);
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
    assert!(rows[1].contains("muted"));
    key(&mut a, ratatui::crossterm::event::KeyCode::Char('M'));
    assert!(!a.player.as_ref().unwrap().engine.muted);

    // sleep timer
    render(&mut a, 140, 42);
    let (x, y) = at(&a, |k| *k == HitKind::Ctrl(Ctrl::Sleep));
    a.on_mouse(click(x, y));
    assert_eq!(a.sleep_remaining_mins(), Some(15));
    key(&mut a, ratatui::crossterm::event::KeyCode::Char('T'));
    assert_eq!(a.sleep_remaining_mins(), Some(30));
    assert!(bar(&mut a, 140, 42)[1].contains("sleep 30m"));
    key(&mut a, ratatui::crossterm::event::KeyCode::Char('T'));
    key(&mut a, ratatui::crossterm::event::KeyCode::Char('T'));
    assert_eq!(a.sleep_remaining_mins(), None);

    // speed: the chip only exists with the mpv backend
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
    assert_eq!(before, after, "hover/press only change the style");
}

#[test]
fn hovered_bar_buttons_are_not_underlined() {
    let d = tempfile::tempdir().unwrap();
    let mut a = app(d.path());
    load_player(&mut a);
    playing(&mut a);
    for (w, h) in [(140, 42), (100, 30), (64, 20), (40, 14)] {
        let n = assert_bar_hover_not_underlined(&mut a, w, h, &format!("{w}x{h}"));
        assert!(n >= 3, "{w}x{h}: {n}");
    }
    // hover still changes the pill background (the existing cue is kept)
    render(&mut a, 140, 42);
    let (x, y) = at(&a, |k| *k == HitKind::Ctrl(Ctrl::Next));
    let plain = render(&mut a, 140, 42).0[(x, y)].bg;
    a.hover = Some((x, y));
    let hov = render(&mut a, 140, 42).0[(x, y)].bg;
    assert_ne!(plain, hov, "hover changes the background");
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
            s.error = Some("failed to load the stream".into());
            s
        },
    ];
    for st in states {
        a.status = Some(st);
        for w in [40u16, 44, 52, 64, 80, 99, 100, 120, 140, 200] {
            for h in [12u16, 15, 16, 18, 20, 24, 42] {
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
                            "{w}×{h}: hit {:?} outside the bar",
                            r
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn ambient_picker_routes_mouse_and_keys_to_independent_volume() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    load_player(&mut a);
    playing(&mut a);
    render(&mut a, 140, 42);

    let (x, y) = find(&a, |k| *k == HitKind::Ctrl(Ctrl::Ambient)).unwrap();
    a.on_mouse(click(x, y));
    assert_eq!(a.overlay, Overlay::Ambient);
    let contents = screen(&mut a, 40, 16);
    assert!(contents.contains("Rain") && contents.contains("River"));
    assert!(contents.contains("Campfire") && contents.contains("15%"));

    key(&mut a, KeyCode::Right);
    let contents = screen(&mut a, 40, 16);
    assert!(contents.contains("20%"));
    let (x, y) = find(&a, |k| *k == HitKind::Ctrl(Ctrl::AmbientVolume(-5))).unwrap();
    a.on_mouse(click(x, y));
    assert!(screen(&mut a, 40, 16).contains("15%"));
    assert_eq!(a.player.as_ref().unwrap().engine.volume, 70);

    key(&mut a, KeyCode::End);
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.input.as_ref().unwrap().target, InputTarget::AmbientFile);
    key(&mut a, KeyCode::Esc);
    assert!(a.input.is_none());
    key(&mut a, KeyCode::Esc);
    assert_eq!(a.overlay, Overlay::None);
    key(&mut a, KeyCode::Char('B'));
    assert_eq!(a.overlay, Overlay::Ambient);
}
