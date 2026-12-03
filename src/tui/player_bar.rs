//! Bilah pemutar bawah "gaya 1": kartu berbingkai bulat dengan identitas dan
//! waktu di garis bingkai, progres sub-sel penuh lebar, kluster kontrol di tengah.
//!
//! Tinggi (lihat `layout::chrome`): 4 baris pada lebar ≥ 100, 3 baris di bawahnya,
//! 1 baris tanpa bingkai pada jendela pendek. Semua warna lewat token
//! [`theme::Theme`] (`bar.*`, `pill.*`, `progress.*`, `badge.*`).

use std::sync::OnceLock;
use std::time::Instant;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use super::app::{App, RepeatMode};
use super::layout::display_width;
use super::mouse::{Ctrl, Hit, Hits};
use super::theme::{self, icon, swatch_style, Icon, Swatch, Theme};
use super::ui::{put, tr, track_title};
use crate::player::engine::PlayState;
use crate::player::sources::Origin;

/// Glif sub-sel progres: indeks = perdelapan sel terisi.
const SUB: [&str; 9] = [" ", "▏", "▎", "▍", "▌", "▋", "▊", "▉", "█"];

/// Keadaan bilah yang digambar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarState {
    /// Belum ada trek di antrean.
    Idle,
    /// Trek dimuat tetapi belum diputar (atau berhenti).
    Ready,
    /// Memutar tetapi aliran belum siap (posisi belum ada / mengisi cache).
    Loading,
    Playing,
    Paused,
    Error,
}

pub fn bar_state(app: &App) -> BarState {
    let st = app.status.as_ref();
    if let Some(s) = st {
        if s.state == PlayState::Error {
            return BarState::Error;
        }
    }
    if app.current_track().is_none() {
        return BarState::Idle;
    }
    match st {
        Some(s) if s.state == PlayState::Playing => {
            if s.buffering || s.position.is_none() {
                BarState::Loading
            } else {
                BarState::Playing
            }
        }
        Some(s) if s.state == PlayState::Paused => BarState::Paused,
        _ => BarState::Ready,
    }
}

fn th() -> &'static Theme {
    theme::current()
}

fn sty(fg: Swatch, bg: Swatch) -> Style {
    swatch_style(fg, Some(bg))
}

/// Waktu ringkas `m:ss` (atau `h:mm:ss`).
fn short_time(secs: Option<f64>) -> String {
    let Some(s) = secs.filter(|s| s.is_finite() && *s >= 0.0) else {
        return "--:--".into();
    };
    let s = s as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

fn remaining(pos: Option<f64>, dur: Option<f64>) -> String {
    match (pos, dur) {
        (Some(p), Some(d)) if d > 0.0 => format!(
            "{}{}",
            if theme::ascii() { "-" } else { "−" },
            short_time(Some((d - p).max(0.0)))
        ),
        _ => "--:--".into(),
    }
}

fn w(s: &str) -> u16 {
    display_width(s) as u16
}

fn loading_icon() -> &'static str {
    if theme::ascii() {
        "*"
    } else {
        "◌"
    }
}

fn approx() -> &'static str {
    if theme::ascii() {
        "~"
    } else {
        "≈"
    }
}

fn phase() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    (START.get_or_init(Instant::now).elapsed().as_millis() / 70) as u64
}

// ---------- pil ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PillKind {
    Normal,
    Active,
    Disabled,
    Danger,
}

fn inside(p: Option<(u16, u16)>, r: Rect) -> bool {
    p.is_some_and(|(x, y)| x >= r.x && x < r.right() && y >= r.y && y < r.bottom())
}

fn pill_w(label: &str) -> u16 {
    w(label) + 2
}

/// Pil " label " (atau "[label]" tanpa latar warna). Kembalikan lebar.
#[allow(clippy::too_many_arguments)]
fn pill(
    buf: &mut Buffer,
    app: &App,
    x: u16,
    y: u16,
    label: &str,
    kind: PillKind,
    hit: Option<Hit>,
    hits: &mut Hits,
) -> u16 {
    let t = th();
    let pw = pill_w(label);
    let r = Rect::new(x, y, pw, 1);
    let rich = theme::rich();
    let pressed = kind != PillKind::Disabled && inside(app.pressed, r);
    let hover = kind != PillKind::Disabled && !pressed && inside(app.hover, r);
    let mut style = match kind {
        PillKind::Normal if pressed => sty(t.text_primary, t.bar.pill_pressed),
        PillKind::Normal if hover => sty(t.text_primary, t.bar.pill_hover),
        PillKind::Normal => sty(t.bar.pill_fg, t.bar.pill_bg),
        PillKind::Active => sty(t.accent_on, t.accent).add_modifier(Modifier::BOLD),
        PillKind::Disabled => sty(t.text_dim, t.bar.bg),
        PillKind::Danger => sty(t.danger_on, t.danger).add_modifier(Modifier::BOLD),
    };
    if !rich && matches!(kind, PillKind::Active | PillKind::Danger) {
        // 16 warna / NO_COLOR: pil aktif = reverse
        style = match kind {
            PillKind::Danger => swatch_style(t.danger, None),
            _ => swatch_style(t.accent, None),
        }
        .add_modifier(Modifier::REVERSED | Modifier::BOLD);
    }
    if hover || (pressed && !rich) {
        style = style.add_modifier(Modifier::UNDERLINED);
    }
    let text = if !rich && matches!(kind, PillKind::Normal | PillKind::Disabled) {
        format!("[{label}]")
    } else {
        format!(" {label} ")
    };
    put(buf, x, y, &text, style, pw);
    if let Some(h) = hit {
        hits.push(r, h);
    }
    pw
}

// ---------- progres ----------

fn progress(
    buf: &mut Buffer,
    x: u16,
    y: u16,
    width: u16,
    ratio: Option<f64>,
    loading: bool,
    hits: &mut Hits,
) {
    if width == 0 {
        return;
    }
    let t = th();
    let rich = theme::rich();
    let ascii = theme::ascii();
    let rest_style = if rich {
        sty(t.bar.progress_track, t.bar.progress_track)
    } else {
        swatch_style(t.text_dim, None)
    };
    let rest = if rich {
        " "
    } else if ascii {
        "-"
    } else {
        "─"
    };
    let done = if ascii { "=" } else { "━" };
    for i in 0..width {
        put(buf, x + i, y, rest, rest_style, 1);
    }
    if loading {
        // bilah tak tentu: blok `info` berjalan di atas jalur
        let blk = (width / 6).clamp(2, 12);
        let span = (width + blk) as u64;
        // mulai sepertiga jalur agar bingkai pertama sudah terlihat bergerak
        let off = ((phase() + (width / 3 + blk) as u64) % span) as i32 - blk as i32;
        for k in 0..blk as i32 {
            let cx = off + k;
            if cx >= 0 && cx < width as i32 {
                let (s, st) = if rich {
                    (" ", sty(t.info, t.info))
                } else {
                    (done, swatch_style(t.info, None))
                };
                put(buf, x + cx as u16, y, s, st, 1);
            }
        }
    } else if let Some(r) = ratio {
        let r = r.clamp(0.0, 1.0);
        if rich {
            let steps = if ascii { 1.0 } else { 8.0 };
            let eighths = ((r * width as f64 * steps).round() * (8.0 / steps)) as u32;
            let full = (eighths / 8) as u16;
            let part = (eighths % 8) as usize;
            for i in 0..full.min(width) {
                put(
                    buf,
                    x + i,
                    y,
                    " ",
                    sty(t.bar.progress_fill, t.bar.progress_fill),
                    1,
                );
            }
            if part > 0 && full < width {
                put(
                    buf,
                    x + full,
                    y,
                    SUB[part],
                    sty(t.bar.progress_fill, t.bar.progress_track),
                    1,
                );
            }
        } else {
            let n = (r * width as f64).round() as u16;
            for i in 0..n.min(width) {
                put(buf, x + i, y, done, swatch_style(t.bar.progress_fill, None), 1);
            }
        }
    }
    hits.push(Rect::new(x, y, width, 1), Hit::Progress);
}

// ---------- volume ----------

fn volume_label(app: &App) -> String {
    let st = app.status.as_ref();
    if st.is_some_and(|s| s.muted) {
        tr(app.lang, "bisu", "muted").into()
    } else {
        st.map(|s| s.volume).unwrap_or(70).to_string()
    }
}

fn volume_w(app: &App, segs: u16) -> u16 {
    1 + 1 + if segs > 0 { segs + 1 } else { 0 } + w(&volume_label(app))
}

/// `−`/`⨯` + segmen + angka/`bisu`. Kembalikan lebar.
fn volume(buf: &mut Buffer, app: &App, x: u16, y: u16, segs: u16, hits: &mut Hits) -> u16 {
    let t = th();
    let bg = t.bar.bg;
    let muted = app.status.as_ref().is_some_and(|s| s.muted);
    let vol = app.status.as_ref().map(|s| s.volume).unwrap_or(70) as u16;
    let mut cx = x;
    if muted {
        put(
            buf,
            cx,
            y,
            if theme::ascii() { "x" } else { "⨯" },
            sty(t.danger, bg).add_modifier(Modifier::BOLD),
            1,
        );
        hits.push(Rect::new(cx, y, 1, 1), Hit::Ctrl(Ctrl::Mute));
    } else {
        put(
            buf,
            cx,
            y,
            if theme::ascii() { "-" } else { "−" },
            sty(t.text_secondary, bg),
            1,
        );
        hits.push(Rect::new(cx, y, 1, 1), Hit::Ctrl(Ctrl::VolDown));
    }
    cx += 2;
    if segs > 0 {
        let on = if muted { 0 } else { (vol * segs + 50) / 100 };
        let rich = theme::rich();
        for i in 0..segs {
            let (s, st) = match (rich, i < on) {
                (true, true) => (" ", sty(t.bar.progress_fill, t.bar.progress_fill)),
                (true, false) => (" ", sty(t.bar.progress_track, t.bar.progress_track)),
                (false, true) => (icon(Icon::VolOn), swatch_style(t.bar.progress_fill, None)),
                (false, false) => (icon(Icon::VolOff), swatch_style(t.text_dim, None)),
            };
            put(buf, cx + i, y, s, st, 1);
        }
        hits.push(Rect::new(cx, y, segs, 1), Hit::Volume { max: segs });
        cx += segs + 1;
    }
    let label = volume_label(app);
    let lw = w(&label);
    let ls = if muted {
        sty(t.danger, bg).add_modifier(Modifier::BOLD)
    } else {
        sty(t.text_secondary, bg)
    };
    put(buf, cx, y, &label, ls, lw);
    hits.push(Rect::new(cx, y, lw, 1), Hit::Ctrl(Ctrl::Mute));
    cx + lw - x
}

// ---------- kontrol ----------

struct Btn {
    label: String,
    kind: PillKind,
    ctrl: Ctrl,
}

fn transport(app: &App, state: BarState, full: bool) -> Vec<Btn> {
    let has = app.queue_len() > 0;
    let dim = |k: PillKind| if has { k } else { PillKind::Disabled };
    let live = |k: PillKind| {
        if state == BarState::Loading {
            PillKind::Disabled
        } else {
            dim(k)
        }
    };
    let play = if matches!(state, BarState::Playing | BarState::Loading) {
        icon(Icon::Pause)
    } else {
        icon(Icon::Play)
    };
    let mut v = Vec::new();
    if full {
        v.push(Btn {
            label: icon(Icon::Shuffle).into(),
            kind: dim(PillKind::Normal),
            ctrl: Ctrl::Shuffle,
        });
    }
    v.push(Btn {
        label: icon(Icon::Prev).into(),
        kind: live(PillKind::Normal),
        ctrl: Ctrl::Prev,
    });
    v.push(Btn {
        label: play.into(),
        kind: if state == BarState::Loading {
            PillKind::Disabled
        } else {
            dim(PillKind::Active)
        },
        ctrl: Ctrl::Play,
    });
    v.push(Btn {
        label: icon(Icon::Next).into(),
        kind: live(PillKind::Normal),
        ctrl: Ctrl::Next,
    });
    if full {
        let one = app.repeat_mode() == RepeatMode::RepeatOne;
        v.push(Btn {
            label: if one {
                format!("{}1", icon(Icon::Repeat))
            } else {
                icon(Icon::Repeat).into()
            },
            kind: if one {
                PillKind::Active
            } else {
                dim(PillKind::Normal)
            },
            ctrl: Ctrl::Repeat,
        });
    }
    v
}

fn btns_w(v: &[Btn]) -> u16 {
    v.iter().map(|b| pill_w(&b.label)).sum::<u16>() + v.len().saturating_sub(1) as u16
}

fn draw_btns(buf: &mut Buffer, app: &App, x: u16, y: u16, v: &[Btn], hits: &mut Hits) -> u16 {
    let mut cx = x;
    for (i, b) in v.iter().enumerate() {
        if i > 0 {
            cx += 1;
        }
        cx += pill(buf, app, cx, y, &b.label, b.kind, Some(Hit::Ctrl(b.ctrl)), hits);
    }
    cx - x
}

fn speed_label(s: f64) -> String {
    let t = format!("{s:.2}");
    let t = t.trim_end_matches('0');
    let t = if t.ends_with('.') {
        format!("{t}0")
    } else {
        t.to_string()
    };
    format!("{t}×")
}

/// Chip mode/kecepatan/tidur (hanya yang berfungsi).
fn chips(app: &App) -> Vec<Btn> {
    let mut v = Vec::new();
    let (mode, active) = match app.repeat_mode() {
        RepeatMode::Continuous => (tr(app.lang, "Beruntun", "Continuous"), true),
        RepeatMode::RepeatOne => (tr(app.lang, "Ulang 1", "Repeat 1"), true),
        RepeatMode::Off => (tr(app.lang, "Ulang mati", "Repeat off"), false),
    };
    v.push(Btn {
        label: mode.into(),
        kind: if active {
            PillKind::Active
        } else {
            PillKind::Normal
        },
        ctrl: Ctrl::Repeat,
    });
    if let Some(st) = app
        .status
        .as_ref()
        .filter(|s| s.backend.as_deref() == Some("mpv"))
    {
        v.push(Btn {
            label: speed_label(st.speed),
            kind: if (st.speed - 1.0).abs() > 1e-6 {
                PillKind::Active
            } else {
                PillKind::Normal
            },
            ctrl: Ctrl::Speed,
        });
    }
    let sleep = app.sleep_remaining_mins();
    v.push(Btn {
        label: match sleep {
            Some(m) => format!("{} {m}m", tr(app.lang, "tidur", "sleep")),
            None => tr(app.lang, "tidur", "sleep").into(),
        },
        kind: if sleep.is_some() {
            PillKind::Active
        } else {
            PillKind::Normal
        },
        ctrl: Ctrl::Sleep,
    });
    v
}

// ---------- garis bingkai ----------

type Spans = Vec<(String, Style)>;

struct Item {
    alts: Vec<Spans>,
    pick: usize,
    /// Prioritas buang: makin besar makin dulu dibuang. 0 = wajib.
    prio: u8,
    right: bool,
    pill_bg: Option<Swatch>,
    hit: Option<Hit>,
    id: &'static str,
}

impl Item {
    fn text_w(&self) -> u16 {
        self.alts[self.pick].iter().map(|(s, _)| w(s)).sum()
    }
    fn width(&self) -> u16 {
        self.text_w() + 2
    }
}

fn spans(s: impl Into<String>, st: Style) -> Spans {
    vec![(s.into(), st)]
}

/// Susun item di garis bingkai `y` antara `x0..x1` (eksklusif, tanpa sudut).
/// Kembalikan id item yang tergambar.
fn border_items(
    buf: &mut Buffer,
    y: u16,
    x0: u16,
    x1: u16,
    mut items: Vec<Item>,
    hits: &mut Hits,
) -> Vec<&'static str> {
    let avail = x1.saturating_sub(x0);
    let need = |items: &[Item]| -> u16 {
        if items.is_empty() {
            return 0;
        }
        2 + items.iter().map(Item::width).sum::<u16>() + items.len() as u16 - 1
    };
    loop {
        if need(&items) <= avail {
            break;
        }
        // item tak wajib dengan prioritas terbesar: pendekkan, lalu buang
        let Some(i) = items
            .iter()
            .enumerate()
            .filter(|(_, it)| it.prio > 0 || it.pick + 1 < it.alts.len())
            .max_by_key(|(i, it)| (it.prio, *i))
            .map(|(i, _)| i)
        else {
            break;
        };
        if items[i].pick + 1 < items[i].alts.len() {
            items[i].pick += 1;
        } else {
            items.remove(i);
        }
    }
    let rich = theme::rich();
    let draw = |buf: &mut Buffer, x: u16, it: &Item, maxw: u16, hits: &mut Hits| {
        let iw = it.width().min(maxw);
        if iw < 3 {
            return;
        }
        let bracket = it.pill_bg.is_some() && !rich;
        let edge = match it.pill_bg {
            Some(bg) if rich => swatch_style(th().text_primary, Some(bg)),
            _ => swatch_style(th().bar.border, Some(th().bar.bg)),
        };
        put(buf, x, y, if bracket { "[" } else { " " }, edge, 1);
        let mut cx = x + 1;
        let lim = x + iw - 1;
        for (s, st) in &it.alts[it.pick] {
            if cx >= lim {
                break;
            }
            cx += put(buf, cx, y, s, *st, lim - cx);
        }
        while cx < lim {
            put(buf, cx, y, " ", edge, 1);
            cx += 1;
        }
        put(buf, lim, y, if bracket { "]" } else { " " }, edge, 1);
        if let Some(h) = &it.hit {
            hits.push(Rect::new(x, y, iw, 1), h.clone());
        }
    };
    let mut drawn = Vec::new();
    // kiri
    let mut x = x0 + 1;
    let lefts: Vec<&Item> = items.iter().filter(|i| !i.right).collect();
    let rights: Vec<&Item> = items.iter().filter(|i| i.right).collect();
    let rights_w: u16 = rights.iter().map(|i| i.width() + 1).sum();
    let left_lim = x1.saturating_sub(rights_w + 1);
    for it in lefts {
        if x >= left_lim {
            break;
        }
        draw(buf, x, it, left_lim - x, hits);
        drawn.push(it.id);
        x += it.width() + 1;
    }
    let mut rx = x1.saturating_sub(1);
    for it in rights.into_iter().rev() {
        let iw = it.width();
        if rx < x0 + iw {
            break;
        }
        rx -= iw;
        draw(buf, rx, it, iw, hits);
        drawn.push(it.id);
        rx = rx.saturating_sub(1);
    }
    drawn
}

fn frame(buf: &mut Buffer, card: Rect, border: Style) {
    let a = theme::ascii();
    let (tl, tr_, bl, br, h, v) = if a {
        ("+", "+", "+", "+", "-", "|")
    } else {
        ("╭", "╮", "╰", "╯", "─", "│")
    };
    let top = card.y;
    let bot = card.bottom() - 1;
    for x in card.x..card.right() {
        put(buf, x, top, h, border, 1);
        put(buf, x, bot, h, border, 1);
    }
    put(buf, card.x, top, tl, border, 1);
    put(buf, card.right() - 1, top, tr_, border, 1);
    put(buf, card.x, bot, bl, border, 1);
    put(buf, card.right() - 1, bot, br, border, 1);
    for y in top + 1..bot {
        put(buf, card.x, y, v, border, 1);
        put(buf, card.right() - 1, y, v, border, 1);
    }
}

// ---------- isi bingkai atas ----------

fn top_items(app: &App, state: BarState, compact: bool) -> Vec<Item> {
    let t = th();
    let bg = t.bar.bg;
    let lang = app.lang;
    let mut items = Vec::new();
    let title_st = sty(t.text_primary, bg).add_modifier(Modifier::BOLD);
    let icon_st = sty(t.accent, bg);
    let mk = |alts: Vec<Spans>, prio: u8, right: bool, id: &'static str| Item {
        alts,
        pick: 0,
        prio,
        right,
        pill_bg: None,
        hit: None,
        id,
    };
    match (state, track_title(app)) {
        (BarState::Idle, _) | (_, None) => {
            let mut it = mk(
                vec![spans(
                    format!("{} {}", icon(Icon::Note), tr(lang, "Pemutar", "Player")),
                    title_st,
                )],
                0,
                false,
                "title",
            );
            it.hit = Some(Hit::NowPlaying);
            items.push(it);
            if state != BarState::Error {
                items.push(mk(
                    vec![
                        spans(
                            tr(
                                lang,
                                "Belum ada yang diputar · Pilih reciter, lalu Enter",
                                "Nothing playing · Pick a reciter, then Enter",
                            ),
                            sty(t.text_dim, bg),
                        ),
                        spans(
                            tr(lang, "Pilih reciter, lalu Enter", "Pick a reciter, then Enter"),
                            sty(t.text_dim, bg),
                        ),
                    ],
                    3,
                    false,
                    "hint",
                ));
            }
        }
        (_, Some((title, ar, _))) => {
            let ic = if state == BarState::Playing {
                icon(Icon::Eq)
            } else {
                icon(Icon::Note)
            };
            let mut sp: Spans = vec![(format!("{ic} "), icon_st), (title.clone(), title_st)];
            if state == BarState::Paused {
                sp.push((format!(" · {}", tr(lang, "jeda", "paused")), sty(t.warn, bg)));
            }
            let mut it = mk(
                vec![sp, vec![(format!("{ic} "), icon_st), (title, title_st)]],
                0,
                false,
                "title",
            );
            it.hit = Some(Hit::NowPlaying);
            items.push(it);
            if !ar.is_empty() {
                items.push(mk(vec![spans(ar, sty(t.accent2, bg))], 3, false, "arabic"));
            }
            if !compact {
                if let Some(tk) = app.current_track() {
                    let riw = if !tk.riwayah.is_empty() {
                        &tk.riwayah
                    } else {
                        &tk.moshaf_name
                    };
                    let full = if riw.is_empty() {
                        tk.reciter_name.clone()
                    } else {
                        format!("{} · {riw}", tk.reciter_name)
                    };
                    items.push(mk(
                        vec![
                            spans(full, sty(t.text_secondary, bg)),
                            spans(tk.reciter_name.clone(), sty(t.text_secondary, bg)),
                        ],
                        4,
                        false,
                        "reciter",
                    ));
                }
            }
        }
    }
    if let Some(tk) = app.current_track() {
        match tk.origin {
            Origin::Quranify => {
                let fg = sty(t.bar.badge_stream_fg, t.bar.badge_stream_bg);
                let cloud = if theme::ascii() { "~" } else { "☁" };
                let mut alts = vec![
                    spans(
                        format!(
                            "{cloud} {}",
                            tr(
                                lang,
                                "aliran Quranify · tidak diunduh",
                                "Quranify stream · not downloaded"
                            )
                        ),
                        fg,
                    ),
                    spans(
                        format!(
                            "{cloud} {}",
                            tr(lang, "aliran · tidak diunduh", "stream · not saved")
                        ),
                        fg,
                    ),
                    spans(format!("{cloud} {}", tr(lang, "aliran", "stream")), fg),
                ];
                if compact {
                    alts.drain(..1);
                }
                // 3 baris: lencana pindah ke bingkai bawah lebih dulu
                let mut it = mk(alts, if compact { 5 } else { 2 }, true, "badge");
                it.pill_bg = Some(t.bar.badge_stream_bg);
                items.push(it);
            }
            Origin::Stream => items.push(mk(
                vec![spans(
                    tr(lang, "aliran MP3Quran", "MP3Quran stream"),
                    sty(t.text_dim, bg),
                )],
                2,
                true,
                "badge",
            )),
            Origin::Local => items.push(mk(
                vec![spans(tr(lang, "⤓ lokal", "⤓ local"), sty(t.text_dim, bg))],
                2,
                true,
                "badge",
            )),
        }
    }
    if let Some(ind) = ayah(app) {
        items.push(mk(
            vec![
                spans(
                    format!("{} {} {}", approx(), tr(lang, "ayat", "ayah"), ind),
                    sty(t.accent2, bg),
                ),
                spans(format!("{} {ind}", approx()), sty(t.accent2, bg)),
            ],
            3,
            true,
            "ayah",
        ));
    }
    let mut q = mk(
        vec![spans(
            format!("{} {}", icon(Icon::Queue), app.queue_len()),
            sty(t.bar.badge_queue_fg, t.bar.badge_queue_bg),
        )],
        0,
        true,
        "queue",
    );
    q.pill_bg = Some(t.bar.badge_queue_bg);
    q.hit = Some(Hit::Ctrl(Ctrl::Queue));
    items.push(q);
    items
}

fn ayah(app: &App) -> Option<String> {
    let tk = app.current_track()?;
    let v = app.verses_for(tk.surah)?;
    let st = app.status.as_ref()?;
    let i = super::app::estimate_ayah(v, tk.surah, st.position?, st.duration?)?;
    Some(format!("{}/{}", i + 1, v.len()))
}

fn error_text(app: &App) -> (String, String) {
    let msg = app
        .status
        .as_ref()
        .and_then(|s| s.error.clone())
        .unwrap_or_else(|| tr(app.lang, "Pemutar gagal", "Playback failed").into());
    let mut lines = msg.lines().map(str::trim).filter(|l| !l.is_empty());
    let first = lines.next().unwrap_or_default().to_string();
    let rest = lines.collect::<Vec<_>>().join(" ");
    (first, rest)
}

// ---------- gambar ----------

pub fn draw(buf: &mut Buffer, app: &App, r: Rect, hits: &mut Hits) {
    if r.height == 0 || r.width == 0 {
        return;
    }
    let t = th();
    super::ui::fill(buf, r, swatch_style(t.text_primary, Some(t.app_bg)));
    let state = bar_state(app);
    if r.height < 3 {
        draw_line(buf, app, r, state, hits);
        return;
    }
    let inset = u16::from(r.width >= 44);
    let card = Rect::new(r.x + inset, r.y, r.width - 2 * inset, r.height);
    super::ui::fill(buf, card, sty(t.text_primary, t.bar.bg));
    if inset > 0 && theme::rich() && !theme::ascii() {
        let sx = card.right();
        for y in r.y + 1..r.bottom() {
            put(buf, sx, y, "▄", sty(t.bar.shadow, t.app_bg), 1);
        }
    }
    let border = if state == BarState::Error {
        sty(t.danger, t.bar.bg)
    } else {
        sty(t.bar.border, t.bar.bg)
    };
    frame(buf, card, border);
    let compact = r.height < 4;
    let x0 = card.x + 1;
    let x1 = card.right() - 1;
    let drawn = border_items(buf, card.y, x0, x1, top_items(app, state, compact), hits);
    let inner = Rect::new(
        card.x + 2,
        card.y + 1,
        card.width.saturating_sub(4),
        card.height - 2,
    );
    let bot = card.bottom() - 1;
    let st = app.status.as_ref();
    let (pos, dur) = (st.and_then(|s| s.position), st.and_then(|s| s.duration));
    let ratio = match (pos, dur) {
        (Some(p), Some(d)) if d > 0.0 => Some(p / d),
        _ => None,
    };
    let loading = state == BarState::Loading;
    if compact {
        draw_compact(buf, app, inner, state, pos, dur, ratio, hits);
        // bingkai bawah: lencana bila tidak muat di atas
        if !drawn.contains(&"badge") && state != BarState::Error {
            let items: Vec<Item> = top_items(app, state, true)
                .into_iter()
                .filter(|i| i.id == "badge")
                .map(|mut i| {
                    i.right = false;
                    i
                })
                .collect();
            border_items(buf, bot, x0, x1, items, hits);
        }
        return;
    }
    // 4 baris
    let y1 = inner.y;
    let y2 = inner.y + 1;
    if state == BarState::Error {
        let (first, rest) = error_text(app);
        let ds = sty(t.danger, t.bar.bg).add_modifier(Modifier::BOLD);
        put(buf, inner.x, y1, &format!("! {first}"), ds, inner.width);
        let label = tr(app.lang, "coba lagi", "retry");
        let pw = pill_w(label);
        let px = inner.right().saturating_sub(pw);
        put(
            buf,
            inner.x,
            y2,
            &rest,
            sty(t.text_secondary, t.bar.bg),
            px.saturating_sub(inner.x + 2),
        );
        pill(
            buf,
            app,
            px,
            y2,
            label,
            PillKind::Danger,
            Some(Hit::Ctrl(Ctrl::Retry)),
            hits,
        );
        return;
    }
    progress(buf, inner.x, y1, inner.width, ratio, loading, hits);
    draw_cluster(buf, app, inner, y2, state, hits);
    // waktu di bingkai bawah
    let bs = sty(t.text_secondary, t.bar.bg);
    let left = if loading {
        format!(
            "{} {}",
            loading_icon(),
            tr(app.lang, "memuat aliran…", "loading stream…")
        )
    } else {
        short_time(pos.or(if state == BarState::Idle { None } else { Some(0.0) }))
    };
    let lst = if loading { sty(t.info, t.bar.bg) } else { bs };
    let lw = w(&left);
    put(buf, x0 + 1, bot, &format!(" {left} "), lst, lw + 2);
    let right = remaining(pos, dur);
    let rw = w(&right) + 2;
    if x0 + lw + 4 + rw < x1 {
        put(buf, x1 - 1 - rw, bot, &format!(" {right} "), bs, rw);
    }
}

fn draw_cluster(buf: &mut Buffer, app: &App, inner: Rect, y: u16, state: BarState, hits: &mut Hits) {
    let mut full = true;
    let mut segs: u16 = 6;
    let mut show_vol = true;
    let mut ch = chips(app);
    let gap = 3u16;
    loop {
        let tw = btns_w(&transport(app, state, full));
        let vw = if show_vol { gap + volume_w(app, segs) } else { 0 };
        let cw = if ch.is_empty() { 0 } else { gap + btns_w(&ch) };
        if tw + vw + cw <= inner.width {
            break;
        }
        if ch.len() > 1 {
            ch.pop();
        } else if !ch.is_empty() {
            ch.clear();
        } else if segs > 3 {
            segs = 3;
        } else if segs > 0 {
            segs = 0;
        } else if full {
            full = false;
        } else if show_vol {
            show_vol = false;
        } else {
            break;
        }
    }
    let tb = transport(app, state, full);
    let total = btns_w(&tb)
        + if show_vol { gap + volume_w(app, segs) } else { 0 }
        + if ch.is_empty() { 0 } else { gap + btns_w(&ch) };
    let mut x = inner.x + inner.width.saturating_sub(total) / 2;
    x += draw_btns(buf, app, x, y, &tb, hits);
    if show_vol {
        x += gap;
        x += volume(buf, app, x, y, segs, hits);
    }
    if !ch.is_empty() {
        x += gap;
        draw_btns(buf, app, x, y, &ch, hits);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_compact(
    buf: &mut Buffer,
    app: &App,
    inner: Rect,
    state: BarState,
    pos: Option<f64>,
    dur: Option<f64>,
    ratio: Option<f64>,
    hits: &mut Hits,
) {
    let t = th();
    let y = inner.y;
    if state == BarState::Error {
        let (first, _) = error_text(app);
        let label = tr(app.lang, "coba lagi", "retry");
        let pw = pill_w(label);
        let px = inner.right().saturating_sub(pw);
        put(
            buf,
            inner.x,
            y,
            &format!("! {first}"),
            sty(t.danger, t.bar.bg).add_modifier(Modifier::BOLD),
            px.saturating_sub(inner.x + 1),
        );
        pill(
            buf,
            app,
            px,
            y,
            label,
            PillKind::Danger,
            Some(Hit::Ctrl(Ctrl::Retry)),
            hits,
        );
        return;
    }
    let loading = state == BarState::Loading;
    let tb = transport(app, state, false);
    let tw = btns_w(&tb);
    let t0 = if loading {
        loading_icon().to_string()
    } else {
        short_time(pos.or(if state == BarState::Idle { None } else { Some(0.0) }))
    };
    let t1 = remaining(pos, dur);
    let (mut show_vol, mut show_t1, mut show_t0) = (true, true, true);
    let mut segs: u16 = 4;
    let min_prog = 6u16;
    let prog_w = |show_vol: bool, segs: u16, show_t0: bool, show_t1: bool| -> i32 {
        inner.width as i32
            - tw as i32
            - 2
            - if show_vol {
                volume_w(app, segs) as i32 + 2
            } else {
                0
            }
            - if show_t0 { w(&t0) as i32 + 1 } else { 0 }
            - if show_t1 { w(&t1) as i32 + 1 } else { 0 }
    };
    while prog_w(show_vol, segs, show_t0, show_t1) < min_prog as i32 {
        if segs > 0 {
            segs = 0;
        } else if show_vol {
            show_vol = false;
        } else if show_t1 {
            show_t1 = false;
        } else if show_t0 {
            show_t0 = false;
        } else {
            break;
        }
    }
    let pw = prog_w(show_vol, segs, show_t0, show_t1).max(0) as u16;
    let ts = if loading {
        sty(t.info, t.bar.bg)
    } else {
        sty(t.text_secondary, t.bar.bg)
    };
    let mut x = inner.x;
    if show_t0 {
        x += put(buf, x, y, &t0, ts, w(&t0)) + 1;
    }
    progress(buf, x, y, pw, ratio, loading, hits);
    x += pw;
    if show_t1 {
        x += 1;
        x += put(buf, x, y, &t1, sty(t.text_secondary, t.bar.bg), w(&t1));
    }
    x += 2;
    x += draw_btns(buf, app, x, y, &tb, hits);
    if show_vol {
        x += 2;
        volume(buf, app, x, y, segs, hits);
    }
}

/// Satu baris tanpa bingkai (jendela pendek).
fn draw_line(buf: &mut Buffer, app: &App, r: Rect, state: BarState, hits: &mut Hits) {
    let t = th();
    let bg = t.bar.bg;
    super::ui::fill(buf, r, sty(t.text_primary, bg));
    let y = r.y;
    let q = format!("{} {}", icon(Icon::Queue), app.queue_len());
    let qw = pill_w(&q);
    let tb = transport(app, state, false);
    let tw = btns_w(&tb);
    let right_w = tw + 1 + qw + 1;
    let cx = r.right().saturating_sub(right_w);
    let title_w = cx.saturating_sub(r.x + 2);
    let (title, extra) = match (state, track_title(app)) {
        (BarState::Error, _) => (format!("! {}", error_text(app).0), String::new()),
        (_, Some((title, _, _))) => {
            let ex = match state {
                BarState::Loading => format!("{} {}", loading_icon(), tr(app.lang, "memuat…", "loading…")),
                BarState::Paused => tr(app.lang, "jeda", "paused").into(),
                _ => short_time(app.status.as_ref().and_then(|s| s.position)),
            };
            (format!("{} {title}", icon(Icon::Note)), ex)
        }
        _ => (
            tr(app.lang, "Belum ada yang diputar", "Nothing playing").into(),
            String::new(),
        ),
    };
    let ts = match state {
        BarState::Error => sty(t.danger, bg).add_modifier(Modifier::BOLD),
        BarState::Idle => sty(t.text_dim, bg),
        _ => sty(t.text_primary, bg).add_modifier(Modifier::BOLD),
    };
    let tw_ = put(buf, r.x + 1, y, &title, ts, title_w);
    let rest = title_w.saturating_sub(tw_ + 1);
    if rest > 5 && !extra.is_empty() {
        put(buf, r.x + 2 + tw_, y, &extra, sty(t.text_secondary, bg), rest);
    }
    hits.push(Rect::new(r.x, y, title_w + 1, 1), Hit::NowPlaying);
    if r.width < right_w + 4 {
        return;
    }
    let mut x = cx + draw_btns(buf, app, cx, y, &tb, hits) + 1;
    let qs = sty(t.bar.badge_queue_fg, t.bar.badge_queue_bg);
    x += put(buf, x, y, &format!(" {q} "), qs, qw);
    hits.push(Rect::new(x - qw, y, qw, 1), Hit::Ctrl(Ctrl::Queue));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_and_speed_labels() {
        assert_eq!(short_time(Some(21.4)), "0:21");
        assert_eq!(short_time(Some(3725.0)), "1:02:05");
        assert_eq!(short_time(None), "--:--");
        assert_eq!(remaining(Some(21.0), Some(55.0)), "−0:34");
        assert_eq!(speed_label(1.0), "1.0×");
        assert_eq!(speed_label(1.25), "1.25×");
        assert_eq!(speed_label(0.75), "0.75×");
        assert_eq!(speed_label(1.5), "1.5×");
    }
}
