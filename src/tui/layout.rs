//! Responsive layout: width classes, screen chrome, table columns, hints.

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use super::app::{
    App, Focus, Overlay, Tab, COLL_CATALOG, COLL_MP3, COLL_STORIES, LIB_DOWNLOADS, LIB_LIBRARY, LIB_QUEUE,
};
use crate::text::labels::{self, t, Lang};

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
    labels::format(
        "common.resize_terminal",
        lang,
        &[
            ("columns", &MIN_COLS.to_string()),
            ("rows", &MIN_ROWS.to_string()),
        ],
    )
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
    if app.input.is_some() {
        return vec![
            ("Enter", t("hint.done", app.lang)),
            ("Esc", t("hint.cancel", app.lang)),
            ("↑↓", t("hint.select", app.lang)),
        ];
    }
    match app.overlay {
        Overlay::Palette => {
            return vec![
                ("↑↓", t("hint.select", app.lang)),
                ("Enter", t("common.open_lower", app.lang)),
                ("Esc", t("hint.close", app.lang)),
                ("> @ # :", t("hint.palette_types", app.lang)),
            ]
        }
        Overlay::Ambient => return vec![("← →", t("hint.ambient_volume", app.lang))],
        Overlay::Help => {
            return vec![
                ("Esc", t("hint.close", app.lang)),
                ("↑↓", t("hint.scroll", app.lang)),
            ]
        }
        Overlay::ThemePicker => {
            return vec![
                ("↑↓", t("hint.preview", app.lang)),
                ("Enter", t("hint.save", app.lang)),
                ("Esc", t("hint.cancel", app.lang)),
                ("Ctrl+T", t("hint.next_theme", app.lang)),
            ]
        }
        Overlay::Drawer => {
            return vec![
                ("Enter", t("hint.play", app.lang)),
                ("x", t("hint.remove", app.lang)),
                ("K/J", t("hint.move_queue", app.lang)),
                ("r", t("hint.repeat_mode", app.lang)),
                ("s", t("hint.shuffle", app.lang)),
                ("q", t("hint.close", app.lang)),
            ]
        }
        Overlay::None => {}
    }
    let mut v: Vec<(&'static str, &'static str)> = match app.tab {
        Tab::Home => vec![
            ("←↑↓→", t("hint.move_selection", app.lang)),
            ("Enter", t("common.open_lower", app.lang)),
            ("p", t("hint.play", app.lang)),
            ("c", t("hint.continue", app.lang)),
            ("a", t("hint.add_to_queue", app.lang)),
            ("f", t("hint.favorite", app.lang)),
        ],
        Tab::Reciter if app.browsing_mp3() => mp3_hints(app),
        Tab::Reciter | Tab::Surah => {
            if app.cur_focus() == Focus::List {
                let mut v = vec![
                    ("↑↓", t("hint.move_selection", app.lang)),
                    ("Enter", t("common.open_lower", app.lang)),
                    ("/", t("common.filter", app.lang)),
                    ("p", t("hint.play", app.lang)),
                ];
                if app.tab == Tab::Reciter {
                    v.push(("g o w", t("hint.reciter_filters", app.lang)));
                } else {
                    v.push(("t", t("hint.read", app.lang)));
                }
                v.push(("Tab", t("hint.pane", app.lang)));
                v
            } else {
                let mut v = vec![
                    ("Enter", t("hint.play", app.lang)),
                    ("a", t("hint.add_to_queue", app.lang)),
                    ("P", t("hint.play_all", app.lang)),
                    ("x", t("hint.shuffle", app.lang)),
                    ("f", t("hint.favorite", app.lang)),
                ];
                if app.tab == Tab::Reciter {
                    v.push(("m", t("catalog.riwayah_lower", app.lang)));
                } else {
                    v.push(("t", t("hint.read", app.lang)));
                }
                v.push(("Esc", t("hint.back", app.lang)));
                v
            }
        }
        Tab::Collections => {
            let mut v = vec![("[ ]", t("hint.subtab", app.lang))];
            match app.coll_sub {
                COLL_MP3 => v.extend(mp3_hints(app)),
                COLL_CATALOG => v.extend([
                    ("{ }", t("hint.catalog_type", app.lang)),
                    ("Enter", t("common.open_lower", app.lang)),
                ]),
                COLL_STORIES => v.extend([
                    ("Enter", t("hint.play", app.lang)),
                    ("f", t("hint.favorite", app.lang)),
                ]),
                _ => v.extend([
                    ("Enter", t("common.open_lower", app.lang)),
                    ("p", t("hint.play", app.lang)),
                    ("a", t("hint.add_to_queue", app.lang)),
                    ("f", t("hint.favorite", app.lang)),
                ]),
            }
            v
        }
        Tab::Library => {
            let mut v = vec![("[ ]", t("hint.subtab", app.lang))];
            match app.lib_sub {
                LIB_LIBRARY => v.extend([
                    ("Enter", t("common.open_lower", app.lang)),
                    ("p", t("hint.play", app.lang)),
                    ("f", t("hint.unfavorite", app.lang)),
                ]),
                LIB_QUEUE => v.extend([
                    ("Enter", t("hint.play", app.lang)),
                    ("x", t("hint.remove", app.lang)),
                    ("K/J", t("hint.move_queue", app.lang)),
                    ("C", t("hint.clear", app.lang)),
                ]),
                LIB_DOWNLOADS => v.push(("x", t("hint.stop", app.lang))),
                _ => {}
            }
            v
        }
        Tab::Settings => vec![
            ("↑↓", t("hint.move_selection", app.lang)),
            ("Enter", t("common.change", app.lang)),
        ],
        Tab::Reading => vec![
            ("j/k", t("hint.scroll", app.lang)),
            ("[ ]", t("reading.ayah_lower", app.lang)),
            ("t", t("hint.display", app.lang)),
            ("{ }", t("hint.surah", app.lang)),
            ("Esc", t("hint.back", app.lang)),
        ],
        Tab::NowPlaying => vec![
            ("j/k", t("hint.scroll", app.lang)),
            ("[ ]", t("reading.ayah_lower", app.lang)),
            ("t", t("hint.display", app.lang)),
            ("f", t("hint.follow", app.lang)),
            ("{ }", t("hint.surah", app.lang)),
            ("Esc", t("hint.back", app.lang)),
        ],
    };
    v.extend([
        (t("hint.space", app.lang), t("hint.play_pause", app.lang)),
        ("q", t("hint.queue", app.lang)),
        ("n", t("hint.now_playing", app.lang)),
        ("Ctrl+P", t("hint.search", app.lang)),
        ("Q", t("hint.quit", app.lang)),
    ]);
    v
}

fn mp3_hints(app: &App) -> Vec<(&'static str, &'static str)> {
    let lang = app.lang;
    let mut hints = if app.cur_focus() == Focus::List {
        vec![
            ("Enter", t("hint.pick_reciter", lang)),
            ("/", t("hint.search", lang)),
            (t("hint.space", lang), t("hint.mark", lang)),
            ("l", t("catalog.complete_lower", lang)),
        ]
    } else {
        vec![
            ("Enter", t("hint.play", lang)),
            ("t", t("hint.read", lang)),
            (t("hint.space", lang), t("hint.mark", lang)),
            ("e", t("hint.range", lang)),
            ("m", t("hint.moshaf", lang)),
        ]
    };
    if !app.offline {
        hints.push(("d", t("downloads.download_lower", lang)));
    }
    hints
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
    vec![
        (
            t("help.navigation", lang),
            vec![
                ("1–6 / F1–F6", t("help.sections", lang)),
                ("n", t("nav.now_playing", lang)),
                ("q", t("help.queue_drawer", lang)),
                ("Ctrl+P", t("help.palette", lang)),
                ("/", t("help.filter_list", lang)),
                ("Tab / Shift+Tab", t("help.switch_pane", lang)),
                ("Enter / Esc", t("help.open_back", lang)),
                ("[ ]", t("help.subtabs", lang)),
                ("L", t("help.switch_language", lang)),
                ("Ctrl+T", t("help.next_theme", lang)),
                ("?", t("help.this_help", lang)),
                ("Q / Ctrl+Q / Ctrl+C", t("help.quit", lang)),
            ],
        ),
        (
            t("help.playback", lang),
            vec![
                (t("help.space", lang), t("help.play_pause", lang)),
                ("← →", t("help.seek", lang)),
                (", .", t("help.seek_short", lang)),
                ("< >", t("help.previous_next", lang)),
                ("+ −", t("player.volume", lang)),
                ("M", t("help.mute", lang)),
                ("B", t("help.ambient", lang)),
                ("V", t("help.speed", lang)),
                ("T", t("help.sleep", lang)),
                ("r", t("help.repeat", lang)),
                ("s", t("help.shuffle_upcoming", lang)),
                ("S", t("player.stop", lang)),
            ],
        ),
        (
            t("help.lists", lang),
            vec![
                ("p / P", t("help.play_all", lang)),
                ("a / A", t("help.add_to_queue", lang)),
                ("x", t("help.shuffle_play", lang)),
                ("f", t("library.favorite", lang)),
                ("m", t("help.switch_riwayah", lang)),
                ("g o w", t("help.reciter_filters", lang)),
                ("t", t("help.read_surah", lang)),
                ("d", t("help.listen", lang)),
                ("d e", t("help.download_range", lang)),
            ],
        ),
        (
            t("nav.now_playing", lang),
            vec![
                ("j k PgUp PgDn", t("help.scroll_reading", lang)),
                ("[ ]", t("help.seek_ayah", lang)),
                ("{ }", t("help.other_surah", lang)),
                ("t", t("help.display", lang)),
                ("f", t("help.follow_ayah", lang)),
            ],
        ),
        (
            t("settings.mouse", lang),
            vec![
                (t("help.click", lang), t("help.click_select", lang)),
                (t("help.wheel", lang), t("help.wheel_scroll", lang)),
                (t("help.drag_progress", lang), t("help.drag_seek", lang)),
                (t("help.shift_drag", lang), t("help.select_text", lang)),
            ],
        ),
        (
            t("help.media_keys", lang),
            vec![
                ("Play/Pause", t("help.play_pause", lang)),
                ("Next / Prev", t("help.next_previous", lang)),
                ("FF / Rew", t("help.media_seek", lang)),
                ("Vol+ Vol− Mute", t("help.media_volume", lang)),
                ("OS", t("help.media_settings", lang)),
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
