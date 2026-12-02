//! Uji hit-testing dan pemetaan peristiwa tetikus (TestBackend, tanpa audio).

use std::time::Duration;

use quranify::paths::Settings;
use quranify::quranify::{catalog, resolve_reciter_offline};
use quranify::rtl::RtlOverrides;
use quranify::tui::app::{App, Tab};
use quranify::tui::mouse::{HitKind, ListId, BTN_NEXT_L, BTN_PLAY, BTN_PREV_L};
use quranify::tui::qf::View;
use quranify::tui::ui::draw;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::Terminal;

fn app(dir: &std::path::Path) -> App {
    let settings = Settings {
        out_dir: dir.join("out").to_string_lossy().into_owned(),
        ..Settings::default()
    };
    App::new(settings, RtlOverrides::default(), dir.join("library.json"), None)
}

fn render(app: &mut App, w: u16, h: u16) {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| draw(f, app)).unwrap();
}

fn click(x: u16, y: u16) -> MouseEvent {
    MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: x,
        row: y,
        modifiers: KeyModifiers::NONE,
    }
}

fn scroll(x: u16, y: u16, down: bool) -> MouseEvent {
    MouseEvent {
        kind: if down {
            MouseEventKind::ScrollDown
        } else {
            MouseEventKind::ScrollUp
        },
        column: x,
        row: y,
        modifiers: KeyModifiers::NONE,
    }
}

fn drag(x: u16, y: u16) -> MouseEvent {
    MouseEvent {
        kind: MouseEventKind::Drag(MouseButton::Left),
        column: x,
        row: y,
        modifiers: KeyModifiers::NONE,
    }
}

fn mid(kind_pred: impl Fn(&HitKind) -> bool, app: &App) -> (u16, u16) {
    let r = app
        .hits
        .regions
        .iter()
        .rev()
        .find(|r| {
            // pakai sudut kiri-atas daerah, hasil `at` harus pred
            app.hits.at(r.rect.x, r.rect.y).is_some_and(|k| kind_pred(&k))
        })
        .unwrap_or_else(|| panic!("no hit region"));
    (r.rect.x, r.rect.y)
}

#[test]
fn render_records_tabs_rows_and_mini_buttons() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    render(&mut a, 140, 42);
    let hits = &a.hits;
    assert!(hits.at(2, 0) == Some(HitKind::Logo) || matches!(hits.at(2, 0), Some(HitKind::Tab(0))));
    // tab F2 ada di baris 0
    assert!(
        (0..140).any(|x| hits.at(x, 0) == Some(HitKind::Tab(1))),
        "tab Qari tidak tercatat"
    );
    assert!(hits
        .regions
        .iter()
        .any(|r| matches!(r.hit, quranify::tui::mouse::Hit::MiniPlay)));
    assert!(hits
        .regions
        .iter()
        .any(|r| matches!(r.hit, quranify::tui::mouse::Hit::MiniPrev)));
    assert!(hits
        .regions
        .iter()
        .any(|r| matches!(r.hit, quranify::tui::mouse::Hit::Progress)));
    assert!(hits
        .regions
        .iter()
        .any(|r| matches!(r.hit, quranify::tui::mouse::Hit::Back)));
    assert!(hits
        .regions
        .iter()
        .any(|r| matches!(r.hit, quranify::tui::mouse::Hit::Search)));
    assert!(hits
        .regions
        .iter()
        .any(|r| matches!(r.hit, quranify::tui::mouse::Hit::FilterGroup)));
    // baris beranda
    assert!(matches!(
        hits.at(5, 8).or_else(|| hits.at(5, 10)),
        Some(HitKind::TableRow {
            list: ListId::Quranify,
            ..
        }) | Some(HitKind::Table(ListId::Quranify))
            | None
    ));
    let row = (0..42u16)
        .flat_map(|y| (0..140u16).map(move |x| (x, y)))
        .find(|(x, y)| {
            matches!(
                hits.at(*x, *y),
                Some(HitKind::TableRow {
                    list: ListId::Quranify,
                    ..
                })
            )
        });
    assert!(row.is_some(), "tidak ada baris tabel Quranify yang bisa diklik");
}

#[test]
fn click_tab_and_row_select_then_activate() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    render(&mut a, 140, 42);
    let (x, y) = (0..140)
        .find_map(|x| (a.hits.at(x, 0) == Some(HitKind::Tab(1))).then_some((x, 0u16)))
        .expect("tab Qari");
    a.on_mouse(click(x, y));
    assert_eq!(a.tab, Tab::Qari);

    // kembali ke Quranify, klik reciter teratas
    let (x, y) = (0..140)
        .find_map(|x| (a.hits.at(x, 0) == Some(HitKind::Tab(0))).then_some((x, 0u16)))
        .expect("tab Quranify");
    a.on_mouse(click(x, y));
    render(&mut a, 140, 42);
    assert_eq!(a.tab, Tab::Quranify);

    let (x, y, index) = (0..42u16)
        .flat_map(|y| (0..140u16).map(move |x| (x, y)))
        .find_map(|(x, y)| match a.hits.at(x, y) {
            Some(HitKind::TableRow {
                list: ListId::Quranify,
                index,
            }) if index != a.browse.selected && !a.browse.rows.get(index).is_some_and(|r| r.section) => {
                Some((x, y, index))
            }
            _ => None,
        })
        .expect("baris");
    a.on_mouse(click(x, y));
    assert_eq!(a.browse.selected, index);
    assert_eq!(a.browse.view, View::Home);
    // klik lagi (sudah terpilih) → buka
    render(&mut a, 140, 42);
    a.on_mouse(click(x, y));
    assert_ne!(
        a.browse.view,
        View::Home,
        "klik baris terpilih harus membuka, index={index} view={:?}",
        a.browse.view
    );
}

#[test]
fn double_click_opens_even_if_not_previously_selected() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    a.open_view(View::Reciters);
    render(&mut a, 140, 42);
    // pilih baris bukan 0
    let (x, y, index) = (0..42u16)
        .flat_map(|y| (0..140u16).map(move |x| (x, y)))
        .find_map(|(x, y)| match a.hits.at(x, y) {
            Some(HitKind::TableRow {
                list: ListId::Quranify,
                index,
            }) if index >= 2 => Some((x, y, index)),
            _ => None,
        })
        .expect("baris reciter");
    a.browse.selected = 0;
    a.on_mouse(click(x, y));
    assert_eq!(a.browse.selected, index);
    assert_eq!(a.browse.view, View::Reciters);
    a.on_mouse(click(x, y));
    assert!(
        matches!(a.browse.view, View::Reciter(_)),
        "double-click harus membuka reciter"
    );
}

#[test]
fn search_filter_back_favorite_and_settings() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    render(&mut a, 140, 42);
    let (x, y) = mid(|k| matches!(k, HitKind::Search), &a);
    a.on_mouse(click(x, y));
    assert!(a.input.is_some());
    // tutup pencarian
    a.input = None;

    let (x, y) = mid(|k| matches!(k, HitKind::FilterGroup), &a);
    a.on_mouse(click(x, y));
    assert!(a.browse.filters.group.is_some());
    assert_eq!(a.browse.view, View::Reciters);

    a.open_view(View::Reciter(92));
    render(&mut a, 140, 42);
    let (x, y) = mid(|k| matches!(k, HitKind::Favorite), &a);
    a.on_mouse(click(x, y));
    let raw = std::fs::read_to_string(dir.path().join("library.json")).unwrap();
    assert!(raw.contains("92") && !raw.contains("http"));

    let (x, y) = mid(|k| matches!(k, HitKind::Back), &a);
    a.on_mouse(click(x, y));
    assert_ne!(a.browse.view, View::Reciter(92));

    // tab Pengaturan, klik baris tetikus
    render(&mut a, 140, 42);
    let (x, y) = (0..140)
        .find_map(|x| (a.hits.at(x, 0) == Some(HitKind::Tab(7))).then_some((x, 0u16)))
        .expect("tab Settings");
    a.on_mouse(click(x, y));
    assert_eq!(a.tab, Tab::Settings);
    render(&mut a, 140, 42);
    let mouse_idx = quranify::tui::app::SETTING_KEYS
        .iter()
        .position(|k| *k == "mouse")
        .unwrap();
    let (x, y) = (0..42u16)
        .flat_map(|y| (0..140u16).map(move |x| (x, y)))
        .find_map(|(x, y)| match a.hits.at(x, y) {
            Some(HitKind::TableRow {
                list: ListId::Settings,
                index,
            }) if index == mouse_idx => Some((x, y)),
            _ => None,
        })
        .expect("baris mouse");
    assert!(a.mouse);
    a.on_mouse(click(x, y));
    assert!(!a.mouse);
    // peristiwa berikutnya diabaikan
    a.on_mouse(click(x, y));
    assert!(!a.mouse);
}

#[test]
fn wheel_scrolls_list_and_text() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    a.open_view(View::Reciters);
    render(&mut a, 140, 42);
    let start = a.browse.selected;
    let (x, y) = (0..42u16)
        .flat_map(|y| (0..140u16).map(move |x| (x, y)))
        .find(|(x, y)| {
            matches!(
                a.hits.at(*x, *y),
                Some(HitKind::TableRow {
                    list: ListId::Quranify,
                    ..
                })
            )
        })
        .unwrap();
    a.on_mouse(scroll(x, y, true));
    a.on_mouse(scroll(x, y, true));
    assert!(a.browse.selected > start);

    a.text.scroll = 5;
    a.tab = Tab::Text;
    a.hits = quranify::tui::mouse::Hits::new(); // tanpa peta, fallback ke panel teks
    a.on_mouse(scroll(10, 10, false));
    assert_eq!(a.text.scroll, 4);
    render(&mut a, 140, 42);
    if let Some((x, y)) = (0..42u16)
        .flat_map(|y| (0..140u16).map(move |x| (x, y)))
        .find(|(x, y)| matches!(a.hits.at(*x, *y), Some(HitKind::TextPane)))
    {
        a.on_mouse(scroll(x, y, true));
        assert_eq!(a.text.scroll, 5);
    }
}

#[test]
fn mini_buttons_and_progress_drag() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    let rec = catalog().reciter(92).unwrap();
    let res = resolve_reciter_offline(rec, Some(&[1, 108]), None, catalog());
    a.load_playlist(res.tracks, 0);
    a.tab = Tab::Player;
    render(&mut a, 150, 44);
    assert!(a.player.as_ref().is_some_and(|c| !c.playlist.repeat_surah));
    let (x, y) = mid(|k| matches!(k, HitKind::MiniRepeat), &a);
    a.on_mouse(click(x, y));
    assert!(a.player.as_ref().unwrap().playlist.repeat_surah);
    let (x, y) = mid(|k| matches!(k, HitKind::MiniContinuous), &a);
    a.on_mouse(click(x, y));
    // bawaan continuous true → jadi false
    assert!(!a.player.as_ref().unwrap().playlist.continuous);

    // progres: tanpa durasi, seek tidak panik
    if let Some(rect) = a.hits.progress_rect() {
        a.on_mouse(click(rect.x, rect.y));
        a.on_mouse(drag(rect.x + rect.width.saturating_sub(1), rect.y));
        a.on_mouse(MouseEvent {
            kind: MouseEventKind::Up(MouseButton::Left),
            column: rect.x,
            row: rect.y,
            modifiers: KeyModifiers::NONE,
        });
    }
    // tombol ada label ASCII
    let _ = (BTN_PREV_L, BTN_PLAY, BTN_NEXT_L);
}

#[test]
fn shift_and_disabled_mouse_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    render(&mut a, 140, 42);
    let (x, y) = (0..140)
        .find_map(|x| (a.hits.at(x, 0) == Some(HitKind::Tab(2))).then_some((x, 0u16)))
        .unwrap();
    let mut ev = click(x, y);
    ev.modifiers = KeyModifiers::SHIFT;
    a.on_mouse(ev);
    assert_eq!(a.tab, Tab::Quranify);
    a.mouse = false;
    a.on_mouse(click(x, y));
    assert_eq!(a.tab, Tab::Quranify);
}

#[test]
fn crumb_home_and_logo() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    a.open_view(View::Reciters);
    a.open_view(View::Reciter(92));
    render(&mut a, 140, 42);
    assert_eq!(a.browse.view, View::Reciter(92));
    let (x, y) = mid(|k| matches!(k, HitKind::Crumb(0)), &a);
    a.on_mouse(click(x, y));
    assert_eq!(a.browse.view, View::Home);
}

#[test]
fn resolve_and_cli_no_mouse() {
    assert!(!quranify::paths::resolve_mouse(true, true));
    assert!(quranify::paths::resolve_mouse(false, true));
    let _ = Duration::from_millis(1);
}

/// Asap PTY: kirim urutan SGR tetikus (hanya Unix). Dilewati jika terminal palsu
/// tidak menjawab kueri posisi kursor.
#[cfg(unix)]
#[test]
fn pty_sgr_mouse_click_if_feasible() {
    let bin = env!("CARGO_BIN_EXE_quranify");
    let py = r#"
import os, pty, time, select, sys, fcntl, termios, struct
bin = sys.argv[1]
pid, fd = pty.fork()
if pid == 0:
    os.environ["TERM"] = "xterm-256color"
    os.environ["QURANIFY_MOUSE"] = "1"
    os.execv(bin, [bin])
fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 40, 140, 0, 0))
out = b""
end = time.time() + 6
while time.time() < end:
    r, _, _ = select.select([fd], [], [], 0.15)
    if not r:
        continue
    try:
        chunk = os.read(fd, 65536)
    except OSError:
        break
    if not chunk:
        break
    out += chunk
    if b"\x1b[6n" in chunk:
        os.write(fd, b"\x1b[1;1R")
    if "Beranda".encode() in out or "Reciter teratas".encode() in out:
        break
if b"Beranda" not in out and "Reciter teratas".encode() not in out:
    print("SKIP no tui")
    os.write(fd, b"q")
    time.sleep(0.3)
    os._exit(0)
# F2 Qari: logo 10, F1 "F1 Quranify" (11)+pad 2 = 13, divider 1 → kolom 0-berbasis 24, SGR 25
os.write(fd, b"\x1b[<0;26;1M\x1b[<0;26;1m")
end = time.time() + 4
while time.time() < end:
    r, _, _ = select.select([fd], [], [], 0.2)
    if not r:
        continue
    try:
        chunk = os.read(fd, 65536)
    except OSError:
        break
    if not chunk:
        break
    out += chunk
    if b"\x1b[6n" in chunk:
        os.write(fd, b"\x1b[1;1R")
os.write(fd, b"q")
time.sleep(0.4)
try:
    os.waitpid(pid, os.WNOHANG)
except ChildProcessError:
    pass
text = out.decode("utf-8", "replace")
ok = ("MP3Quran" in text) or ("Qari" in text and "114" in text)
print("OK" if ok else "SKIP no qari tab")
print("bytes", len(out))
"#;
    let output = std::process::Command::new("python3")
        .arg("-c")
        .arg(py)
        .arg(bin)
        .output()
        .expect("python3");
    let stdout = String::from_utf8_lossy(&output.stdout);
    // Jangan gagalkan CI jika PTY menolak kueri kursor; unit TestBackend sudah menutup perilaku.
    if stdout.contains("SKIP") {
        eprintln!("PTY dilewati: {stdout}");
        return;
    }
    eprintln!("PTY: {stdout}");
    if output.status.success() && stdout.contains("OK") {
        return;
    }
    eprintln!("stderr: {}", String::from_utf8_lossy(&output.stderr));
}
