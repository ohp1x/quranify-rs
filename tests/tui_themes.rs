//! Sistem tema: Ctrl+T (siklus + simpan), pemilih Setelan › Tema (pratinjau,
//! Esc batal, Enter simpan), palet, dan render semua tema di semua profil warna.
//! Berkas terpisah = proses terpisah, karena tema aktif adalah status global;
//! satu #[test] agar urutan langkah deterministik.

mod common;

use common::*;
use quranify::paths::Settings;
use quranify::tui::app::{Overlay, Tab, SETTING_KEYS};
use quranify::tui::theme::{self, Profile, Tok};
use quranify::tui::theme_file::{self, Catalog};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::style::Color;

const IDS: [&str; 6] = [
    "malam-madinah",
    "fajar",
    "arang",
    "mushaf",
    "kontras",
    "laut-malam",
];

fn saved(dir: &std::path::Path) -> Settings {
    Settings::load_from(&dir.join("settings.json"))
}

fn bg_at(a: &mut quranify::tui::app::App) -> Color {
    let (buf, _) = render(a, 120, 32);
    buf[(60u16, 16u16)].bg
}

#[test]
fn themes_cycle_persist_picker_and_render() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    assert_eq!(a.theme_id, "malam-madinah", "App::new tidak mengubah tema global");
    assert_eq!(a.themes.themes.len(), 6);

    // --- Ctrl+T: siklus semua tema, tiap langkah tersimpan ---
    let mm_bg = bg_at(&mut a);
    for want in IDS.iter().skip(1).chain(IDS.iter().take(1)) {
        ctrl(&mut a, 't');
        assert_eq!(a.theme_id, *want);
        assert_eq!(theme::current().id, *want);
        assert_eq!(saved(dir.path()).theme, *want, "langsung disimpan");
        let s = screen(&mut a, 120, 32);
        assert!(s.contains("Tema:"), "flash tema: {s}");
    }
    ctrl(&mut a, 't');
    assert_eq!(a.theme_id, "fajar");
    assert_ne!(bg_at(&mut a), mm_bg, "warna benar-benar berubah");
    // Ctrl+Shift+T mundur
    a.on_key(KeyEvent::new(
        KeyCode::Char('T'),
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    ));
    assert_eq!(a.theme_id, "malam-madinah");

    // --- `t` biasa tetap milik layar Baca ---
    load_player(&mut a);
    a.set_tab(Tab::NowPlaying);
    let before = (a.text.show_arabic, a.text.show_id, a.text.show_en);
    key(&mut a, KeyCode::Char('t'));
    assert_ne!((a.text.show_arabic, a.text.show_id, a.text.show_en), before);
    assert_eq!(a.theme_id, "malam-madinah", "`t` tidak mengganti tema");
    let shown = (a.text.show_arabic, a.text.show_id, a.text.show_en);
    ctrl(&mut a, 't');
    assert_eq!(a.theme_id, "fajar");
    assert_eq!(
        (a.text.show_arabic, a.text.show_id, a.text.show_en),
        shown,
        "Ctrl+T ditangkap lebih dulu"
    );
    ctrl(&mut a, 't');
    ctrl(&mut a, 't');
    ctrl(&mut a, 't');
    ctrl(&mut a, 't');
    ctrl(&mut a, 't');
    assert_eq!(a.theme_id, "malam-madinah");

    // --- Setelan › Tema: pratinjau langsung, Esc mengembalikan ---
    a.set_tab(Tab::Settings);
    a.settings_sel = SETTING_KEYS.iter().position(|k| *k == "theme").unwrap();
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("Tema") && s.contains("Malam Madinah"), "{s}");
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.overlay, Overlay::ThemePicker);
    let (buf, _) = render(&mut a, 120, 32);
    assert_no_overflow(&buf, 120, 32, "pemilih tema");
    let s = screen(&mut a, 120, 32);
    for name in [
        "Malam Madinah",
        "Fajar",
        "Arang",
        "Mushaf",
        "Kontras Tinggi",
        "Laut Malam",
    ] {
        assert!(s.contains(name), "{name}: {s}");
    }
    key(&mut a, KeyCode::Down);
    key(&mut a, KeyCode::Down);
    assert_eq!(theme::current().id, "arang", "pratinjau langsung");
    assert_eq!(
        saved(dir.path()).theme,
        "malam-madinah",
        "pratinjau tidak disimpan"
    );
    key(&mut a, KeyCode::Esc);
    assert_eq!(a.overlay, Overlay::None);
    assert_eq!(theme::current().id, "malam-madinah", "Esc mengembalikan");

    // Enter menyimpan
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.overlay, Overlay::ThemePicker);
    key(&mut a, KeyCode::Up);
    assert_eq!(theme::current().id, "laut-malam");
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.overlay, Overlay::None);
    assert_eq!(saved(dir.path()).theme, "laut-malam");

    // klik di luar = batal; klik baris = pratinjau, klik kedua = simpan
    key(&mut a, KeyCode::Enter);
    let (x, y) = at(&a, |h| {
        matches!(
            h,
            quranify::tui::mouse::HitKind::Row {
                list: quranify::tui::mouse::ListId::Themes,
                index: 3
            }
        )
    });
    a.on_mouse(click(x, y));
    a.on_mouse(up(x, y));
    assert_eq!(theme::current().id, "mushaf");
    assert_eq!(a.overlay, Overlay::ThemePicker);
    a.on_mouse(click(x, y));
    a.on_mouse(up(x, y));
    assert_eq!(a.overlay, Overlay::None);
    assert_eq!(saved(dir.path()).theme, "mushaf");

    // --- ikuti terminal: opsi, bawaan mati ---
    assert!(!saved(dir.path()).theme_auto);
    a.settings_sel = SETTING_KEYS.iter().position(|k| *k == "theme_auto").unwrap();
    key(&mut a, KeyCode::Enter);
    assert!(saved(dir.path()).theme_auto);
    key(&mut a, KeyCode::Enter);
    assert!(!saved(dir.path()).theme_auto);
    // memilih tema secara manual mematikan "ikuti terminal"
    key(&mut a, KeyCode::Enter);
    assert!(saved(dir.path()).theme_auto);
    ctrl(&mut a, 't');
    assert!(!saved(dir.path()).theme_auto, "pilihan manual menang");
    ctrl(&mut a, 'T');
    assert_eq!(a.theme_id, "mushaf");

    // --- palet: perintah dan item per tema ---
    ctrl(&mut a, 'p');
    typ(&mut a, ">kontras");
    let s = screen(&mut a, 120, 32);
    assert!(s.contains("Kontras Tinggi"), "{s}");
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.theme_id, "kontras");
    assert_eq!(saved(dir.path()).theme, "kontras");
    ctrl(&mut a, 'p');
    typ(&mut a, ">tema berikut");
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.theme_id, "laut-malam");

    // --- settings.json yang tersimpan dipakai saat start berikutnya ---
    let r = theme_file::resolve(None, None, &saved(dir.path()), None, &Catalog::builtin_only());
    assert_eq!(r.theme.id, "laut-malam");
    let r = theme_file::resolve(
        None,
        Some("fajar"),
        &saved(dir.path()),
        None,
        &Catalog::builtin_only(),
    );
    assert_eq!(r.theme.id, "fajar", "env menimpa settings");

    // --- tema kustom dari folder themes/ di samping settings.json ---
    std::fs::create_dir_all(dir.path().join("themes")).unwrap();
    std::fs::write(
        dir.path().join("themes/senja.toml"),
        "[meta]\nname = \"Senja\"\nextends = \"fajar\"\n[colors]\naccent = \"#b05a2a\"\ngold = \"bukan-warna\"\n",
    )
    .unwrap();
    ctrl(&mut a, 'p');
    typ(&mut a, ">muat ulang");
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.themes.themes.len(), 7);
    assert!(a.choose_theme("senja"));
    let cur = theme::current();
    assert_eq!(cur.get(Tok::Acc).rgb, 0xb05a2a);
    assert_eq!(
        cur.get(Tok::Gold),
        theme::builtin("fajar").unwrap().get(Tok::Gold),
        "warna buruk → dasar"
    );
    assert_eq!(saved(dir.path()).theme, "senja");

    // --- semua tema × semua profil: tanpa luapan, NO_COLOR tetap polos ---
    for prof in [
        Profile::TrueColor,
        Profile::Ansi256,
        Profile::Ansi16,
        Profile::Mono,
    ] {
        theme::set_profile(prof);
        for id in IDS {
            a.use_theme(theme::builtin(id).unwrap().clone());
            for (tab, w, h) in [
                (Tab::Home, 120, 32),
                (Tab::NowPlaying, 100, 30),
                (Tab::Settings, 60, 24),
            ] {
                a.overlay = Overlay::None;
                a.set_tab(tab);
                let (buf, _) = render(&mut a, w, h);
                assert_no_overflow(&buf, w, h, &format!("{id} {prof:?} {tab:?}"));
                for c in buf.content.iter() {
                    match prof {
                        Profile::Ansi256 => {
                            assert!(!matches!(c.fg, Color::Rgb(..)) && !matches!(c.bg, Color::Rgb(..)))
                        }
                        Profile::Ansi16 => assert!(
                            !matches!(c.fg, Color::Rgb(..) | Color::Indexed(_))
                                && !matches!(c.bg, Color::Rgb(..) | Color::Indexed(_)),
                            "{id}: {:?}/{:?}",
                            c.fg,
                            c.bg
                        ),
                        Profile::Mono => assert!(c.fg == Color::Reset && c.bg == Color::Reset, "{id}"),
                        Profile::TrueColor => {}
                    }
                }
            }
            a.set_tab(Tab::Home);
            assert_bar_hover_not_underlined(&mut a, 120, 32, &format!("hover {id} {prof:?}"));
            a.open_theme_picker();
            let (buf, _) = render(&mut a, 80, 24);
            assert_no_overflow(&buf, 80, 24, &format!("picker {id} {prof:?}"));
            a.picker_cancel();
        }
    }
    theme::set_profile(Profile::TrueColor);
}
