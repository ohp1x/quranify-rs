//! Tetikus: hit region dicatat saat menggambar dan dipetakan ke tata letak baru.

mod common;

use std::time::Duration;

use common::*;
use quranify::tui::app::{BrowseId, Focus, Overlay, RepeatMode, Tab, PUS_QUEUE};
use quranify::tui::mouse::{Act, Ctrl, HitKind, ListId};
use quranify::tui::qf::View;
use ratatui::crossterm::event::{KeyCode, KeyModifiers};

#[test]
fn render_records_sections_search_lang_and_player() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    load_player(&mut a);
    render(&mut a, 140, 42);
    assert!(find(&a, |k| *k == HitKind::Brand).is_some());
    for i in 0..6 {
        assert!(find(&a, |k| *k == HitKind::Section(i)).is_some(), "section {i}");
    }
    assert!(find(&a, |k| *k == HitKind::Palette).is_some());
    assert!(find(&a, |k| *k == HitKind::Lang).is_some());
    for c in [Ctrl::Prev, Ctrl::Play, Ctrl::Next, Ctrl::Queue] {
        assert!(find(&a, |k| *k == HitKind::Ctrl(c)).is_some(), "{c:?}");
    }
    assert!(a.hits.progress_rect().is_some());
    assert!(find(&a, |k| matches!(k, HitKind::Volume { .. })).is_some());
    assert!(find(&a, |k| *k == HitKind::NowPlaying).is_some());

    // sempit: nav bawah tetap bisa diklik
    render(&mut a, 64, 24);
    for i in 0..6 {
        assert!(find(&a, |k| *k == HitKind::Section(i)).is_some(), "nav {i} @64");
    }
}

#[test]
fn click_sections_brand_and_lang() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    render(&mut a, 140, 42);
    let (x, y) = at(&a, |k| *k == HitKind::Section(2));
    a.on_mouse(click(x, y));
    assert_eq!(a.tab, Tab::Surah);
    render(&mut a, 64, 24);
    let (x, y) = at(&a, |k| *k == HitKind::Section(4));
    a.on_mouse(click(x, y));
    assert_eq!(a.tab, Tab::Pustaka);
    render(&mut a, 140, 42);
    let (x, y) = at(&a, |k| *k == HitKind::Brand);
    a.on_mouse(click(x, y));
    assert_eq!(a.tab, Tab::Home);
    let (x, y) = at(&a, |k| *k == HitKind::Lang);
    a.on_mouse(click(x, y));
    render(&mut a, 140, 42);
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("Home"), "{s}");
}

#[test]
fn click_row_selects_then_second_click_opens_detail() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    a.set_tab(Tab::Reciter);
    render(&mut a, 140, 42);
    let r = a.hits.row_rect(ListId::RecList, 3).expect("baris 3");
    a.on_mouse(click(r.x + 4, r.y));
    assert_eq!(a.b(BrowseId::RecList).selected, 3);
    let id = a.rec_selected().unwrap();
    // detail lebar mengikuti pilihan
    assert_eq!(a.b(BrowseId::RecDetail).view, View::Reciter(id));
    a.on_mouse(up(r.x + 4, r.y));
    std::thread::sleep(Duration::from_millis(450));
    render(&mut a, 140, 42);
    a.on_mouse(click(r.x + 4, r.y));
    assert_eq!(a.cur_focus(), Focus::Detail);
}

#[test]
fn double_click_opens_on_narrow_and_back_link_returns() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    a.set_tab(Tab::Reciter);
    render(&mut a, 64, 24);
    let r = a.hits.row_rect(ListId::RecList, 1).expect("baris 1");
    a.on_mouse(click(r.x + 3, r.y));
    a.on_mouse(click(r.x + 3, r.y));
    assert_eq!(a.cur_focus(), Focus::Detail);
    render(&mut a, 64, 24);
    let (x, y) = at(&a, |k| *k == HitKind::Action(Act::Back));
    a.on_mouse(click(x, y));
    assert_eq!(a.cur_focus(), Focus::List);
}

#[test]
fn filter_chips_and_search_box() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    a.set_tab(Tab::Reciter);
    render(&mut a, 140, 42);
    let all = a.b(BrowseId::RecList).track_rows();
    let (x, y) = at(&a, |k| *k == HitKind::Filter(1));
    a.on_mouse(click(x, y));
    let n = a.b(BrowseId::RecList).track_rows();
    assert!(n <= all);
    render(&mut a, 140, 42);
    let (x, y) = at(&a, |k| *k == HitKind::Filter(0));
    a.on_mouse(click(x, y));
    assert_eq!(a.b(BrowseId::RecList).track_rows(), all);
    // kotak cari di atas → palet
    render(&mut a, 140, 42);
    let (x, y) = at(&a, |k| *k == HitKind::Palette);
    a.on_mouse(click(x, y));
    assert_eq!(a.overlay, Overlay::Palette);
    typ(&mut a, "#36");
    render(&mut a, 140, 42);
    let r = a.hits.row_rect(ListId::Palette, 0).expect("hasil palet");
    a.on_mouse(click(r.x + 2, r.y));
    assert_eq!(a.overlay, Overlay::None);
    assert_eq!(a.tab, Tab::Surah);
    assert_eq!(a.sur_selected(), 36);
}

#[test]
fn home_cards_and_see_all() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    render(&mut a, 140, 42);
    if let Some((x, y)) = find(&a, |k| matches!(k, HitKind::Action(Act::SeeAll(_)))) {
        a.on_mouse(click(x, y));
        assert_ne!(a.tab, Tab::Home);
    }
    a.set_tab(Tab::Home);
    render(&mut a, 140, 42);
    let r = a.hits.row_rect(ListId::Home, 1).expect("kartu");
    a.on_mouse(click(r.x + 1, r.y));
    a.on_mouse(click(r.x + 1, r.y));
    assert_ne!(a.tab, Tab::Home, "klik ganda kartu membuka seksinya");
}

#[test]
fn wheel_scrolls_lists_and_reading() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    a.set_tab(Tab::Surah);
    render(&mut a, 140, 42);
    let r = a.hits.row_rect(ListId::SurList, 0).unwrap();
    for _ in 0..3 {
        a.on_mouse(wheel(r.x + 2, r.y, true));
    }
    assert_eq!(a.b(BrowseId::SurList).selected, 3);
    a.on_mouse(wheel(r.x + 2, r.y, false));
    assert_eq!(a.b(BrowseId::SurList).selected, 2);

    let mut a = now_playing_app(dir.path());
    a.text.follow = false;
    render(&mut a, 100, 20);
    let (x, y) = at(&a, |k| {
        matches!(
            k,
            HitKind::Area(ListId::Reading)
                | HitKind::Row {
                    list: ListId::Reading,
                    ..
                }
        )
    });
    a.on_mouse(wheel(x, y, true));
    assert!(a.text.scroll >= 1, "scroll {}", a.text.scroll);
    assert!(!a.text.follow);
}

#[test]
fn reading_click_ayah_and_display_chips() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = now_playing_app(dir.path());
    render(&mut a, 140, 42);
    let r = a.hits.row_rect(ListId::Reading, 2).expect("ayat 3");
    a.on_mouse(click(r.x + 2, r.y));
    assert_eq!(a.text.cursor, Some(2));
    let (x, y) = at(&a, |k| *k == HitKind::Action(Act::ToggleEn));
    let before = a.text.show_en;
    a.on_mouse(click(x, y));
    assert_ne!(a.text.show_en, before);
    render(&mut a, 140, 42);
    let (x, y) = at(&a, |k| *k == HitKind::Action(Act::Back));
    a.on_mouse(click(x, y));
    assert_ne!(a.tab, Tab::NowPlaying);
}

#[test]
fn player_buttons_mode_and_progress_drag() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    load_player(&mut a);
    render(&mut a, 140, 42);
    let (x, y) = at(&a, |k| *k == HitKind::Ctrl(Ctrl::Repeat));
    let before = a.repeat_mode();
    a.on_mouse(click(x, y));
    assert_ne!(a.repeat_mode(), before);
    let (x, y) = at(&a, |k| *k == HitKind::Ctrl(Ctrl::Queue));
    a.on_mouse(click(x, y));
    assert_eq!(a.overlay, Overlay::Drawer);
    render(&mut a, 140, 42);
    let (x, y) = at(&a, |k| *k == HitKind::Action(Act::ModeRepeatOne));
    a.on_mouse(click(x, y));
    assert_eq!(a.repeat_mode(), RepeatMode::RepeatOne);
    // klik di luar laci menutupnya
    a.on_mouse(click(2, 10));
    assert_eq!(a.overlay, Overlay::None);
    // progres: tanpa durasi, seek tidak panik
    render(&mut a, 140, 42);
    let rect = a.hits.progress_rect().unwrap();
    a.on_mouse(click(rect.x, rect.y));
    a.on_mouse(drag(rect.right() - 1, rect.y));
    a.on_mouse(up(rect.x, rect.y));
    // judul trek membuka Sedang diputar
    let (x, y) = at(&a, |k| *k == HitKind::NowPlaying);
    a.on_mouse(click(x, y));
    assert_eq!(a.tab, Tab::NowPlaying);
}

#[test]
fn queue_buttons_reorder_and_remove() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    load_player(&mut a);
    a.set_tab(Tab::Pustaka);
    a.pus_sub = PUS_QUEUE;
    render(&mut a, 140, 42);
    let surahs = |a: &quranify::tui::app::App| -> Vec<u32> {
        a.player
            .as_ref()
            .unwrap()
            .playlist
            .tracks
            .iter()
            .map(|t| t.surah)
            .collect()
    };
    assert_eq!(surahs(&a), vec![1, 2, 36]);
    let (x, y) = at(&a, |k| *k == HitKind::QueueUp(2));
    a.on_mouse(click(x, y));
    assert_eq!(surahs(&a), vec![1, 36, 2]);
    render(&mut a, 140, 42);
    let (x, y) = at(&a, |k| *k == HitKind::QueueRemove(2));
    a.on_mouse(click(x, y));
    assert_eq!(surahs(&a), vec![1, 36]);
    // sub-tab lewat klik
    render(&mut a, 140, 42);
    let (x, y) = at(&a, |k| *k == HitKind::SubTab(0));
    a.on_mouse(click(x, y));
    assert_eq!(a.pus_sub, 0);
}

#[test]
fn settings_click_toggles_mouse_and_overlays_absorb() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    a.set_tab(Tab::Settings);
    render(&mut a, 140, 42);
    let i = quranify::tui::app::SETTING_KEYS
        .iter()
        .position(|k| *k == "show_harakat")
        .unwrap();
    let before = a.settings.show_harakat;
    let r = a.hits.row_rect(ListId::Settings, i).unwrap();
    a.on_mouse(click(r.x + 3, r.y));
    assert_ne!(a.settings.show_harakat, before);

    // palet terbuka: klik di bawahnya tidak mengenai tab
    a.open_palette("");
    render(&mut a, 140, 42);
    assert_eq!(a.hits.at(2, 41), Some(HitKind::Absorb));
}

#[test]
fn shift_and_disabled_mouse_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    render(&mut a, 140, 42);
    let (x, y) = at(&a, |k| *k == HitKind::Section(2));
    let mut ev = click(x, y);
    ev.modifiers = KeyModifiers::SHIFT;
    a.on_mouse(ev);
    assert_eq!(a.tab, Tab::Home);
    a.mouse = false;
    a.on_mouse(click(x, y));
    assert_eq!(a.tab, Tab::Home);
    let _ = KeyCode::Esc;
}

#[test]
fn resolve_and_cli_no_mouse() {
    assert!(!quranify::paths::resolve_mouse(true, true));
    assert!(quranify::paths::resolve_mouse(false, true));
}
