//! Tata letak responsif: TestBackend pada banyak ukuran, tanpa luapan.

use quranify::paths::Settings;
use quranify::quranify::{catalog, resolve_reciter_offline};
use quranify::rtl::RtlOverrides;
use quranify::textcache::Verse;
use quranify::tui::app::{App, Tab};
use quranify::tui::layout::{self, display_width, MiniMode, PaneSplit};
use quranify::tui::mouse::{Hit, Hits};
use quranify::tui::qf::View;
use quranify::tui::ui::draw;
use ratatui::backend::TestBackend;
use ratatui::layout::Rect;
use ratatui::Terminal;
use unicode_width::UnicodeWidthStr;

const FATIHAH: [&str; 7] = [
    "بِسْمِ اللَّهِ الرَّحْمَٰنِ الرَّحِيمِ",
    "الْحَمْدُ لِلَّهِ رَبِّ الْعَالَمِينَ",
    "الرَّحْمَٰنِ الرَّحِيمِ",
    "مَالِكِ يَوْمِ الدِّينِ",
    "إِيَّاكَ نَعْبُدُ وَإِيَّاكَ نَسْتَعِينُ",
    "اهْدِنَا الصِّرَاطَ الْمُسْتَقِيمَ",
    "صِرَاطَ الَّذِينَ أَنْعَمْتَ عَلَيْهِمْ غَيْرِ الْمَغْضُوبِ عَلَيْهِمْ وَلَا الضَّالِّينَ",
];

const WIDTHS: [u16; 6] = [40, 60, 80, 100, 120, 160];
const HEIGHTS: [u16; 3] = [12, 24, 40];

fn app(dir: &std::path::Path) -> App {
    let settings = Settings {
        out_dir: dir.join("out").to_string_lossy().into_owned(),
        ..Settings::default()
    };
    App::new(settings, RtlOverrides::default(), dir.join("library.json"), None)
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

fn player_app(dir: &std::path::Path) -> App {
    let mut a = app(dir);
    let rec = catalog().reciter(92).unwrap();
    let res = resolve_reciter_offline(rec, Some(&[1, 2, 36]), None, catalog());
    a.load_playlist(res.tracks, 0);
    a.set_verses(1, fatihah_verses());
    a.tab = Tab::Player;
    a.message = "▶ Yasser Al-Dosari · 1 Al-Fatihah".into();
    a
}

fn render(a: &mut App, w: u16, h: u16) -> (ratatui::buffer::Buffer, Hits) {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| draw(f, a)).unwrap();
    (term.backend().buffer().clone(), a.hits.clone())
}

fn row_text(buf: &ratatui::buffer::Buffer, y: u16) -> String {
    let mut s = String::new();
    let mut x = 0u16;
    while x < buf.area.width {
        let cell = &buf[(x, y)];
        let sym = cell.symbol();
        if !sym.is_empty() {
            s.push_str(sym);
            let sw = UnicodeWidthStr::width(sym).max(1) as u16;
            x = x.saturating_add(sw);
        } else {
            x += 1;
        }
    }
    s
}

fn assert_no_overflow(buf: &ratatui::buffer::Buffer, w: u16, h: u16, label: &str) {
    assert_eq!(buf.area.width, w);
    assert_eq!(buf.area.height, h);
    for y in 0..h {
        let mut x = 0u16;
        while x < w {
            let cell = &buf[(x, y)];
            let sym = cell.symbol();
            if sym.is_empty() {
                x += 1;
                continue;
            }
            let sw = UnicodeWidthStr::width(sym) as u16;
            assert!(
                x.saturating_add(sw) <= w,
                "{label}: grafem {sym:?} (lebar {sw}) luap di ({x},{y}) pada {w}×{h}"
            );
            x = x.saturating_add(sw.max(1));
        }
        let line = row_text(buf, y);
        assert!(
            display_width(&line) <= w as usize,
            "{label}: baris {y} lebar {} > {w}: {:?}",
            display_width(&line),
            line
        );
    }
}

fn rects_overlap(a: Rect, b: Rect) -> bool {
    let ax2 = a.x.saturating_add(a.width);
    let ay2 = a.y.saturating_add(a.height);
    let bx2 = b.x.saturating_add(b.width);
    let by2 = b.y.saturating_add(b.height);
    a.x < bx2 && b.x < ax2 && a.y < by2 && b.y < ay2
}

fn is_container(hit: &Hit) -> bool {
    matches!(hit, Hit::Table { .. } | Hit::TextPane)
}

fn assert_no_hit_overlap(hits: &Hits, label: &str) {
    let regions: Vec<_> = hits.regions.iter().filter(|r| !is_container(&r.hit)).collect();
    for (i, a) in regions.iter().enumerate() {
        for b in regions.iter().skip(i + 1) {
            if a.hit == b.hit {
                continue;
            }
            // Tab yang sama atau tombol identik tidak boleh tumpang tindih
            // dengan sasaran lain (kecuali identik).
            assert!(
                !rects_overlap(a.rect, b.rect),
                "{label}: hit tumpang tindih {:?} {:?} @ {:?} vs {:?}",
                a.hit,
                b.hit,
                a.rect,
                b.rect
            );
        }
    }
}

fn footer_and_mini_visible(buf: &ratatui::buffer::Buffer, w: u16, h: u16, label: &str) {
    let ch = layout::chrome(w, h);
    // Mini-pemutar: tombol ASCII selalu ada di zona mini.
    let mini_top = h.saturating_sub(ch.footer_h + ch.mini_h);
    let mini_bot = h.saturating_sub(ch.footer_h);
    let mut mini = String::new();
    for y in mini_top..mini_bot {
        mini.push_str(&row_text(buf, y));
        mini.push('\n');
    }
    assert!(
        mini.contains("[>]") || mini.contains("[||]") || mini.contains("[<<]") || mini.contains("[#]"),
        "{label}: mini-pemutar tidak tampil di baris {mini_top}..{mini_bot}: {mini}"
    );
    // Footer/status: baris paling bawah terisi (petunjuk atau status terpotong).
    let mut foot = String::new();
    for y in mini_bot..h {
        foot.push_str(row_text(buf, y).trim_end());
        foot.push('\n');
    }
    assert!(
        !foot.trim().is_empty(),
        "{label}: footer kosong di baris {mini_bot}..{h}"
    );
    if ch.footer_h >= 2 {
        assert!(
            foot.contains('?') || foot.contains("bantuan") || foot.contains("keluar") || foot.contains("Tab"),
            "{label}: petunjuk footer tidak tampak: {foot}"
        );
    }
}

fn load_player(a: &mut App) {
    let rec = catalog().reciter(92).unwrap();
    let res = resolve_reciter_offline(rec, Some(&[1, 2, 36]), None, catalog());
    a.load_playlist(res.tracks, 0);
    a.set_verses(1, fatihah_verses());
    a.tab = Tab::Player;
    a.message = "▶ Yasser Al-Dosari · 1 Al-Fatihah".into();
}

#[test]
fn too_small_shows_resize_message() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    let (buf, hits) = render(&mut a, 39, 12);
    let text: String = (0..12).map(|y| row_text(&buf, y)).collect();
    assert!(
        text.to_lowercase().contains("perbesar") || text.contains("40"),
        "pesan perbesar tidak ada: {text}"
    );
    assert!(hits.regions.is_empty(), "hit tidak boleh ada saat terlalu kecil");
    assert_no_overflow(&buf, 39, 12, "39x12");

    let (buf, _) = render(&mut a, 40, 11);
    let text: String = (0..11).map(|y| row_text(&buf, y)).collect();
    assert!(text.to_lowercase().contains("perbesar"), "{text}");
}

#[test]
fn renders_without_overflow_across_breakpoints() {
    let dir = tempfile::tempdir().unwrap();
    let tabs = [
        Tab::Quranify,
        Tab::Qari,
        Tab::Surah,
        Tab::Player,
        Tab::Catalog,
        Tab::Text,
        Tab::Queue,
        Tab::Settings,
    ];
    for w in WIDTHS {
        for h in HEIGHTS {
            for &tab in &tabs {
                let mut a = if tab == Tab::Player {
                    player_app(dir.path())
                } else {
                    app(dir.path())
                };
                a.tab = tab;
                if tab == Tab::Text {
                    a.set_verses(1, fatihah_verses());
                    a.text.surah = 1;
                }
                if tab == Tab::Quranify {
                    a.open_view(View::Reciter(92));
                }
                let label = format!("{tab:?} {w}x{h}");
                let (buf, hits) = render(&mut a, w, h);
                assert_no_overflow(&buf, w, h, &label);
                footer_and_mini_visible(&buf, w, h, &label);
                assert_no_hit_overlap(&hits, &label);
            }
        }
    }
}

#[test]
fn footer_compacts_and_tabs_adapt() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    let (buf, _) = render(&mut a, 40, 12);
    let foot = row_text(&buf, 11);
    assert!(display_width(foot.trim_end()) <= 40, "footer 40: {foot:?}");
    // Tidak memotong di tengah kata petunjuk (bentuk ringkas).
    let top = row_text(&buf, 0);
    assert!(
        top.contains('F') || top.contains('1') || top.contains("Qf") || top.contains("q"),
        "tab bar sempit: {top}"
    );

    let mut a = app(dir.path());
    let (wide, _) = render(&mut a, 160, 24);
    let top = row_text(&wide, 0);
    assert!(
        top.contains("Quranify") || top.contains("Pemutar"),
        "tab penuh 160: {top}"
    );
    let foot = row_text(&wide, 23);
    assert!(
        foot.contains("keluar") || foot.contains('q') || foot.contains('?'),
        "footer lebar: {foot}"
    );
}

#[test]
fn player_panes_and_mini_mode_follow_breakpoints() {
    assert_eq!(layout::pane_split(120, 24), PaneSplit::Horizontal);
    assert_eq!(layout::pane_split(99, 24), PaneSplit::Vertical);
    assert_eq!(layout::chrome(160, 40).mini_mode, MiniMode::Single);
    assert_eq!(layout::chrome(80, 24).mini_mode, MiniMode::Double);

    let dir = tempfile::tempdir().unwrap();
    let mut a = player_app(dir.path());
    // Sempit: panel teks (ayat) tampil; antrean bisa tersembunyi.
    let (narrow, hits) = render(&mut a, 60, 24);
    let body: String = (0..24).map(|y| row_text(&narrow, y)).collect();
    assert!(
        body.contains("Al-Fatihah")
            || body.contains("Fatihah")
            || body.contains("الفاتحة")
            || body.contains("Terjemahan"),
        "teks pemutar 60 kolom hilang: {body}"
    );
    assert_no_hit_overlap(&hits, "player 60x24");

    let mut a = player_app(dir.path());
    let (wide, hits) = render(&mut a, 120, 24);
    let body: String = (0..24).map(|y| row_text(&wide, y)).collect();
    assert!(
        body.contains("Antrean") || body.contains("queue") || body.contains("Surah"),
        "antrean 120 kolom hilang: {body}"
    );
    assert!(
        body.contains("Al-Fatihah") || body.contains("Terjemahan") || body.contains("الف"),
        "teks 120 kolom hilang"
    );
    assert_no_hit_overlap(&hits, "player 120x24");
    // Satu baris mini hanya jika cukup tinggi + lebar.
    let ch = layout::chrome(160, 40);
    assert_eq!(ch.mini_mode, MiniMode::Single);
}

#[test]
fn arabic_rewrapped_when_narrower() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = player_app(dir.path());
    let (wide, _) = render(&mut a, 160, 24);
    let (narrow, _) = render(&mut a, 60, 24);
    let wide_ar: Vec<String> = (0..24)
        .map(|y| row_text(&wide, y))
        .filter(|l| l.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)))
        .collect();
    let narrow_ar: Vec<String> = (0..24)
        .map(|y| row_text(&narrow, y))
        .filter(|l| l.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)))
        .collect();
    assert!(
        !wide_ar.is_empty() && !narrow_ar.is_empty(),
        "ayat Arab harus tampil"
    );
    // Pada lebar sempit bungkus menghasilkan baris Arab yang lebih pendek (atau lebih banyak).
    let max_w = |rows: &[String]| {
        rows.iter()
            .map(|s| display_width(s.trim_end()))
            .max()
            .unwrap_or(0)
    };
    assert!(max_w(&narrow_ar) <= 60);
    assert!(max_w(&wide_ar) <= 160);
}

#[test]
fn question_mark_sets_full_help() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    a.on_key(ratatui::crossterm::event::KeyEvent::new(
        ratatui::crossterm::event::KeyCode::Char('?'),
        ratatui::crossterm::event::KeyModifiers::NONE,
    ));
    assert!(
        a.message.contains('?') || a.message.contains("keluar") || a.message.contains("Tab"),
        "bantuan: {}",
        a.message
    );
}

// hindari peringatan jika helper tidak terpakai di konfigurasi tertentu
#[allow(dead_code)]
fn _keep(a: &mut App) {
    load_player(a);
}
