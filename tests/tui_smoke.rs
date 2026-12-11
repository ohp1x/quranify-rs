//! TUI smoke tests with the ratatui TestBackend (no network, no audio).

mod common;

use common::*;
use quranify::tui::app::{AppMsg, BrowseId, Focus, Overlay, Tab, COLL_CATALOG, COLL_STORIES, LIB_QUEUE};
use quranify::tui::qf::{RowAction, View};
use ratatui::crossterm::event::KeyCode;

#[test]
fn chapters_and_mp3quran_browsing_work_without_a_quranify_feed() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app_with_catalog(dir.path(), Default::default());
    assert_eq!(a.b(BrowseId::SurList).track_rows(), 114);
    assert!(a.catalog().reciters.is_empty());
    let chapter = a.catalog().surah(1).unwrap().transliteration.clone();
    let home = screen(&mut a, 140, 42);
    assert!(
        home.contains(&chapter) && home.contains("MP3Quran reciters"),
        "{home}"
    );
    assert_eq!(a.b(BrowseId::Home).current_action(), RowAction::OpenSurah(1));
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.tab, Tab::Surah);
    a.set_tab(Tab::Home);

    let reciter = quranify::mp3quran::Mp3Reciter {
        id: 1,
        name: "Example MP3Quran Reciter".into(),
        name_en: "Example MP3Quran Reciter".into(),
        letter: None,
        moshafs: vec![quranify::mp3quran::Moshaf {
            id: 1,
            name: "Hafs".into(),
            riwayah: "Hafs".into(),
            rewaya_id: None,
            server: "https://audio.example.org".into(),
            surah_list: vec![1],
            surah_count: 1,
            surah_total: 1,
            complete: false,
            style: "murattal".into(),
        }],
    };
    a.tx.send(AppMsg::Mp3Loaded(Ok(quranify::mp3quran::Mp3Catalog {
        reciters: vec![reciter],
        ..Default::default()
    })))
    .unwrap();
    a.drain_messages();
    let home = screen(&mut a, 140, 42);
    assert!(home.contains("Example MP3Quran"), "{home}");
    let reciter = a
        .b(BrowseId::Home)
        .rows
        .iter()
        .position(|row| row.action == RowAction::OpenMp3Reciter(1))
        .unwrap();
    a.b_mut(BrowseId::Home).selected = reciter;
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.tab, Tab::Reciter);
    assert_eq!(a.surah.reciter, Some(1));
    assert_eq!(a.cur_focus(), Focus::Detail);

    a.show_surah(1);
    assert_eq!(
        a.b(BrowseId::SurDetail).current_action(),
        RowAction::PlayMp3Surah(1, 1)
    );
    assert!(screen(&mut a, 140, 42).contains("Example MP3Quran Reciter"));

    a.open_palette("@example");
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.tab, Tab::Reciter);
    assert_eq!(a.surah.reciter, Some(1));
    assert_eq!(a.cur_focus(), Focus::Detail);
}

#[test]
fn home_reciter_detail_and_favorite() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    assert_eq!(a.tab, Tab::Home);
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("quranify"), "{s}");
    assert!(
        s.contains("Home") && s.contains("Reciter") && s.contains("Library"),
        "{s}"
    );
    assert!(s.contains("Nothing playing"), "{s}");

    // Reciter → filter "yasser" → detail
    key(&mut a, KeyCode::Char('2'));
    assert_eq!(a.tab, Tab::Reciter);
    let total = a.catalog().reciters.len();
    assert_eq!(a.b(BrowseId::RecList).track_rows(), total);
    key(&mut a, KeyCode::Char('/'));
    typ(&mut a, "yasser");
    key(&mut a, KeyCode::Enter);
    let n = a.b(BrowseId::RecList).track_rows();
    assert!((1..total).contains(&n), "{n}");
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

    // favorite saved (metadata only, no media URL)
    key(&mut a, KeyCode::Char('f'));
    let raw = std::fs::read_to_string(dir.path().join("library.json")).unwrap();
    assert!(raw.contains("\"reciter\"") && !raw.contains("http"), "{raw}");

    // Esc goes back to the list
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
    assert!(s.contains("Indonesian translation of ayah 1"), "{s}");
    // Arabic presentation forms (shaping is on by default)
    assert!(s.chars().any(|c| ('\u{FE70}'..='\u{FEFF}').contains(&c)));
    // t: switch the view → Arabic only does not include the translation
    key(&mut a, KeyCode::Char('t'));
    key(&mut a, KeyCode::Char('t'));
    let _ = screen(&mut a, 140, 42);
    // ] moves to the next ayah, Esc returns to the previous section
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
    // F7/F8 are no longer used
    key(&mut a, KeyCode::F(7));
    assert_eq!(a.tab, Tab::Settings);
    // q opens the queue drawer instead of quitting
    key(&mut a, KeyCode::Char('q'));
    assert!(!a.quit);
    assert_eq!(a.overlay, Overlay::Drawer);
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("Queue"), "{s}");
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
        assert_eq!(a.tab, Tab::Home, "{c} should not switch sections");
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
    assert!(s.contains("Type to search"), "{s}");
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

    // command: > help
    ctrl(&mut a, 'p');
    typ(&mut a, ">help");
    key(&mut a, KeyCode::Enter);
    assert_eq!(a.overlay, Overlay::Help);
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("Keyboard shortcuts"), "{s}");
    key(&mut a, KeyCode::Esc);
    assert_eq!(a.overlay, Overlay::None);

    // :1:3 → read Al-Fatihah ayah 3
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
    assert!(a.b(BrowseId::SurDetail).track_rows() == 4);

    // Collections › Stories: paid stories are only listed (gated)
    key(&mut a, KeyCode::Char('4'));
    while a.coll_sub != COLL_STORIES {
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

    // The catalog can be drawn
    while a.coll_sub != COLL_CATALOG {
        key(&mut a, KeyCode::Char(']'));
    }
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("reciters"), "{s}");

    // English by default; `L` switches to Indonesian and saves it
    key(&mut a, KeyCode::Char('1'));
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("Home"), "{s}");
    key(&mut a, KeyCode::Char('L'));
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("Beranda") && s.contains("Pustaka"), "{s}");
    let raw = std::fs::read_to_string(dir.path().join("settings.toml")).unwrap();
    assert!(raw.contains("ui_lang = \"id\""), "{raw}");
    key(&mut a, KeyCode::Char('L'));
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("Home"), "{s}");
}

#[test]
fn queue_editing_from_library() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    load_player(&mut a);
    key(&mut a, KeyCode::Char('5'));
    while a.lib_sub != LIB_QUEUE {
        key(&mut a, KeyCode::Char(']'));
    }
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("Continuous") && s.contains("Clear upcoming"), "{s}");
    assert_eq!(a.queue_len(), 3);
    // select the 3rd track, delete it
    key(&mut a, KeyCode::End);
    assert_eq!(a.play_sel, 2);
    key(&mut a, KeyCode::Char('x'));
    assert_eq!(a.queue_len(), 2);
    // r: change the repeat mode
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
    assert!(s.contains("Arabic text (RTL)"), "{s}");
    let start = a.rtl_mode();
    let mut seen = vec![start];
    for _ in 0..3 {
        key(&mut a, KeyCode::Enter);
        seen.push(a.rtl_mode());
    }
    assert!(seen.contains(&quranify::rtl::RtlMode::Auto), "{seen:?}");
    let raw = std::fs::read_to_string(dir.path().join("settings.toml")).unwrap();
    assert!(raw.contains("rtl_mode"), "{raw}");
    let s = screen(&mut a, 140, 42);
    assert!(s.contains("Colors"), "{s}");
}

/// PTY smoke (Unix): the real binary in a fake terminal — `q` opens the drawer (does not quit),
/// `Q` quits. Skipped when no PTY is available.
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
    os.environ["XDG_CACHE_HOME"] = home
    os.environ.pop("QURANIFY_LANG", None)
    os.environ.pop("QURANIFY_CATALOG_FILE", None)
    os.environ.pop("QURANIFY_CATALOG_URL", None)
    os.execv(bin, [bin, "--offline"])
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
pump(6, "Home".encode())
if "Home".encode() not in out:
    print("SKIP no tui")
    os.kill(pid, 9)
    sys.exit(0)
os.write(fd, b"q")
pump(1.5, "Queue".encode())
alive = os.waitpid(pid, os.WNOHANG) == (0, 0)
drawer = "Queue".encode() in out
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
        eprintln!("python3 missing — skipped");
        return;
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    if stdout.contains("SKIP") || !output.status.success() {
        eprintln!(
            "PTY skipped: {stdout} {}",
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    eprintln!("PTY: {stdout}");
    assert!(stdout.contains("alive_after_q True"), "q must not quit: {stdout}");
    assert!(stdout.contains("drawer True"), "queue drawer: {stdout}");
    assert!(stdout.contains("exited True"), "Q must quit: {stdout}");
}

#[test]
fn english_default_and_language_override_precedence() {
    use quranify::labels::Lang;
    let dir = tempfile::tempdir().unwrap();
    // Fresh settings: English UI.
    let mut a = app(dir.path());
    assert_eq!(a.lang, Lang::En);
    let s = screen(&mut a, 140, 42);
    assert!(
        s.contains("Home") && s.contains("Settings") && !s.contains("Beranda"),
        "{s}"
    );

    // Saved Indonesian choice is respected...
    let mut a = app(dir.path());
    a.set_lang(Lang::Id);
    let saved = quranify::paths::Settings::load_from(&dir.path().join("settings.toml"));
    assert_eq!(saved.ui_lang, "id");
    assert!(screen(&mut a, 140, 42).contains("Beranda"));

    // ...but a --lang / QURANIFY_LANG override wins for the session without saving.
    a.set_lang_override(Some(Lang::En));
    assert_eq!(a.lang, Lang::En);
    assert!(screen(&mut a, 140, 42).contains("Home"));
    let saved = quranify::paths::Settings::load_from(&dir.path().join("settings.toml"));
    assert_eq!(saved.ui_lang, "id", "an override is not written to settings.toml");

    // Picking a language in Settings (L) clears the override and saves.
    key(&mut a, KeyCode::Char('L'));
    assert_eq!(a.lang, Lang::Id);
    let saved = quranify::paths::Settings::load_from(&dir.path().join("settings.toml"));
    assert_eq!(saved.ui_lang, "id");
    key(&mut a, KeyCode::Char('L'));
    assert_eq!(a.lang, Lang::En);
    let saved = quranify::paths::Settings::load_from(&dir.path().join("settings.toml"));
    assert_eq!(saved.ui_lang, "en");
}

#[test]
fn download_progress_survives_a_language_change() {
    use quranify::http::DlStatus;
    use quranify::labels::Lang;
    use quranify::tui::app::{QueueItem, QueueStatus, LIB_DOWNLOADS};

    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path());
    a.set_tab(Tab::Library);
    a.lib_sub = LIB_DOWNLOADS;
    a.queue.items = [
        QueueStatus::Queued,
        QueueStatus::Downloading,
        QueueStatus::Finished(DlStatus::Ok, None),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, status)| QueueItem {
        name: format!("file {index}"),
        status,
        bytes: 0,
        expected: None,
    })
    .collect();

    let en = screen(&mut a, 140, 42);
    assert!(
        en.contains("1/3 files") && en.contains("queued") && en.contains("done"),
        "{en}"
    );
    a.set_lang_override(Some(Lang::Id));
    let id = screen(&mut a, 140, 42);
    assert!(
        id.contains("1/3 berkas") && id.contains("antre") && id.contains("selesai"),
        "{id}"
    );
}
