//! Smoke test TUI dengan ratatui TestBackend (tanpa jaringan, tanpa audio).

use quranify::paths::Settings;
use quranify::quranify::{catalog, resolve_reciter_offline};
use quranify::rtl::RtlOverrides;
use quranify::textcache::Verse;
use quranify::tui::app::{App, Tab};
use quranify::tui::qf::View;
use quranify::tui::ui::draw;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::Terminal;

const FATIHAH: [&str; 7] = [
    "بِسْمِ اللَّهِ الرَّحْمَٰنِ الرَّحِيمِ",
    "الْحَمْدُ لِلَّهِ رَبِّ الْعَالَمِينَ",
    "الرَّحْمَٰنِ الرَّحِيمِ",
    "مَالِكِ يَوْمِ الدِّينِ",
    "إِيَّاكَ نَعْبُدُ وَإِيَّاكَ نَسْتَعِينُ",
    "اهْدِنَا الصِّرَاطَ الْمُسْتَقِيمَ",
    "صِرَاطَ الَّذِينَ أَنْعَمْتَ عَلَيْهِمْ غَيْرِ الْمَغْضُوبِ عَلَيْهِمْ وَلَا الضَّالِّينَ",
];

fn app(dir: &std::path::Path) -> App {
    let settings = Settings {
        out_dir: dir.join("out").to_string_lossy().into_owned(),
        ..Settings::default()
    };
    App::new(settings, RtlOverrides::default(), dir.join("library.json"), None)
}

fn screen(app: &mut App) -> String {
    let mut term = Terminal::new(TestBackend::new(140, 42)).unwrap();
    term.draw(|f| draw(f, app)).unwrap();
    let buf = term.backend().buffer().clone();
    let mut out = String::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            out.push_str(buf[(x, y)].symbol());
        }
        out.push('\n');
    }
    out
}

fn key(app: &mut App, c: KeyCode) {
    app.on_key(KeyEvent::new(c, KeyModifiers::NONE));
}

fn fatihah_verses() -> Vec<Verse> {
    FATIHAH
        .iter()
        .enumerate()
        .map(|(i, a)| Verse {
            surah: 1,
            ayah: i as u32 + 1,
            arabic: a.to_string(),
            id: format!("Terjemahan ayat {}", i + 1),
            en: String::new(),
        })
        .collect()
}

#[test]
fn home_reciter_and_player_render() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    assert_eq!(a.tab, Tab::Quranify);
    assert_eq!(a.browse.view, View::Home);
    let s = screen(&mut a);
    assert!(s.contains("Beranda"), "{s}");
    assert!(s.contains("Reciter teratas"));
    assert!(s.contains("Tidak ada tilawah"));

    // Reciter → Yasser
    key(&mut a, KeyCode::Char('R'));
    assert_eq!(a.browse.view, View::Reciters);
    assert_eq!(a.browse.track_rows(), 89);
    key(&mut a, KeyCode::Char('/'));
    for c in "yasser".chars() {
        key(&mut a, KeyCode::Char(c));
    }
    key(&mut a, KeyCode::Enter);
    assert!(a.browse.track_rows() >= 1 && a.browse.track_rows() < 89);
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.browse.view, View::Reciter(92));
    let s = screen(&mut a);
    assert!(s.contains("Yasser"));
    assert!(s.contains("Al-Fatihah") || s.contains("Al-Faatiha") || s.contains("Fatiha"));

    // favorit tersimpan (metadata saja)
    key(&mut a, KeyCode::Char('f'));
    let raw = std::fs::read_to_string(dir.path().join("library.json")).unwrap();
    assert!(raw.contains("\"reciter\"") && !raw.contains("http"));

    // Esc kembali
    key(&mut a, KeyCode::Esc);
    assert_eq!(a.browse.view, View::Reciters);

    // Pemutar dengan Al-Fatihah (tanpa memutar audio)
    let rec = catalog().reciter(92).unwrap();
    let res = resolve_reciter_offline(rec, Some(&[1]), None, catalog());
    assert!(res.ok());
    a.load_playlist(res.tracks, 0);
    a.set_verses(1, fatihah_verses());
    key(&mut a, KeyCode::F(4));
    assert_eq!(a.tab, Tab::Player);
    let s = screen(&mut a);
    assert!(s.contains("Yasser"));
    assert!(s.contains("(١)") || s.contains("(۱)"), "{s}");
    assert!(s.contains("Terjemahan ayat 1"));
    // Bentuk presentasi Arab (shaping aktif)
    assert!(s.chars().any(|c| ('\u{FE70}'..='\u{FEFF}').contains(&c)));

    // Tab lain tetap bisa dirender
    for f in 1..=8 {
        key(&mut a, KeyCode::F(f));
        let _ = screen(&mut a);
    }
    key(&mut a, KeyCode::Char('q'));
    assert!(a.quit);
}

#[test]
fn surah_view_and_gated_story() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    key(&mut a, KeyCode::Char('S'));
    assert_eq!(a.browse.track_rows(), 114);
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.browse.view, View::Surah(1));
    assert!(a.browse.track_rows() >= 70);
    key(&mut a, KeyCode::Char('T'));
    assert_eq!(a.browse.view, View::Stories);
    // cerita berbayar → pesan gated
    let idx = a
        .browse
        .rows
        .iter()
        .position(|r| r.cells.iter().any(|c| c.contains("requires quranify")))
        .unwrap();
    a.browse.selected = idx;
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.message, "requires quranify login/premium");
    // tab bahasa Inggris
    key(&mut a, KeyCode::Char('H'));
    key(&mut a, KeyCode::Char('L'));
    let s = screen(&mut a);
    assert!(s.contains("Home") && s.contains("Top reciters"), "{s}");
}
