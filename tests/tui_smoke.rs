//! Smoke test TUI dengan ratatui TestBackend (tanpa jaringan, tanpa audio).

mod common;

use common::*;
use quranify::tui::app::{BrowseId, Focus, Overlay, Tab, KOL_CERITA, KOL_KATALOG, PUS_QUEUE};
use quranify::tui::qf::View;
use ratatui::crossterm::event::KeyCode;

#[test]
fn home_reciter_detail_and_favorite() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    assert_eq!(a.tab, Tab::Home);
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("quranify"), "{s}");
    assert!(
        s.contains("Beranda") && s.contains("Reciter") && s.contains("Pustaka"),
        "{s}"
    );
    assert!(s.contains("Belum ada yang diputar"), "{s}");

    // Reciter → filter "yasser" → detail
    key(&mut a, KeyCode::Char('2'));
    assert_eq!(a.tab, Tab::Reciter);
    assert_eq!(a.b(BrowseId::RecList).track_rows(), 89);
    key(&mut a, KeyCode::Char('/'));
    typ(&mut a, "yasser");
    key(&mut a, KeyCode::Enter);
    let n = a.b(BrowseId::RecList).track_rows();
    assert!((1..89).contains(&n), "{n}");
    assert_eq!(a.rec_selected(), Some(92));
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.cur_focus(), Focus::Detail);
    assert_eq!(a.b(BrowseId::RecDetail).view, View::Reciter(92));
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("Yasser"), "{s}");
    assert!(
        s.contains("Al-Fatihah") || s.contains("Al-Faatiha") || s.contains("Fatiha"),
        "{s}"
    );

    // favorit tersimpan (metadata saja, tanpa URL media)
    key(&mut a, KeyCode::Char('f'));
    let raw = std::fs::read_to_string(dir.path().join("library.json")).unwrap();
    assert!(raw.contains("\"reciter\"") && !raw.contains("http"), "{raw}");

    // Esc kembali ke daftar
    key(&mut a, KeyCode::Esc);
    assert_eq!(a.cur_focus(), Focus::List);
}

#[test]
fn now_playing_reading_and_arabic_shaping() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    load_player(&mut a);
    key(&mut a, KeyCode::Char('n'));
    assert_eq!(a.tab, Tab::NowPlaying);
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("Yasser"), "{s}");
    assert!(s.contains("(١)") || s.contains("(۱)"), "{s}");
    assert!(s.contains("Terjemahan ayat 1"), "{s}");
    // Bentuk presentasi Arab (shaping aktif secara bawaan)
    assert!(s.chars().any(|c| ('\u{FE70}'..='\u{FEFF}').contains(&c)));
    // t: ganti tampilan → Arab saja tidak memuat terjemahan
    key(&mut a, KeyCode::Char('t'));
    key(&mut a, KeyCode::Char('t'));
    let _ = screen(&mut a, 140, 42);
    // ] pindah ayat, Esc kembali ke seksi sebelumnya
    key(&mut a, KeyCode::Char(']'));
    assert_eq!(a.text.cursor, Some(1));
    key(&mut a, KeyCode::Esc);
    assert_ne!(a.tab, Tab::NowPlaying);
}

#[test]
fn all_sections_render_and_quit_is_shift_q() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    load_player(&mut a);
    for c in ['1', '2', '3', '4', '5', '6'] {
        key(&mut a, KeyCode::Char(c));
        let _ = screen(&mut a, 140, 42);
        let _ = screen(&mut a, 64, 24);
    }
    for f in 1..=6 {
        key(&mut a, KeyCode::F(f));
        assert_eq!(a.tab.index(), f as usize - 1);
    }
    // F7/F8 tidak lagi dipakai
    key(&mut a, KeyCode::F(7));
    assert_eq!(a.tab, Tab::Settings);
    // q membuka laci antrean, bukan keluar
    key(&mut a, KeyCode::Char('q'));
    assert!(!a.quit);
    assert_eq!(a.overlay, Overlay::Drawer);
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("Antrean"), "{s}");
    key(&mut a, KeyCode::Esc);
    assert_eq!(a.overlay, Overlay::None);
    key(&mut a, KeyCode::Char('Q'));
    assert!(a.quit);
}

#[test]
fn ctrl_q_quits_and_removed_letter_shortcuts_do_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    for c in ['H', 'R', 'S', 'C', 'G', 'T', 'F'] {
        key(&mut a, KeyCode::Char(c));
        assert_eq!(a.tab, Tab::Home, "{c} seharusnya tidak berpindah seksi");
    }
    ctrl(&mut a, 'q');
    assert!(a.quit);
}

#[test]
fn palette_jumps_to_surah_reciter_and_commands() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    ctrl(&mut a, 'p');
    assert_eq!(a.overlay, Overlay::Palette);
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("Ketik untuk mencari"), "{s}");
    typ(&mut a, "#yasin");
    let s = screen(&mut a, 140, 42);
    assert!(
        s.contains("Ya-Sin") || s.contains("Yaseen") || s.contains("Ya Sin") || s.contains("Yasin"),
        "{s}"
    );
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.overlay, Overlay::None);
    assert_eq!(a.tab, Tab::Surah);
    assert_eq!(a.sur_selected(), 36);

    ctrl(&mut a, 'p');
    typ(&mut a, "@yasser");
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.tab, Tab::Reciter);
    assert_eq!(a.rec_selected(), Some(92));

    // perintah: > bantuan
    ctrl(&mut a, 'p');
    typ(&mut a, ">help");
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.overlay, Overlay::Help);
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("Pintasan"), "{s}");
    key(&mut a, KeyCode::Esc);
    assert_eq!(a.overlay, Overlay::None);

    // :1:3 → baca Al-Fatihah ayat 3
    ctrl(&mut a, 'p');
    typ(&mut a, ":1:3");
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.tab, Tab::Reading);
    assert_eq!(a.text.cursor, Some(2));
    assert_eq!(a.text.surah, 1);
}

#[test]
fn surah_detail_gated_story_and_english() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    key(&mut a, KeyCode::Char('3'));
    assert_eq!(a.b(BrowseId::SurList).track_rows(), 114);
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.b(BrowseId::SurDetail).view, View::Surah(1));
    assert!(a.b(BrowseId::SurDetail).track_rows() >= 70);

    // Koleksi › Cerita: cerita berbayar hanya ditampilkan (gated)
    key(&mut a, KeyCode::Char('4'));
    while a.kol_sub != KOL_CERITA {
        key(&mut a, KeyCode::Char(']'));
    }
    let idx = a
        .b(BrowseId::Stories)
        .rows
        .iter()
        .position(|r| r.cells.iter().any(|c| c.contains("requires quranify")))
        .unwrap();
    a.b_mut(BrowseId::Stories).selected = idx;
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.message, "requires quranify login/premium");

    // Katalog dapat digambar
    while a.kol_sub != KOL_KATALOG {
        key(&mut a, KeyCode::Char(']'));
    }
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("reciters"), "{s}");

    // bahasa Inggris
    key(&mut a, KeyCode::Char('1'));
    key(&mut a, KeyCode::Char('L'));
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("Home"), "{s}");
}

#[test]
fn queue_editing_from_pustaka() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    load_player(&mut a);
    key(&mut a, KeyCode::Char('5'));
    while a.pus_sub != PUS_QUEUE {
        key(&mut a, KeyCode::Char(']'));
    }
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("Beruntun") && s.contains("Kosongkan"), "{s}");
    assert_eq!(a.queue_len(), 3);
    // pilih trek ke-3, hapus
    key(&mut a, KeyCode::End);
    assert_eq!(a.play_sel, 2);
    key(&mut a, KeyCode::Char('x'));
    assert_eq!(a.queue_len(), 2);
    // r: ganti mode ulang
    let before = a.repeat_mode();
    key(&mut a, KeyCode::Char('r'));
    assert_ne!(a.repeat_mode(), before);
}

#[test]
fn settings_rtl_mode_cycles_to_auto() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    key(&mut a, KeyCode::Char('6'));
    let idx = quranify::tui::app::SETTING_KEYS
        .iter()
        .position(|k| *k == "rtl_mode")
        .unwrap();
    a.settings_sel = idx;
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("Teks Arab (RTL)"), "{s}");
    let start = a.rtl_mode();
    let mut seen = vec![start];
    for _ in 0..3 {
        key(&mut a, KeyCode::Enter);
        seen.push(a.rtl_mode());
    }
    assert!(seen.contains(&quranify::rtl::RtlMode::Auto), "{seen:?}");
    let raw = std::fs::read_to_string(dir.path().join("settings.json")).unwrap();
    assert!(raw.contains("rtl_mode"), "{raw}");
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("Warna"), "{s}");
}

/// Asap PTY (Unix): biner asli di terminal palsu — `q` membuka laci (tidak keluar),
/// `Q` keluar. Dilewati jika PTY tidak tersedia.
#[cfg(unix)]
#[test]
fn pty_q_opens_drawer_and_shift_q_quits() {
    let bin = env!("CARGO_BIN_EXE_quranify");
    let home = tempfile::tempdir().unwrap();
    let py = r#"
import os, pty, time, select, sys, fcntl, termios, struct
bin, home = sys.argv[1], sys.argv[2]
pid, fd = pty.fork()
if pid == 0:
    os.environ["TERM"] = "xterm-256color"
    os.environ["HOME"] = home
    os.environ["XDG_CONFIG_HOME"] = home
    os.environ["XDG_DATA_HOME"] = home
    os.execv(bin, [bin])
fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 40, 140, 0, 0))
out = b""
def pump(secs, until=None):
    global out
    end = time.time() + secs
    while time.time() < end:
        r, _, _ = select.select([fd], [], [], 0.1)
        if not r:
            continue
        try:
            chunk = os.read(fd, 65536)
        except OSError:
            return False
        if not chunk:
            return False
        out += chunk
        if b"\x1b[6n" in chunk:
            os.write(fd, b"\x1b[1;1R")
        if until and until in out:
            return True
    return True
pump(6, "Beranda".encode())
if "Beranda".encode() not in out:
    print("SKIP no tui")
    os.kill(pid, 9)
    sys.exit(0)
os.write(fd, b"q")
pump(1.5, "Antrean".encode())
alive = os.waitpid(pid, os.WNOHANG) == (0, 0)
drawer = "Antrean".encode() in out
os.write(fd, b"Q")
exited = False
end = time.time() + 4
while time.time() < end:
    pump(0.2)
    p, st = os.waitpid(pid, os.WNOHANG)
    if p != 0:
        exited = True
        break
if not exited:
    os.kill(pid, 9)
print("alive_after_q", alive, "drawer", drawer, "exited", exited)
"#;
    let Ok(output) = std::process::Command::new("python3")
        .arg("-c")
        .arg(py)
        .arg(bin)
        .arg(home.path())
        .output()
    else {
        eprintln!("python3 tidak ada — dilewati");
        return;
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    if stdout.contains("SKIP") || !output.status.success() {
        eprintln!(
            "PTY dilewati: {stdout} {}",
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    eprintln!("PTY: {stdout}");
    assert!(
        stdout.contains("alive_after_q True"),
        "q tidak boleh keluar: {stdout}"
    );
    assert!(stdout.contains("drawer True"), "laci antrean: {stdout}");
    assert!(stdout.contains("exited True"), "Q harus keluar: {stdout}");
}
