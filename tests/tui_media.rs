//! Media controls: terminal media keys, OS metadata, and old shortcuts kept intact.

mod common;

use common::*;
use quranify::media::{MediaCmd, MediaStatus, NowPlaying, PlayKind};
use quranify::player::engine::{PlayState, PlaybackStatus};
use quranify::tui::app::{Overlay, SETTING_KEYS};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MediaKeyCode};

fn status(state: PlayState, pos: Option<f64>, dur: Option<f64>) -> PlaybackStatus {
    let mut s = PlaybackStatus::idle(70);
    s.state = state;
    s.position = pos;
    s.duration = dur;
    s
}

#[test]
fn now_playing_without_track_is_idle() {
    let d = tempfile::tempdir().unwrap();
    let a = app(d.path());
    assert_eq!(a.now_playing(), NowPlaying::idle());
}

#[test]
fn now_playing_maps_track_and_status() {
    let d = tempfile::tempdir().unwrap();
    let mut a = app(d.path());
    load_player(&mut a);
    a.status = Some(status(PlayState::Playing, Some(21.0), Some(55.0)));
    let tk = a.current_track().unwrap().clone();
    let np = a.now_playing();
    assert!(np.title.starts_with("1 · "), "{}", np.title);
    assert!(np.title.contains("Fat"), "transliterated name: {}", np.title);
    assert!(
        np.title.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)),
        "nama Arab: {}",
        np.title
    );
    assert_eq!(np.artist, tk.reciter_name);
    assert!(!np.album.is_empty());
    assert_eq!(np.state, PlayKind::Playing);
    assert_eq!(np.position, Some(21.0));
    assert_eq!(np.duration, Some(55.0));
    assert_eq!(np.volume, Some(70));
    // no media URLs in the metadata
    for s in [&np.title, &np.artist, &np.album] {
        assert!(!s.contains("http"), "{s}");
    }

    a.status = Some(status(PlayState::Paused, Some(3.0), Some(55.0)));
    assert_eq!(a.now_playing().state, PlayKind::Paused);
    let mut muted = status(PlayState::Paused, None, None);
    muted.muted = true;
    a.status = Some(muted);
    assert_eq!(a.now_playing().volume, Some(0));
    a.status = Some(status(PlayState::Error, None, None));
    assert_eq!(a.now_playing().state, PlayKind::Stopped);
}

#[test]
fn terminal_media_keys_do_not_leak_into_ui() {
    let d = tempfile::tempdir().unwrap();
    let mut a = app(d.path());
    let tab = a.tab;
    for m in [
        MediaKeyCode::Record,
        MediaKeyCode::Reverse,
        MediaKeyCode::RaiseVolume,
        MediaKeyCode::MuteVolume,
    ] {
        key(&mut a, KeyCode::Media(m));
    }
    assert!(!a.quit);
    assert_eq!(a.tab, tab);
    assert_eq!(a.overlay, Overlay::None);
    // in the palette: media keys do not type anything
    ctrl(&mut a, 'p');
    assert_eq!(a.overlay, Overlay::Palette);
    key(&mut a, KeyCode::Media(MediaKeyCode::LowerVolume));
    assert_eq!(a.overlay, Overlay::Palette);
    assert!(a.palette.query.is_empty());
}

#[test]
fn media_volume_and_mute_commands() {
    let d = tempfile::tempdir().unwrap();
    let mut a = app(d.path());
    load_player(&mut a);
    a.media_cmd(MediaCmd::SetVolume(40));
    assert_eq!(a.player.as_ref().unwrap().engine.volume, 40);
    key(&mut a, KeyCode::Media(MediaKeyCode::RaiseVolume));
    assert_eq!(a.player.as_ref().unwrap().engine.volume, 45);
    key(&mut a, KeyCode::Media(MediaKeyCode::LowerVolume));
    key(&mut a, KeyCode::Media(MediaKeyCode::LowerVolume));
    assert_eq!(a.player.as_ref().unwrap().engine.volume, 35);
    let m = a.player.as_ref().unwrap().engine.muted;
    key(&mut a, KeyCode::Media(MediaKeyCode::MuteVolume));
    assert_eq!(a.player.as_ref().unwrap().engine.muted, !m);
    // seek without a session: safe
    a.media_cmd(MediaCmd::SeekBy(-10.0));
    a.media_cmd(MediaCmd::SetPosition(5.0));
    a.media_cmd(MediaCmd::Pause);
}

#[test]
fn existing_bindings_still_work() {
    let d = tempfile::tempdir().unwrap();
    let mut a = app(d.path());
    // q = queue drawer, Esc closes
    key(&mut a, KeyCode::Char('q'));
    assert_eq!(a.overlay, Overlay::Drawer);
    key(&mut a, KeyCode::Esc);
    assert_eq!(a.overlay, Overlay::None);
    // ? = help, Esc closes
    key(&mut a, KeyCode::Char('?'));
    assert_eq!(a.overlay, Overlay::Help);
    key(&mut a, KeyCode::Esc);
    assert_eq!(a.overlay, Overlay::None);
    // Ctrl+K = palette, Esc closes
    ctrl(&mut a, 'k');
    assert_eq!(a.overlay, Overlay::Palette);
    key(&mut a, KeyCode::Esc);
    assert_eq!(a.overlay, Overlay::None);
    assert!(!a.quit);
    // Shift+Q (the kitty protocol reports 'Q' + SHIFT) = quit
    a.on_key(KeyEvent::new(KeyCode::Char('Q'), KeyModifiers::SHIFT));
    assert!(a.quit);
    let mut b = app(d.path());
    ctrl(&mut b, 'c');
    assert!(b.quit);
    let mut c = app(d.path());
    ctrl(&mut c, 'q');
    assert!(c.quit);
}

#[test]
fn settings_row_shows_media_status() {
    let d = tempfile::tempdir().unwrap();
    let mut a = app(d.path());
    let i = SETTING_KEYS.iter().position(|k| *k == "media_controls").unwrap();
    a.media_controls = true;
    a.media_status = MediaStatus::Active("MPRIS");
    assert_eq!(a.setting_value(i), "active · MPRIS");
    a.media_status = MediaStatus::Unavailable("no session D-Bus".into());
    assert!(a.setting_value(i).starts_with("unavailable"));
    a.media_controls = false;
    assert_eq!(a.setting_value(i), "off");
    // shown on the Settings screen and in help
    a.set_tab(quranify::tui::app::Tab::Settings);
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("OS media controls"), "{s}");
    key(&mut a, KeyCode::Char('?'));
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("OS media"), "{s}");
    key(&mut a, KeyCode::Esc);
    // the Indonesian UI keeps its labels
    a.set_lang(quranify::labels::Lang::Id);
    a.media_controls = true;
    a.media_status = MediaStatus::Active("MPRIS");
    assert_eq!(a.setting_value(i), "aktif · MPRIS");
    a.set_tab(quranify::tui::app::Tab::Settings);
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("Kontrol media OS"), "{s}");
}
