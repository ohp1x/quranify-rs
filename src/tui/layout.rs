//! Responsive layout: width classes, screen chrome, table columns, hints.

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use super::app::{
    App, Focus, Overlay, Tab, COLL_CATALOG, COLL_MP3, COLL_STORIES, LIB_DOWNLOADS, LIB_LIBRARY, LIB_QUEUE,
};
use crate::labels::Lang;

/// Minimum width before the "enlarge the terminal" screen.
pub const MIN_COLS: u16 = 40;
/// Minimum height before the "enlarge the terminal" screen.
pub const MIN_ROWS: u16 = 12;
/// From this width: two side-by-side panes, tabs in the top bar.
pub const WIDE_COLS: u16 = 100;
/// From this width: class XL (the queue drawer docks to "Now playing").
pub const XL_COLS: u16 = 140;

pub fn too_small(width: u16, height: u16) -> bool {
    width < MIN_COLS || height < MIN_ROWS
}

pub fn resize_message(lang: Lang) -> String {
    match lang {
        Lang::Id => "Perbesar terminal (min. 40×12)".into(),
        Lang::En => "Make the terminal larger (min. 40×12)".into(),
    }
}

pub fn display_width(s: &str) -> usize {
    UnicodeWidthStr::width(s)
}

/// Truncate by display width (including Arabic), ending with `…`.
/// Never cuts in the middle of a grapheme.
pub fn truncate_ellipsis(s: &str, max: usize) -> String {
    if max == 0 {
        return String::new();
    }
    if display_width(s) <= max {
        return s.to_string();
    }
    if max == 1 {
        return "…".into();
    }
    let budget = max - 1;
    let mut out = String::new();
    let mut w = 0usize;
    for g in s.graphemes(true) {
        let gw = display_width(g);
        if w + gw > budget {
            break;
        }
        out.push_str(g);
        w += gw;
    }
    out.push('…');
    out
}

/// Truncate, then pad with spaces to exactly `width` cells.
pub fn pad_to(s: &str, width: usize) -> String {
    let mut t = truncate_ellipsis(s, width);
    let w = display_width(&t);
    t.extend(std::iter::repeat_n(' ', width.saturating_sub(w)));
    t
}

/// Right-align within `width` cells (truncated if needed).
pub fn pad_left(s: &str, width: usize) -> String {
    let t = truncate_ellipsis(s, width);
    let w = display_width(&t);
    format!("{}{t}", " ".repeat(width.saturating_sub(w)))
}

/// Join `parts` (priority: lower index is more important) to fit in `width`.
/// Never cuts in the middle of a part; low-priority parts are dropped.
pub fn fit_parts(parts: &[&str], width: usize, sep: &str) -> String {
    if width == 0 {
        return String::new();
    }
    let sw = display_width(sep);
    let mut used = 0usize;
    let mut out: Vec<&str> = Vec::new();
    for p in parts {
        if p.is_empty() {
            continue;
        }
        let pw = display_width(p);
        let need = if out.is_empty() { pw } else { sw + pw };
        if used + need <= width {
            out.push(p);
            used += need;
        } else {
            break;
        }
    }
    if out.is_empty() {
        return truncate_ellipsis(parts.iter().copied().find(|p| !p.is_empty()).unwrap_or(""), width);
    }
    out.join(sep)
}

/// Width classes (design: XL ≥140, L 100–139, M 60–99, S 40–59).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WidthClass {
    S,
    M,
    L,
    XL,
}

pub fn width_class(w: u16) -> WidthClass {
    if w >= XL_COLS {
        WidthClass::XL
    } else if w >= WIDE_COLS {
        WidthClass::L
    } else if w >= 60 {
        WidthClass::M
    } else {
        WidthClass::S
    }
}

/// Chrome row budget. Content = the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chrome {
    pub top_h: u16,
    /// Player bar: 6 (full card, height ≥ 24), 5 (compact card, height 16–23),
    /// 1 (a single borderless row, height < 16).
    pub player_h: u16,
    /// Section navigation at the bottom (width < 100).
    pub nav_h: u16,
    /// Hint / toast row.
    pub hint_h: u16,
}

impl Chrome {
    pub fn body_h(&self, h: u16) -> u16 {
        h.saturating_sub(self.top_h + self.player_h + self.nav_h + self.hint_h)
    }
}

pub fn chrome(width: u16, height: u16) -> Chrome {
    let wide = width >= WIDE_COLS;
    let player_h = if height < 16 {
        1
    } else if height < 24 {
        5
    } else {
        6
    };
    Chrome {
        top_h: 1,
        player_h,
        nav_h: u16::from(!wide && height >= 14),
        hint_h: u16::from(height >= 18),
    }
}

/// Column spec: minimum width, flexible?, priority (0 = most important).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Col {
    pub min: u16,
    pub flex: bool,
    pub prio: u8,
    /// Right-aligned (numbers, Arabic).
    pub right: bool,
}

pub const fn col(min: u16, flex: bool, prio: u8) -> Col {
    Col {
        min,
        flex,
        prio,
        right: false,
    }
}

pub const fn rcol(min: u16, flex: bool, prio: u8) -> Col {
    Col {
        min,
        flex,
        prio,
        right: true,
    }
}

/// Width of each column (0 = hidden) to fit `width` with `gap` spacing.
/// Low-priority columns are dropped first; leftover width goes to flexible columns.
pub fn fit_columns(cols: &[Col], width: u16, gap: u16) -> Vec<u16> {
    let mut keep: Vec<bool> = vec![true; cols.len()];
    let need = |keep: &[bool]| -> u16 {
        let n = keep.iter().filter(|k| **k).count() as u16;
        cols.iter()
            .zip(keep)
            .filter(|(_, k)| **k)
            .map(|(c, _)| c.min)
            .sum::<u16>()
            + gap * n.saturating_sub(1)
    };
    while need(&keep) > width {
        let drop = cols
            .iter()
            .enumerate()
            .filter(|(i, c)| keep[*i] && c.prio > 0)
            .max_by_key(|(i, c)| (c.prio, *i))
            .map(|(i, _)| i);
        match drop {
            Some(i) => keep[i] = false,
            None => break,
        }
    }
    let mut out: Vec<u16> = cols
        .iter()
        .zip(&keep)
        .map(|(c, k)| if *k { c.min } else { 0 })
        .collect();
    let used = need(&keep);
    let mut extra = width.saturating_sub(used);
    let flex: Vec<usize> = (0..cols.len()).filter(|i| keep[*i] && cols[*i].flex).collect();
    if !flex.is_empty() {
        let each = extra / flex.len() as u16;
        for i in &flex {
            out[*i] += each;
        }
        extra -= each * flex.len() as u16;
        if let Some(i) = flex.first() {
            out[*i] += extra;
        }
    }
    if used > width {
        // Still too wide (required columns only): shrink flexible columns, then from the left.
        let mut over = used - width;
        let order: Vec<usize> = flex.iter().copied().chain(0..cols.len()).collect();
        for i in order {
            if over == 0 {
                break;
            }
            let cut = out[i].saturating_sub(1).min(over);
            out[i] -= cut;
            over -= cut;
        }
    }
    out
}

/// Contextual key hints: (key, action), in priority order.
pub fn hints(app: &App) -> Vec<(&'static str, &'static str)> {
    let id = app.lang == Lang::Id;
    let l = |a: &'static str, b: &'static str| if id { a } else { b };
    if app.input.is_some() {
        return vec![
            ("Enter", l("selesai", "done")),
            ("Esc", l("batal", "cancel")),
            ("↑↓", l("pilih", "select")),
        ];
    }
    match app.overlay {
        Overlay::Palette => {
            return vec![
                ("↑↓", l("pilih", "select")),
                ("Enter", l("buka", "open")),
                ("Esc", l("tutup", "close")),
                (
                    "> @ # :",
                    l("perintah·reciter·surah·ayat", "cmd·reciter·surah·ayah"),
                ),
            ]
        }
        Overlay::Ambient => return vec![("← →", l("volume latar", "background volume"))],
        Overlay::Help => return vec![("Esc", l("tutup", "close")), ("↑↓", l("gulir", "scroll"))],
        Overlay::ThemePicker => {
            return vec![
                ("↑↓", l("pratinjau", "preview")),
                ("Enter", l("simpan", "save")),
                ("Esc", l("batal", "cancel")),
                ("Ctrl+T", l("tema berikutnya", "next theme")),
            ]
        }
        Overlay::Drawer => {
            return vec![
                ("Enter", l("putar", "play")),
                ("x", l("hapus", "remove")),
                ("K/J", l("geser", "move")),
                ("r", l("mode", "mode")),
                ("s", l("acak", "shuffle")),
                ("q", l("tutup", "close")),
            ]
        }
        Overlay::None => {}
    }
    let mut v: Vec<(&'static str, &'static str)> = match app.tab {
        Tab::Home => vec![
            ("←↑↓→", l("pilih", "move")),
            ("Enter", l("buka", "open")),
            ("p", l("putar", "play")),
            ("c", l("lanjutkan", "continue")),
            ("a", l("+antrean", "+queue")),
            ("f", l("favorit", "favorite")),
        ],
        Tab::Reciter | Tab::Surah => {
            if app.cur_focus() == Focus::List {
                let mut v = vec![
                    ("↑↓", l("pilih", "move")),
                    ("Enter", l("buka", "open")),
                    ("/", l("filter", "filter")),
                    ("p", l("putar", "play")),
                ];
                if app.tab == Tab::Reciter {
                    v.push(("g o w", l("grup·negara·riwayat", "group·country·riwayah")));
                } else {
                    v.push(("t", l("baca", "read")));
                }
                v.push(("Tab", l("panel", "pane")));
                v
            } else {
                let mut v = vec![
                    ("Enter", l("putar", "play")),
                    ("a", l("+antrean", "+queue")),
                    ("P", l("putar semua", "play all")),
                    ("x", l("acak", "shuffle")),
                    ("f", l("favorit", "favorite")),
                ];
                if app.tab == Tab::Reciter {
                    v.push(("m", l("riwayat", "riwayah")));
                } else {
                    v.push(("t", l("baca", "read")));
                }
                v.push(("Esc", l("kembali", "back")));
                v
            }
        }
        Tab::Collections => {
            let mut v = vec![("[ ]", l("sub-tab", "sub-tab"))];
            match app.coll_sub {
                COLL_MP3 => {
                    if app.cur_focus() == Focus::List {
                        v.extend([
                            ("Enter", l("pilih qari", "pick reciter")),
                            ("/", l("cari", "search")),
                            (l("spasi", "space"), l("tandai", "mark")),
                            ("d", l("unduh", "download")),
                            ("l", l("lengkap", "complete")),
                        ]);
                    } else {
                        v.extend([
                            ("Enter", l("putar", "play")),
                            (l("spasi", "space"), l("tandai", "mark")),
                            ("e", l("rentang", "range")),
                            ("m", l("moshaf", "moshaf")),
                            ("d", l("unduh", "download")),
                            ("t", l("baca", "read")),
                        ]);
                    }
                }
                COLL_CATALOG => v.extend([("{ }", l("tipe", "type")), ("Enter", l("buka", "open"))]),
                COLL_STORIES => v.extend([("Enter", l("putar", "play")), ("f", l("favorit", "favorite"))]),
                _ => v.extend([
                    ("Enter", l("buka", "open")),
                    ("p", l("putar", "play")),
                    ("a", l("+antrean", "+queue")),
                    ("f", l("favorit", "favorite")),
                ]),
            }
            v
        }
        Tab::Library => {
            let mut v = vec![("[ ]", l("sub-tab", "sub-tab"))];
            match app.lib_sub {
                LIB_LIBRARY => v.extend([
                    ("Enter", l("buka", "open")),
                    ("p", l("putar", "play")),
                    ("f", l("hapus favorit", "unfavorite")),
                ]),
                LIB_QUEUE => v.extend([
                    ("Enter", l("putar", "play")),
                    ("x", l("hapus", "remove")),
                    ("K/J", l("geser", "move")),
                    ("C", l("kosongkan", "clear")),
                ]),
                LIB_DOWNLOADS => v.push(("x", l("hentikan", "stop"))),
                _ => {}
            }
            v
        }
        Tab::Settings => vec![("↑↓", l("pilih", "move")), ("Enter", l("ubah", "change"))],
        Tab::Reading => vec![
            ("j/k", l("gulir", "scroll")),
            ("[ ]", l("ayat", "ayah")),
            ("t", l("tampilan", "display")),
            ("{ }", "surah"),
            ("Esc", l("kembali", "back")),
        ],
        Tab::NowPlaying => vec![
            ("j/k", l("gulir", "scroll")),
            ("[ ]", l("ayat", "ayah")),
            ("t", l("tampilan", "display")),
            ("f", l("ikuti", "follow")),
            ("{ }", "surah"),
            ("Esc", l("kembali", "back")),
        ],
    };
    v.extend([
        (l("spasi", "space"), l("putar/jeda", "play/pause")),
        ("q", l("antrean", "queue")),
        ("n", l("sedang diputar", "now playing")),
        ("Ctrl+P", l("cari", "search")),
        ("Q", l("keluar", "quit")),
    ]);
    v
}

/// Pick the hints that fit in `width` (without the "? help" that is always on the right).
pub fn fit_hints(parts: &[(&'static str, &'static str)], width: usize) -> Vec<(&'static str, &'static str)> {
    let mut used = 0usize;
    let mut out = Vec::new();
    for (k, a) in parts {
        let w = display_width(k) + 1 + display_width(a) + 3;
        if used + w > width {
            break;
        }
        used += w;
        out.push((*k, *a));
    }
    out
}

/// Help layer content: (group title, [(key, action)]).
pub fn full_help(lang: Lang) -> Vec<(&'static str, Vec<(&'static str, &'static str)>)> {
    let id = lang == Lang::Id;
    let l = |a: &'static str, b: &'static str| if id { a } else { b };
    vec![
        (
            l("Navigasi", "Navigation"),
            vec![
                (
                    "1–6 / F1–F6",
                    l(
                        "Beranda · Reciter · Surah · Koleksi · Pustaka · Setelan",
                        "Home · Reciter · Surah · Collections · Library · Settings",
                    ),
                ),
                ("n", l("Sedang diputar", "Now playing")),
                ("q", l("Laci antrean", "Queue drawer")),
                (
                    "Ctrl+P",
                    l(
                        "Palet: cari apa saja (> perintah, @ reciter, # surah, : ayat)",
                        "Palette: search anything (> cmd, @ reciter, # surah, : ayah)",
                    ),
                ),
                ("/", l("Filter daftar ini", "Filter this list")),
                ("Tab / Shift+Tab", l("Pindah panel", "Switch pane")),
                ("Enter / Esc", l("Buka / kembali", "Open / back")),
                (
                    "[ ]",
                    l("Sub-tab (Koleksi, Pustaka)", "Sub-tab (Collections, Library)"),
                ),
                ("L", l("Bahasa Indonesia ↔ English", "Indonesian ↔ English")),
                (
                    "Ctrl+T",
                    l(
                        "Tema berikutnya (langsung disimpan; Setelan › Tema)",
                        "Next theme (saved; Settings › Theme)",
                    ),
                ),
                ("?", l("Bantuan ini", "This help")),
                ("Q / Ctrl+Q / Ctrl+C", l("Keluar", "Quit")),
            ],
        ),
        (
            l("Pemutaran", "Playback"),
            vec![
                (l("Spasi", "Space"), l("Putar / jeda", "Play / pause")),
                (
                    "← →",
                    l("Mundur / maju 10 dtk (Shift: 30)", "Seek −/+10 s (Shift: 30)"),
                ),
                (", .", l("Mundur / maju 10 dtk", "Seek −/+10 s")),
                ("< >", l("Trek sebelumnya / berikutnya", "Previous / next track")),
                ("+ −", "Volume"),
                ("M", l("Bisu / suarakan", "Mute / unmute")),
                ("B", l("Suara latar (mpv)", "Background sounds (mpv)")),
                (
                    "V",
                    l(
                        "Kecepatan 1.0 → 1.25 → 1.5 → 0.75× (mpv)",
                        "Speed 1.0 → 1.25 → 1.5 → 0.75× (mpv)",
                    ),
                ),
                (
                    "T",
                    l(
                        "Timer tidur: mati → 15 → 30 → 60 mnt",
                        "Sleep timer: off → 15 → 30 → 60 min",
                    ),
                ),
                (
                    "r",
                    l(
                        "Mode: Beruntun → Ulang 1 → Mati",
                        "Mode: Continuous → Repeat 1 → Off",
                    ),
                ),
                ("s", l("Acak antrean berikutnya", "Shuffle upcoming")),
                ("S", "Stop"),
            ],
        ),
        (
            l("Daftar", "Lists"),
            vec![
                ("p / P", l("Putar / putar semua", "Play / play all")),
                ("a / A", l("Tambah ke antrean / semua", "Add to queue / all")),
                ("x", l("Putar acak", "Shuffle play")),
                ("f", l("Favorit", "Favorite")),
                ("m", l("Ganti riwayat (reciter)", "Switch riwayah (reciter)")),
                (
                    "g o w",
                    l(
                        "Filter grup / negara / riwayat",
                        "Filter group / country / riwayah",
                    ),
                ),
                (
                    "t",
                    l(
                        "Baca surah (teks saja; Beranda: kartu Baca)",
                        "Read surah (text only; Home: Read card)",
                    ),
                ),
                (
                    "d",
                    l("Beranda: Dengarkan (pilih qari)", "Home: Listen (choose reciter)"),
                ),
                (
                    "d e",
                    l(
                        "MP3Quran: unduh / rentang surah",
                        "MP3Quran: download / surah range",
                    ),
                ),
            ],
        ),
        (
            l("Sedang diputar", "Now playing"),
            vec![
                ("j k PgUp PgDn", l("Gulir bacaan", "Scroll reading")),
                (
                    "[ ]",
                    l(
                        "Ayat sebelumnya / berikutnya (loncat perkiraan)",
                        "Previous / next ayah (estimated seek)",
                    ),
                ),
                ("{ }", l("Surah lain (teks)", "Other surah (text)")),
                ("t", l("Tampilan: Arab · ID · EN", "Display: Arabic · ID · EN")),
                (
                    "f",
                    l(
                        "Ikuti ayat aktif (≈ perkiraan)",
                        "Follow active ayah (≈ estimate)",
                    ),
                ),
            ],
        ),
        (
            l("Tetikus", "Mouse"),
            vec![
                (
                    l("Klik", "Click"),
                    l(
                        "Pilih; klik lagi / ganda untuk buka/putar",
                        "Select; click again / double to open/play",
                    ),
                ),
                (
                    l("Roda", "Wheel"),
                    l(
                        "Gulir daftar di bawah penunjuk (seleksi tetap)",
                        "Scroll list under pointer (selection stays)",
                    ),
                ),
                (l("Seret progres", "Drag progress"), l("Loncat (seek)", "Seek")),
                (
                    l("Shift+seret", "Shift+drag"),
                    l("Pilih teks (terminal)", "Select text (terminal)"),
                ),
            ],
        ),
        (
            l("Tombol media", "Media keys"),
            vec![
                ("Play/Pause", l("Putar / jeda", "Play / pause")),
                (
                    "Next / Prev",
                    l("Trek berikutnya / sebelumnya", "Next / previous track"),
                ),
                ("FF / Rew", l("Maju / mundur 10 dtk", "Seek +/−10 s")),
                ("Vol+ Vol− Mute", l("Volume ±5 · bisu", "Volume ±5 · mute")),
                (
                    "OS",
                    l(
                        "Pusat Kontrol, AirPods, MPRIS, SMTC (Setelan)",
                        "Control Center, AirPods, MPRIS, SMTC (Settings)",
                    ),
                ),
            ],
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_respects_width_and_graphemes() {
        assert_eq!(truncate_ellipsis("hello", 5), "hello");
        assert_eq!(truncate_ellipsis("hello world", 8), "hello w…");
        assert_eq!(display_width(&truncate_ellipsis("hello world", 8)), 8);
        assert_eq!(truncate_ellipsis("abc", 0), "");
        assert_eq!(truncate_ellipsis("abc", 1), "…");
        let ar = "بِسْمِ اللَّهِ";
        let t = truncate_ellipsis(ar, 4);
        assert!(display_width(&t) <= 4);
        assert_eq!(display_width(&pad_to("ab", 5)), 5);
        assert_eq!(pad_left("ab", 4), "  ab");
    }

    #[test]
    fn fit_parts_drops_low_priority() {
        assert_eq!(fit_parts(&["a", "bb", "ccc"], 6, " "), "a bb");
        assert_eq!(fit_parts(&["toolong"], 4, " "), "too…");
    }

    #[test]
    fn chrome_breakpoints() {
        let c = chrome(140, 42);
        assert_eq!((c.player_h, c.nav_h, c.hint_h), (6, 0, 1));
        let c = chrome(64, 30);
        assert_eq!((c.player_h, c.nav_h, c.hint_h), (6, 1, 1));
        let c = chrome(40, 12);
        assert_eq!((c.player_h, c.nav_h, c.hint_h), (1, 0, 0));
        assert!(c.body_h(12) >= 8);
        let c = chrome(100, 20);
        assert_eq!(c.player_h, 5);
        let c = chrome(100, 15);
        assert_eq!(c.player_h, 1);
        assert_eq!(width_class(140), WidthClass::XL);
        assert_eq!(width_class(120), WidthClass::L);
        assert_eq!(width_class(64), WidthClass::M);
        assert_eq!(width_class(40), WidthClass::S);
    }

    #[test]
    fn columns_drop_by_priority_and_fill() {
        let cols = [
            col(4, false, 0),
            col(10, true, 0),
            rcol(8, false, 1),
            col(10, true, 2),
            col(5, false, 3),
        ];
        let w = fit_columns(&cols, 60, 1);
        assert_eq!(w.iter().filter(|x| **x > 0).count(), 5);
        assert_eq!(w.iter().sum::<u16>() + 4, 60);
        let w = fit_columns(&cols, 30, 1);
        assert_eq!(w[4], 0);
        assert_eq!(w[3], 0);
        assert!(w[2] > 0);
        assert!(w.iter().sum::<u16>() <= 30);
        let w = fit_columns(&cols, 10, 1);
        assert_eq!(w[2], 0);
        assert!(w.iter().sum::<u16>() <= 10);
    }

    #[test]
    fn hints_fit() {
        let parts = [("Enter", "open"), ("p", "play"), ("Q", "quit")];
        assert_eq!(fit_hints(&parts, 12).len(), 0);
        assert_eq!(fit_hints(&parts, 14).len(), 1);
        assert_eq!(fit_hints(&parts, 100).len(), 3);
    }
}
