//! Profil warna (256/16/NO_COLOR) dan ikon ASCII. Berkas terpisah = proses terpisah,
//! karena profil adalah status global.

mod common;

use common::*;
use quranify::tui::app::{Overlay, Tab};
use quranify::tui::theme::{self, Profile};
use ratatui::style::{Color, Modifier};

fn colors(buf: &ratatui::buffer::Buffer) -> Vec<(Color, Color, Modifier)> {
    buf.content.iter().map(|c| (c.fg, c.bg, c.modifier)).collect()
}

#[test]
fn fallback_profiles_and_ascii_icons() {
    let dir = tempfile::tempdir().unwrap();
    let scenes: [fn(&mut quranify::tui::app::App); 4] = [
        |_| {},
        |a| a.set_tab(Tab::Reciter),
        |a| a.set_tab(Tab::NowPlaying),
        |a| a.overlay = Overlay::Drawer,
    ];

    // TrueColor (bawaan): ada warna RGB "Malam Madinah"
    let mut a = app(dir.path());
    load_player(&mut a);
    let (buf, _) = render(&mut a, 120, 32);
    assert!(colors(&buf).iter().any(|(f, _, _)| matches!(f, Color::Rgb(..))));

    // 256 warna: hanya indeks, tanpa RGB
    theme::set_profile(Profile::Ansi256);
    for s in scenes {
        let mut a = app(dir.path());
        load_player(&mut a);
        s(&mut a);
        let (buf, _) = render(&mut a, 120, 32);
        for (f, b, _) in colors(&buf) {
            assert!(
                !matches!(f, Color::Rgb(..)) && !matches!(b, Color::Rgb(..)),
                "{f:?} {b:?}"
            );
        }
    }

    // 16 warna: tanpa latar berwarna, pilihan memakai reverse
    theme::set_profile(Profile::Ansi16);
    let mut a = app(dir.path());
    a.set_tab(Tab::Reciter);
    let (buf, _) = render(&mut a, 120, 32);
    for (f, b, _) in colors(&buf) {
        assert!(!matches!(f, Color::Rgb(..) | Color::Indexed(_)), "{f:?}");
        assert!(
            matches!(b, Color::Reset | Color::Green),
            "latar {b:?} (hanya chip aktif)"
        );
    }
    assert!(colors(&buf)
        .iter()
        .any(|(_, _, m)| m.contains(Modifier::REVERSED)));

    // NO_COLOR (Mono): tanpa warna sama sekali, tetap bisa dibaca
    theme::set_profile(Profile::Mono);
    for s in scenes {
        let mut a = app(dir.path());
        load_player(&mut a);
        s(&mut a);
        let (buf, _) = render(&mut a, 120, 32);
        assert_no_overflow(&buf, 120, 32, "mono");
        for (f, b, _) in colors(&buf) {
            assert_eq!((f, b), (Color::Reset, Color::Reset));
        }
    }
    // bilah pemutar Mono: pil bertanda kurung, aktif = reverse
    let mut a = app(dir.path());
    load_player(&mut a);
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("[‹‹]") && s.contains("[≡ 1/3]"), "{s}");

    // ikon ASCII
    theme::set_ascii(true);
    let mut a = app(dir.path());
    load_player(&mut a);
    let s = screen(&mut a, 120, 32);
    for c in ['▶', '☾', '⏭', '⏮', '♪', '❚', '‹', '›', '☁', '≈', '−', '▄', '◌'] {
        assert!(!s.contains(c), "{c} pada mode ASCII: {s}");
    }
    theme::set_ascii(false);
    theme::set_profile(Profile::TrueColor);
}
