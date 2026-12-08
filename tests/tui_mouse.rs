//! Tetikus: hit region dicatat saat menggambar dan dipetakan ke tata letak baru.

mod common;

use std::time::Duration;

use common::*;
use quranify::tui::app::{BrowseId, Focus, Overlay, RepeatMode, Tab, PUS_QUEUE};
use quranify::tui::mouse::{Act, Ctrl, HitKind, ListId};
use quranify::tui::qf::View;
use ratatui::crossterm::event::{KeyCode, KeyModifiers};

fn off(a: &quranify::tui::app::App, l: ListId) -> usize {
    a.hits.view(l).expect("daftar digambar").offset
}

fn row_y(a: &quranify::tui::app::App, l: ListId, i: usize) -> Option<u16> {
    a.hits.row_rect(l, i).map(|r| r.y)
}

/// QUR-5: di bawah daftar Surah (seleksi di baris terakhir), roda ke atas harus
/// menggulir tampilan, bukan menyeret seleksi yang terpaku di baris bawah.
#[test]
fn wheel_up_from_bottom_scrolls_viewport_not_selection() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    a.set_tab(Tab::Surah);
    render(&mut a, 140, 42);
    key(&mut a, KeyCode::End);
    render(&mut a, 140, 42);
    let last = a.b(BrowseId::SurList).selected;
    assert_eq!(last, 113);
    let bottom = off(&a, ListId::SurList);
    assert!(bottom > 10, "daftar lebih panjang dari layar: {bottom}");
    let sel_y = row_y(&a, ListId::SurList, last).expect("terpilih tampak");
    let r = a.hits.row_rect(ListId::SurList, bottom).unwrap();
    // satu takik: tampilan naik 3 baris, seleksi tetap (ikut turun 3 baris di layar)
    a.on_mouse(wheel(r.x + 2, r.y + 3, false));
    render(&mut a, 140, 42);
    assert_eq!(off(&a, ListId::SurList), bottom - 3);
    assert_eq!(a.b(BrowseId::SurList).selected, last);
    assert_eq!(
        row_y(&a, ListId::SurList, last),
        None,
        "seleksi keluar layar, tidak dipaku"
    );
    assert_eq!(
        row_y(&a, ListId::SurList, bottom - 3),
        Some(r.y),
        "baris atas = 3 baris lebih awal"
    );
    let _ = sel_y;
    // terus ke atas sampai puncak, lalu berhenti (dibatasi)
    for _ in 0..60 {
        a.on_mouse(wheel(r.x + 2, r.y + 3, false));
    }
    render(&mut a, 140, 42);
    assert_eq!(off(&a, ListId::SurList), 0);
    assert_eq!(a.b(BrowseId::SurList).selected, last);
    // tombol membawa seleksi kembali ke layar (geser seperlunya)
    key(&mut a, KeyCode::Up);
    render(&mut a, 140, 42);
    assert_eq!(a.b(BrowseId::SurList).selected, 112);
    let o = off(&a, ListId::SurList);
    assert!(row_y(&a, ListId::SurList, 112).is_some());
    // panah di dalam tampilan tidak menggeser viewport (seleksi tidak terpaku di bawah)
    for _ in 0..5 {
        key(&mut a, KeyCode::Up);
    }
    render(&mut a, 140, 42);
    assert_eq!(a.b(BrowseId::SurList).selected, 107);
    assert_eq!(
        off(&a, ListId::SurList),
        o,
        "viewport tetap selama seleksi tampak"
    );
    // roda ke bawah di dasar: dibatasi
    for _ in 0..10 {
        a.on_mouse(wheel(r.x + 2, r.y + 3, true));
    }
    render(&mut a, 140, 42);
    assert_eq!(off(&a, ListId::SurList), bottom);
}

/// Beranda: roda menggulir halaman (viewport), seleksi kartu tetap, di semua ukuran.
#[test]
fn home_wheel_scrolls_page_not_selection() {
    let dir = tempfile::tempdir().unwrap();
    for (w, h) in [(140u16, 42u16), (100, 30), (64, 20), (40, 14)] {
        let mut a = app(dir.path());
        load_player(&mut a);
        a.set_tab(Tab::Home);
        render(&mut a, w, h);
        let v = a.hits.view(ListId::Home).unwrap();
        assert_eq!(v.offset, 0);
        let (x, y) = at(&a, |k| {
            matches!(
                k,
                HitKind::Row {
                    list: ListId::Home,
                    ..
                }
            )
        });
        let sel = a.b(BrowseId::Home).selected;
        let top_before = row_text_at(&mut a, w, h);
        // roda ke bawah: halaman bergeser 3 baris per takik, seleksi tetap
        a.on_mouse(wheel(x, y, true));
        render(&mut a, w, h);
        assert_eq!(off(&a, ListId::Home), 3, "{w}x{h}: Beranda meluap & tergulir");
        assert_eq!(a.b(BrowseId::Home).selected, sel, "{w}x{h}: seleksi tetap");
        assert_ne!(row_text_at(&mut a, w, h), top_before, "{w}x{h}: isi bergeser");
        let (buf, _) = render(&mut a, w, h);
        assert_no_overflow(&buf, w, h, &format!("home gulir {w}x{h}"));
        // dibatasi di dasar
        for _ in 0..200 {
            a.on_mouse(wheel(x, y, true));
        }
        render(&mut a, w, h);
        let bottom = off(&a, ListId::Home);
        assert!(bottom > 3, "{w}x{h}: dasar {bottom}");
        a.on_mouse(wheel(x, y, true));
        render(&mut a, w, h);
        assert_eq!(off(&a, ListId::Home), bottom, "{w}x{h}: dibatasi di dasar");
        assert_eq!(a.b(BrowseId::Home).selected, sel);
        assert!(
            a.hits.row_rect(ListId::Home, sel).is_none(),
            "{w}x{h}: kartu terpilih keluar layar"
        );
        // daerah klik tetap di dalam badan halaman
        let c = quranify::tui::layout::chrome(w, h);
        for r in &a.hits.regions {
            if matches!(
                r.hit,
                quranify::tui::mouse::Hit::Row {
                    list: ListId::Home,
                    ..
                }
            ) {
                assert!(
                    r.rect.y >= c.top_h && r.rect.bottom() <= c.top_h + c.body_h(h),
                    "{w}x{h}: {r:?}"
                );
            }
        }
        // ke atas sampai puncak, dibatasi
        for _ in 0..200 {
            a.on_mouse(wheel(x, y, false));
        }
        render(&mut a, w, h);
        assert_eq!(off(&a, ListId::Home), 0);
        // tombol pertama membawa seleksi kembali ke layar
        for _ in 0..200 {
            a.on_mouse(wheel(x, y, true));
        }
        render(&mut a, w, h);
        key(&mut a, KeyCode::Right);
        render(&mut a, w, h);
        let s2 = a.b(BrowseId::Home).selected;
        assert_ne!(s2, sel);
        let r = a.hits.row_rect(ListId::Home, s2).expect("seleksi kembali tampak");
        assert!(r.height >= 1);
        // navigasi di dalam tampilan tidak memaku ke bawah: kembali ke atas lalu turun satu baris
        key(&mut a, KeyCode::Home);
        render(&mut a, w, h);
        assert_eq!(off(&a, ListId::Home), 0, "{w}x{h}");
        key(&mut a, KeyCode::Down);
        render(&mut a, w, h);
        if a.hits
            .row_rect(ListId::Home, a.b(BrowseId::Home).selected)
            .is_some_and(|r| r.bottom() < c.top_h + c.body_h(h))
        {
            assert_eq!(
                off(&a, ListId::Home),
                0,
                "{w}x{h}: kartu masih tampak → viewport tetap"
            );
        }
        // posisi diingat antarbagian
        a.on_mouse(wheel(x, y, true));
        render(&mut a, w, h);
        let o = off(&a, ListId::Home);
        a.set_tab(Tab::Surah);
        render(&mut a, w, h);
        a.set_tab(Tab::Home);
        render(&mut a, w, h);
        assert_eq!(off(&a, ListId::Home), o, "{w}x{h}: posisi diingat");
    }
}

fn row_text_at(a: &mut quranify::tui::app::App, w: u16, h: u16) -> String {
    let (buf, _) = render(a, w, h);
    let c = quranify::tui::layout::chrome(w, h);
    (c.top_h..c.top_h + 3)
        .map(|y| row_text(&buf, y))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn wheel_targets_list_under_cursor_and_keeps_position_per_list() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    load_player(&mut a);
    a.set_tab(Tab::Reciter);
    render(&mut a, 140, 42);
    let r = a.hits.row_rect(ListId::RecList, 0).unwrap();
    for _ in 0..4 {
        a.on_mouse(wheel(r.x + 2, r.y, true));
    }
    render(&mut a, 140, 42);
    let rec = off(&a, ListId::RecList);
    assert!(rec > 0, "daftar reciter tergulir");
    assert_eq!(a.b(BrowseId::RecList).selected, 0);
    // panel detail (tidak fokus) di bawah penunjuk yang digulir, bukan panel fokus
    let d = a.hits.row_rect(ListId::RecDetail, 0).expect("detail reciter");
    let before_detail = off(&a, ListId::RecDetail);
    for _ in 0..2 {
        a.on_mouse(wheel(d.x + 2, d.y, true));
    }
    render(&mut a, 140, 42);
    assert!(off(&a, ListId::RecDetail) > before_detail, "detail tergulir");
    assert_eq!(off(&a, ListId::RecList), rec, "daftar fokus tidak ikut");
    // posisi per daftar bertahan saat pindah bagian
    a.set_tab(Tab::Surah);
    render(&mut a, 140, 42);
    a.set_tab(Tab::Reciter);
    render(&mut a, 140, 42);
    assert_eq!(off(&a, ListId::RecList), rec);

    // roda di atas bilah pemutar: tidak ada efek (tidak ada perilaku volume roda)
    let views = a.hits.views.clone();
    let vol = a.player.as_mut().map(|p| p.engine.status().volume);
    let sel = a.b(BrowseId::RecList).selected;
    let mut tried = 0;
    let bar_hit = |h: &HitKind| {
        matches!(
            h,
            HitKind::Ctrl(_) | HitKind::Progress { .. } | HitKind::Volume { .. }
        )
    };
    let ys: Vec<(u16, u16)> = (0..42u16)
        .flat_map(|y| (0..140u16).map(move |x| (x, y)))
        .filter(|(x, y)| a.hits.at(*x, *y).is_some_and(|k| bar_hit(&k)))
        .collect();
    for (x, y) in ys.iter().step_by(7) {
        a.on_mouse(wheel(*x, *y, true));
        a.on_mouse(wheel(*x, *y, false));
        a.on_mouse(wheel(*x, *y, true));
        tried += 1;
    }
    assert!(tried >= 5, "tombol bilah: {tried}");
    assert_eq!(a.hits.views, views);
    assert_eq!(a.player.as_mut().map(|p| p.engine.status().volume), vol);
    assert_eq!(a.b(BrowseId::RecList).selected, sel);
}

#[test]
fn wheel_scrolls_palette_settings_and_drawer() {
    let dir = tempfile::tempdir().unwrap();
    // Setelan di layar pendek
    let mut a = app(dir.path());
    a.set_tab(Tab::Settings);
    render(&mut a, 80, 16);
    let (x, y) = at(&a, |k| {
        matches!(
            k,
            HitKind::Area(ListId::Settings)
                | HitKind::Row {
                    list: ListId::Settings,
                    ..
                }
        )
    });
    a.on_mouse(wheel(x, y, true));
    render(&mut a, 80, 16);
    assert_eq!(off(&a, ListId::Settings), 3);
    assert_eq!(a.settings_sel, 0);

    // Palet: daftar panjang tanpa kueri
    ctrl(&mut a, 'p');
    render(&mut a, 100, 30);
    let (x, y) = at(&a, |k| {
        matches!(
            k,
            HitKind::Row {
                list: ListId::Palette,
                ..
            }
        )
    });
    a.on_mouse(wheel(x, y, true));
    render(&mut a, 100, 30);
    assert_eq!(off(&a, ListId::Palette), 3);
    assert_eq!(a.palette.selected, 0);
    assert_eq!(a.overlay, Overlay::Palette, "roda tidak menutup palet");
    key(&mut a, KeyCode::Esc);

    // Laci antrean dengan antrean panjang
    let mut a = app(dir.path());
    let rec = quranify::quranify::catalog().reciter(92).unwrap();
    let res = quranify::quranify::resolve_reciter_offline(rec, None, None, quranify::quranify::catalog());
    a.load_playlist(res.tracks, 0);
    a.overlay = Overlay::Drawer;
    render(&mut a, 140, 42);
    let (x, y) = at(&a, |k| {
        matches!(
            k,
            HitKind::Row {
                list: ListId::Drawer,
                ..
            }
        )
    });
    let sel = a.play_sel;
    a.on_mouse(wheel(x, y, true));
    a.on_mouse(wheel(x, y, true));
    render(&mut a, 140, 42);
    assert_eq!(off(&a, ListId::Drawer), 6);
    assert_eq!(a.play_sel, sel);
    assert_eq!(a.overlay, Overlay::Drawer);
}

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
    assert_eq!(a.b(BrowseId::SurList).selected, 0, "roda tidak memindah seleksi");
    render(&mut a, 140, 42);
    assert_eq!(off(&a, ListId::SurList), 9, "3 takik × 3 baris");
    a.on_mouse(wheel(r.x + 2, r.y, false));
    render(&mut a, 140, 42);
    assert_eq!(off(&a, ListId::SurList), 6);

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

#[test]
fn surah_actions_follow_selection_and_reading_keeps_its_place() {
    use quranify::tui::qf::RowAction;

    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    a.show_surah(1);
    key(&mut a, KeyCode::Down);
    let selected = a.b(BrowseId::SurDetail).selected;
    let RowAction::PlayReciterSurah(id, 1) = a.b(BrowseId::SurDetail).current_action() else {
        panic!("expected a reciter for Al-Fatihah");
    };
    for (w, h) in [(40, 12), (64, 24), (140, 42)] {
        render(&mut a, w, h);
        for action in [Act::ReadSurah, Act::QueueSelectedQari, Act::PlaySelectedQari] {
            assert!(
                find(&a, |k| *k == HitKind::Action(action)).is_some(),
                "{w}x{h}: {action:?}"
            );
        }
    }
    let (x, y) = at(&a, |k| *k == HitKind::Action(Act::QueueSelectedQari));
    a.on_mouse(click(x, y));
    assert_eq!(a.queue_len(), 1);
    assert_eq!(a.current_track().unwrap().reciter_id, id);
    assert!(a.library.recent.is_empty());
    key(&mut a, KeyCode::Down);
    key(&mut a, KeyCode::Char('a'));
    assert_eq!(a.queue_len(), 2);
    assert_eq!(a.current_track().unwrap().reciter_id, id);
    assert_ne!(a.player.as_ref().unwrap().playlist.tracks[1].reciter_id, id);
    key(&mut a, KeyCode::Up);
    a.set_verses(1, fatihah_verses());
    render(&mut a, 64, 24);
    let (x, y) = at(&a, |k| *k == HitKind::Action(Act::ReadSurah));
    a.on_mouse(click(x, y));
    assert_eq!(a.tab, Tab::Reading);
    key(&mut a, KeyCode::Char(']'));
    assert!(!a.text.follow);
    assert_eq!(a.text.cursor, Some(1));
    key(&mut a, KeyCode::Esc);
    assert_eq!(a.tab, Tab::Surah);
    assert_eq!(a.b(BrowseId::SurDetail).selected, selected);
    assert_eq!(a.queue_len(), 2);
}

#[test]
fn home_read_and_listen_shortcuts_match_their_cards() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    for (w, h) in [(40, 12), (64, 24), (140, 42)] {
        for (action, shortcut, tab) in [
            (Act::ReadSurah, 't', Tab::Reading),
            (Act::ListenSurah, 'd', Tab::Surah),
        ] {
            a.set_tab(Tab::Home);
            render(&mut a, w, h);
            let (x, y) = at(&a, |hit| *hit == HitKind::Action(action));
            a.on_mouse(click(x, y));
            assert_eq!(a.tab, tab);
            a.set_tab(Tab::Home);
            key(&mut a, KeyCode::Char(shortcut));
            assert_eq!(a.tab, tab);
            if tab == Tab::Surah {
                assert_eq!(a.cur_focus(), Focus::Detail);
                let text = screen(&mut a, w, h);
                assert!(text.contains("Qari pilihan"));
            }
        }
    }
}
