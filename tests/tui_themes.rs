//! Theme system: Ctrl+T (cycle + save), the Settings › Theme picker (preview,
//! Esc cancels, Enter saves), the palette, and rendering every theme in every color profile.
//! A separate file = a separate process, because the active theme is global state;
//! one #[test] so the order of steps is deterministic.

mod common;

use common::*;
use quranify::paths::Settings;
use quranify::tui::app::{Overlay, Tab, SETTING_KEYS};
use quranify::tui::theme::{self, Profile, Tok};
use quranify::tui::theme_file::{self, Catalog};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::style::Color;

const IDS: [&str; 6] = [
    "madinah-night",
    "dawn",
    "charcoal",
    "mushaf",
    "high-contrast",
    "night-sea",
];

fn saved(dir: &std::path::Path) -> Settings {
    Settings::load_from(&dir.join("settings.toml"))
}

fn bg_at(a: &mut quranify::tui::app::App) -> Color {
    let (buf, _) = render(a, 120, 32);
    buf[(60u16, 16u16)].bg
}

#[test]
fn themes_cycle_persist_picker_and_render() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    assert_eq!(
        a.theme_id, "madinah-night",
        "App::new does not change the global theme"
    );
    assert_eq!(a.themes.themes.len(), 6);

    // --- Ctrl+T: cycle through every theme, each step is saved ---
    let mm_bg = bg_at(&mut a);
    for want in IDS.iter().skip(1).chain(IDS.iter().take(1)) {
        ctrl(&mut a, 't');
        assert_eq!(a.theme_id, *want);
        assert_eq!(theme::current().id, *want);
        assert_eq!(saved(dir.path()).theme, *want, "saved immediately");
        let s = screen(&mut a, 120, 32);
        assert!(s.contains("Theme:"), "theme flash: {s}");
    }
    ctrl(&mut a, 't');
    assert_eq!(a.theme_id, "dawn");
    assert_ne!(bg_at(&mut a), mm_bg, "colors really change");
    // Ctrl+Shift+T goes back
    a.on_key(KeyEvent::new(
        KeyCode::Char('T'),
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    ));
    assert_eq!(a.theme_id, "madinah-night");

    // --- plain `t` still belongs to the Read screen ---
    load_player(&mut a);
    a.set_tab(Tab::NowPlaying);
    let before = (a.text.show_arabic, a.text.show_id, a.text.show_en);
    key(&mut a, KeyCode::Char('t'));
    assert_ne!((a.text.show_arabic, a.text.show_id, a.text.show_en), before);
    assert_eq!(a.theme_id, "madinah-night", "`t` does not change the theme");
    let shown = (a.text.show_arabic, a.text.show_id, a.text.show_en);
    ctrl(&mut a, 't');
    assert_eq!(a.theme_id, "dawn");
    assert_eq!(
        (a.text.show_arabic, a.text.show_id, a.text.show_en),
        shown,
        "Ctrl+T is handled first"
    );
    ctrl(&mut a, 't');
    ctrl(&mut a, 't');
    ctrl(&mut a, 't');
    ctrl(&mut a, 't');
    ctrl(&mut a, 't');
    assert_eq!(a.theme_id, "madinah-night");

    // --- Settings › Theme: live preview, Esc restores ---
    a.set_tab(Tab::Settings);
    a.settings_sel = SETTING_KEYS.iter().position(|k| *k == "theme").unwrap();
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("Theme") && s.contains("Madinah Night"), "{s}");
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.overlay, Overlay::ThemePicker);
    let (buf, _) = render(&mut a, 120, 32);
    assert_no_overflow(&buf, 120, 32, "theme picker");
    let s = screen(&mut a, 120, 32);
    for name in [
        "Madinah Night",
        "Dawn",
        "Charcoal",
        "Mushaf",
        "High Contrast",
        "Night Sea",
    ] {
        assert!(s.contains(name), "{name}: {s}");
    }
    key(&mut a, KeyCode::Down);
    key(&mut a, KeyCode::Down);
    assert_eq!(theme::current().id, "charcoal", "live preview");
    assert_eq!(saved(dir.path()).theme, "madinah-night", "preview is not saved");
    key(&mut a, KeyCode::Esc);
    assert_eq!(a.overlay, Overlay::None);
    assert_eq!(theme::current().id, "madinah-night", "Esc restores");

    // Enter saves
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.overlay, Overlay::ThemePicker);
    key(&mut a, KeyCode::Up);
    assert_eq!(theme::current().id, "night-sea");
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.overlay, Overlay::None);
    assert_eq!(saved(dir.path()).theme, "night-sea");

    // click outside = cancel; click a row = preview, second click = save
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

    // --- follow terminal: an option, off by default ---
    assert!(!saved(dir.path()).theme_auto);
    a.settings_sel = SETTING_KEYS.iter().position(|k| *k == "theme_auto").unwrap();
    key(&mut a, KeyCode::Enter);
    assert!(saved(dir.path()).theme_auto);
    key(&mut a, KeyCode::Enter);
    assert!(!saved(dir.path()).theme_auto);
    // picking a theme manually turns "follow terminal" off
    key(&mut a, KeyCode::Enter);
    assert!(saved(dir.path()).theme_auto);
    ctrl(&mut a, 't');
    assert!(!saved(dir.path()).theme_auto, "a manual choice wins");
    ctrl(&mut a, 'T');
    assert_eq!(a.theme_id, "mushaf");

    // --- palette: commands and one item per theme ---
    ctrl(&mut a, 'p');
    typ(&mut a, ">contrast");
    let s = screen(&mut a, 120, 32);
    assert!(s.contains("High Contrast"), "{s}");
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.theme_id, "high-contrast");
    assert_eq!(saved(dir.path()).theme, "high-contrast");
    ctrl(&mut a, 'p');
    typ(&mut a, ">next theme");
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.theme_id, "night-sea");

    // --- the saved settings.toml is used on the next start ---
    let r = theme_file::resolve(None, None, &saved(dir.path()), None, &Catalog::builtin_only());
    assert_eq!(r.theme.id, "night-sea");
    let r = theme_file::resolve(
        None,
        Some("dawn"),
        &saved(dir.path()),
        None,
        &Catalog::builtin_only(),
    );
    assert_eq!(r.theme.id, "dawn", "env overrides settings");

    // --- custom theme from the themes/ folder next to settings.toml (legacy `extends` id) ---
    std::fs::create_dir_all(dir.path().join("themes")).unwrap();
    std::fs::write(
        dir.path().join("themes/dusk.toml"),
        "[meta]\nname = \"Dusk\"\nextends = \"fajar\"\n[colors]\naccent = \"#b05a2a\"\ngold = \"not-a-color\"\n",
    )
    .unwrap();
    ctrl(&mut a, 'p');
    typ(&mut a, ">reload");
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.themes.themes.len(), 7);
    assert!(a.choose_theme("dusk"));
    let cur = theme::current();
    assert_eq!(cur.get(Tok::Acc).rgb, 0xb05a2a);
    assert_eq!(
        cur.get(Tok::Gold),
        theme::builtin("dawn").unwrap().get(Tok::Gold),
        "bad color → base"
    );
    assert_eq!(saved(dir.path()).theme, "dusk");

    // --- every theme × every profile: no overflow, NO_COLOR stays plain ---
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
