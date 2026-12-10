//! Bottom player bar — a "control island" card (variant E) inside a rounded
//! style-1 frame with a status title on the top border.
//!
//! ```text
//! ╭─ ▶ Now playing ────────────────────────────────────────────╮
//! │  1 Al-Fatihah  الفاتحة        Continuous  1.0×  sleep  − ▓▓░ 75 │
//! │                      ⇄   ‹‹   ❚❚   ››   ↻                       │
//! │    0:21 ▓▓▓▓▓▓▓▓▓▓▓▓░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░  −0:34   │
//! │  The Opening · Mecca · 7 ayahs · ≈ ayah 4/7 · Yasser  ☁ stream  ≡ 1/5 │
//! ╰─────────────────────────────────────────────────────────────╯
//! ```
//!
//! Height (see `layout::chrome`): 6 rows (2 border + 4 content) at height ≥ 24,
//! 5 rows (3 content: identity, controls, progress) at 16–23, and 1 borderless
//! row below 16. 2 columns of padding inside the frame; transport always
//! centered in the card; full-width progress with fixed-width times; details
//! (meta, stream badge, queue position) stay inside the card — the frame only
//! carries a short status title. Every color goes through [`theme::Theme`] tokens
//! (`bar.*`, `pill.*`, `progress.*`, `badge.*`).

use std::sync::OnceLock;
use std::time::Instant;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use super::app::{App, RepeatMode};
use super::layout::{display_width, truncate_ellipsis};
use super::mouse::{Ctrl, Hit, Hits};
use super::theme::{self, icon, swatch_style, Icon, Swatch, Theme, Tok};
use super::ui::{put, tr, track_title};
use crate::labels::{t as lbl, Lang};
use crate::player::ambient::Source as AmbientSource;
use crate::player::engine::PlayState;
use crate::player::sources::Origin;
use crate::quranify::catalog;

/// Sub-cell progress glyphs: index = filled eighths of a cell.
const SUB: [&str; 9] = [" ", "▏", "▎", "▍", "▌", "▋", "▊", "▉", "█"];

/// The drawn bar state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarState {
    /// No track in the queue yet.
    Idle,
    /// A track is loaded but not playing yet (or stopped).
    Ready,
    /// Playing but the stream is not ready yet (no position yet / filling the cache).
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

fn th() -> std::sync::Arc<Theme> {
    theme::current()
}

fn sty(fg: Swatch, bg: Swatch) -> Style {
    swatch_style(fg, Some(bg))
}

/// Compact time `m:ss` (or `h:mm:ss`).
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

// ---------- pills ----------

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

/// A " label " pill (or "[label]" without a background color). Returns the width.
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
        PillKind::Normal if pressed => sty(t.get(Tok::Text), t.get(Tok::PillPressed)),
        PillKind::Normal if hover => sty(t.get(Tok::Text), t.get(Tok::PillHover)),
        PillKind::Normal => sty(t.get(Tok::PillFg), t.get(Tok::PillBg)),
        PillKind::Active => sty(t.get(Tok::OnAcc), t.get(Tok::Acc)).add_modifier(Modifier::BOLD),
        PillKind::Disabled => sty(t.get(Tok::Dim), t.get(Tok::BarBg)),
        PillKind::Danger => sty(t.get(Tok::DangerOn), t.get(Tok::Danger)).add_modifier(Modifier::BOLD),
    };
    if !rich && matches!(kind, PillKind::Active | PillKind::Danger) {
        // 16 colors / NO_COLOR: an active pill = reverse
        style = match kind {
            PillKind::Danger => swatch_style(t.get(Tok::Danger), None),
            _ => swatch_style(t.get(Tok::Acc), None),
        }
        .add_modifier(Modifier::REVERSED | Modifier::BOLD);
    }
    // Hover only changes the pill background (no underline). 16 colors /
    // NO_COLOR have no pill background, so a press gets an underline.
    if pressed && !rich {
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

// ---------- progress ----------

/// Sub-cell track (progress and volume share the same track: the `track` background
/// is always visible, so there is no floating `██`).
fn track_bar(buf: &mut Buffer, x: u16, y: u16, width: u16, ratio: Option<f64>, loading: bool) {
    if width == 0 {
        return;
    }
    let t = th();
    let rich = theme::rich();
    let ascii = theme::ascii();
    let rest_style = if rich {
        sty(t.get(Tok::ProgressTrack), t.get(Tok::ProgressTrack))
    } else {
        swatch_style(t.get(Tok::Dim), None)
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
        // indeterminate bar: an `info` block moving over the track
        let blk = (width / 6).clamp(2, 12);
        let span = (width + blk) as u64;
        // start a third of the way in so the first frame already looks like it is moving
        let off = ((phase() + (width / 3 + blk) as u64) % span) as i32 - blk as i32;
        for k in 0..blk as i32 {
            let cx = off + k;
            if cx >= 0 && cx < width as i32 {
                let (s, st) = if rich {
                    (" ", sty(t.get(Tok::Info), t.get(Tok::Info)))
                } else {
                    (done, swatch_style(t.get(Tok::Info), None))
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
                    sty(t.get(Tok::ProgressFill), t.get(Tok::ProgressFill)),
                    1,
                );
            }
            if part > 0 && full < width {
                put(
                    buf,
                    x + full,
                    y,
                    SUB[part],
                    sty(t.get(Tok::ProgressFill), t.get(Tok::ProgressTrack)),
                    1,
                );
            }
        } else {
            let n = (r * width as f64).round() as u16;
            for i in 0..n.min(width) {
                put(
                    buf,
                    x + i,
                    y,
                    done,
                    swatch_style(t.get(Tok::ProgressFill), None),
                    1,
                );
            }
        }
    }
}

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
    track_bar(buf, x, y, width, ratio, loading);
    hits.push(Rect::new(x, y, width, 1), Hit::Progress);
}

/// Full-width progress row: `left time` + track + `right time`, both
/// fixed width (right-aligned in their space) so the track does not shift.
/// Loading: one label left of an indeterminate track, no right time.
#[allow(clippy::too_many_arguments)]
fn progress_row(
    buf: &mut Buffer,
    app: &App,
    r: Rect,
    state: BarState,
    pos: Option<f64>,
    dur: Option<f64>,
    ratio: Option<f64>,
    hits: &mut Hits,
) {
    if r.width == 0 {
        return;
    }
    let t = th();
    let loading = state == BarState::Loading;
    if loading {
        let label = format!(
            "{} {}",
            loading_icon(),
            tr(app.lang, "memuat aliran…", "loading stream…")
        );
        let lw = w(&label).min(r.width.saturating_sub(8));
        put(
            buf,
            r.x,
            r.y,
            &label,
            sty(t.get(Tok::Info), t.get(Tok::BarBg)),
            lw,
        );
        let px = r.x + lw + 1;
        if r.right() > px {
            progress(buf, px, r.y, r.right() - px, None, true, hits);
        }
        return;
    }
    let t0 = short_time(pos.or(if state == BarState::Idle { None } else { Some(0.0) }));
    let t1 = remaining(pos, dur);
    let tw = w(&t0).max(w(&t1)).max(6);
    let ts = sty(t.get(Tok::Text2), t.get(Tok::BarBg));
    let show_times = r.width >= 2 * tw + 2 + 6;
    if !show_times {
        progress(buf, r.x, r.y, r.width, ratio, false, hits);
        return;
    }
    put(buf, r.x + tw - w(&t0), r.y, &t0, ts, w(&t0));
    put(buf, r.right() - w(&t1), r.y, &t1, ts, w(&t1));
    progress(buf, r.x + tw + 1, r.y, r.width - 2 * tw - 2, ratio, false, hits);
}

// ---------- volume ----------

fn volume_label(app: &App) -> String {
    let st = app.status.as_ref();
    if st.is_some_and(|s| s.muted) {
        tr(app.lang, "bisu", "muted").into()
    } else {
        format!("{:>3}", st.map(|s| s.volume).unwrap_or(70))
    }
}

fn volume_label_w(app: &App) -> u16 {
    w(&volume_label(app)).max(3)
}

fn volume_w(app: &App, segs: u16) -> u16 {
    1 + 1 + if segs > 0 { segs + 1 } else { 0 } + volume_label_w(app)
}

/// `−`/`⨯` + continuous track + number/`mute`. Returns the width.
fn volume(buf: &mut Buffer, app: &App, x: u16, y: u16, segs: u16, hits: &mut Hits) -> u16 {
    let t = th();
    let bg = t.get(Tok::BarBg);
    let muted = app.status.as_ref().is_some_and(|s| s.muted);
    let vol = app.status.as_ref().map(|s| s.volume).unwrap_or(70) as f64;
    let mut cx = x;
    if muted {
        put(
            buf,
            cx,
            y,
            if theme::ascii() { "x" } else { "⨯" },
            sty(t.get(Tok::Danger), bg).add_modifier(Modifier::BOLD),
            1,
        );
        hits.push(Rect::new(cx, y, 1, 1), Hit::Ctrl(Ctrl::Mute));
    } else {
        put(
            buf,
            cx,
            y,
            if theme::ascii() { "-" } else { "−" },
            sty(t.get(Tok::Text2), bg),
            1,
        );
        hits.push(Rect::new(cx, y, 1, 1), Hit::Ctrl(Ctrl::VolDown));
    }
    cx += 2;
    if segs > 0 {
        let ratio = if muted { None } else { Some(vol / 100.0) };
        track_bar(buf, cx, y, segs, ratio, false);
        hits.push(Rect::new(cx, y, segs, 1), Hit::Volume { max: segs });
        cx += segs + 1;
    }
    let label = volume_label(app);
    let lw = w(&label);
    let ls = if muted {
        sty(t.get(Tok::Danger), bg).add_modifier(Modifier::BOLD)
    } else {
        sty(t.get(Tok::Text2), bg)
    };
    put(buf, cx, y, &label, ls, lw);
    hits.push(Rect::new(cx, y, lw, 1), Hit::Ctrl(Ctrl::Mute));
    cx + lw - x
}

// ---------- controls ----------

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

fn btns_w(v: &[Btn], gap: u16) -> u16 {
    v.iter().map(|b| pill_w(&b.label)).sum::<u16>() + gap * v.len().saturating_sub(1) as u16
}

fn draw_btns(buf: &mut Buffer, app: &App, x: u16, y: u16, v: &[Btn], gap: u16, hits: &mut Hits) -> u16 {
    let mut cx = x;
    for (i, b) in v.iter().enumerate() {
        if i > 0 {
            cx += gap;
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

fn ambient_chip(app: &App) -> Option<Btn> {
    let ambient = app.ambient_source();
    if ambient.is_none() && app.status.as_ref().and_then(|s| s.backend.as_deref()) != Some("mpv") {
        return None;
    }
    let label = match ambient {
        Some(AmbientSource::Preset(preset)) => preset.label(app.lang == Lang::Id),
        _ => app.ambient_title(),
    };
    Some(Btn {
        label: if ambient.is_some() {
            format!("{label} · {}%", app.ambient_volume())
        } else {
            label.into()
        },
        kind: if ambient.is_some() {
            PillKind::Active
        } else {
            PillKind::Normal
        },
        ctrl: Ctrl::Ambient,
    })
}

/// Mode, speed, sleep timer, and background sound chips.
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
    v.extend(ambient_chip(app));
    v
}

// ---------- frame and status title ----------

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

/// Short status title on the top border: `╭─ ▶ Now playing ───╮`.
/// Status only (not the surah identity); details stay inside the card.
/// On narrow cards (< 52 columns) it is shortened: `▶ Playing`.
fn border_title(app: &App, state: BarState, short: bool) -> (String, Style) {
    let t = th();
    let bg = t.get(Tok::BarBg);
    let lang = app.lang;
    let bold = Modifier::BOLD;
    match state {
        BarState::Playing => (
            format!(
                "{} {}",
                icon(Icon::Play),
                if short {
                    tr(lang, "Diputar", "Playing")
                } else {
                    tr(lang, "Sedang diputar", "Now playing")
                }
            ),
            sty(t.get(Tok::Acc), bg).add_modifier(bold),
        ),
        BarState::Paused => (
            format!(
                "{} {}",
                icon(Icon::Pause),
                if short {
                    tr(lang, "Jeda", "Paused")
                } else {
                    tr(lang, "Dijeda", "Paused")
                }
            ),
            sty(t.get(Tok::Acc), bg).add_modifier(bold),
        ),
        BarState::Loading => (
            format!("{} {}", loading_icon(), tr(lang, "Memuat", "Loading")),
            sty(t.get(Tok::Info), bg).add_modifier(bold),
        ),
        BarState::Error => (
            format!(
                "{} {}",
                if theme::ascii() { "x" } else { "✕" },
                tr(lang, "Galat", "Error")
            ),
            sty(t.get(Tok::Danger), bg).add_modifier(bold),
        ),
        BarState::Idle | BarState::Ready => (
            tr(lang, "Siap", "Ready").to_string(),
            sty(t.get(Tok::Gold), bg).add_modifier(bold),
        ),
    }
}

/// Insert the status title on the top border, left, without overwriting the corner.
fn draw_border_title(buf: &mut Buffer, app: &App, card: Rect, state: BarState, hits: &mut Hits) {
    if card.width < 12 {
        return;
    }
    let avail = card.width.saturating_sub(5); // ╭─ … ─╮ (2 cells of right breathing room)
    let mut pick = None;
    for short in [card.width < 52, true] {
        let (text, st) = border_title(app, state, short);
        let lw = w(&text) + 2; // spaces left and right of the label
        if lw <= avail {
            pick = Some((format!(" {text} "), st, lw));
            break;
        }
    }
    let Some((text, st, lw)) = pick else { return };
    put(buf, card.x + 2, card.y, &text, st, lw);
    hits.push(Rect::new(card.x + 2, card.y, lw, 1), Hit::NowPlaying);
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

/// Queue position/count: `≡ 1/5` (idle: `≡ 0`).
fn queue_label(app: &App) -> String {
    let n = app.queue_len();
    if n == 0 {
        format!("{} 0", icon(Icon::Queue))
    } else {
        let i = app.player.as_ref().map(|c| c.playlist.index).unwrap_or(0);
        format!("{} {}/{n}", icon(Icon::Queue), (i + 1).min(n))
    }
}

fn draw_queue(buf: &mut Buffer, app: &App, right: u16, y: u16, hits: &mut Hits) -> u16 {
    let t = th();
    let q = queue_label(app);
    let qw = pill_w(&q);
    let x = right.saturating_sub(qw);
    let text = if theme::rich() {
        format!(" {q} ")
    } else {
        format!("[{q}]")
    };
    put(
        buf,
        x,
        y,
        &text,
        sty(t.get(Tok::BadgeQueueFg), t.get(Tok::BadgeQueueBg)),
        qw,
    );
    hits.push(Rect::new(x, y, qw, 1), Hit::Ctrl(Ctrl::Queue));
    qw
}

// ---------- stream badge ----------

/// Audio origin badge: text (not a download button). Alternatives from long to short.
fn badge_alts(app: &App) -> (Vec<String>, Option<Swatch>) {
    let t = th();
    let lang = app.lang;
    let Some(tk) = app.current_track() else {
        return (vec![], None);
    };
    match tk.origin {
        Origin::Quranify => {
            let cloud = if theme::ascii() { "~" } else { "☁" };
            (
                vec![
                    format!(
                        "{cloud} {}",
                        tr(
                            lang,
                            "aliran Quranify · tidak diunduh",
                            "Quranify stream · not downloaded"
                        )
                    ),
                    format!(
                        "{cloud} {}",
                        tr(lang, "aliran · tidak diunduh", "stream · not saved")
                    ),
                    format!("{cloud} {}", tr(lang, "aliran", "stream")),
                ],
                Some(t.get(Tok::BadgeStreamBg)),
            )
        }
        Origin::Stream => (
            vec![tr(lang, "aliran MP3Quran", "MP3Quran stream").to_string()],
            None,
        ),
        Origin::Local => (vec![tr(lang, "⤓ lokal", "⤓ local").to_string()], None),
    }
}

/// Draw the badge (the longest alternative that fits in `max_w`). Returns the width.
fn draw_badge(buf: &mut Buffer, app: &App, x: u16, y: u16, max_w: u16, right_align: bool) -> u16 {
    let t = th();
    let (alts, bg) = badge_alts(app);
    for lab in alts {
        let bw = pill_w(&lab);
        if bw > max_w {
            continue;
        }
        let bx = if right_align { x.saturating_sub(bw) } else { x };
        match bg {
            Some(bgc) => {
                put(
                    buf,
                    bx,
                    y,
                    &format!(" {lab} "),
                    sty(t.get(Tok::BadgeStreamFg), bgc),
                    bw,
                );
            }
            None => {
                put(
                    buf,
                    bx,
                    y,
                    &format!(" {lab} "),
                    sty(t.get(Tok::Dim), t.get(Tok::BarBg)),
                    bw,
                );
            }
        }
        return bw;
    }
    0
}

// ---------- meta (bottom row) ----------

struct Part {
    alts: Vec<String>,
    pick: usize,
    /// Drop priority: higher is dropped first.
    prio: u8,
}

const SEP: &str = "  ·  ";

/// Join parts to fit `budget`: low-priority parts are shortened,
/// then dropped whole (never cut in the middle, except the last part).
fn fit_meta(mut parts: Vec<Part>, budget: u16) -> String {
    let joined = |parts: &[Part]| -> String {
        parts
            .iter()
            .map(|p| p.alts[p.pick].as_str())
            .collect::<Vec<_>>()
            .join(SEP)
    };
    loop {
        let s = joined(&parts);
        if w(&s) <= budget || parts.is_empty() {
            break;
        }
        let i = parts
            .iter()
            .enumerate()
            .max_by_key(|(i, p)| (p.prio, *i))
            .map(|(i, _)| i)
            .unwrap();
        if parts[i].pick + 1 < parts[i].alts.len() {
            parts[i].pick += 1;
        } else if parts.len() > 1 {
            parts.remove(i);
        } else {
            break;
        }
    }
    truncate_ellipsis(&joined(&parts), budget as usize)
}

fn meta_parts(app: &App, state: BarState, inner_w: u16) -> Vec<Part> {
    let lang = app.lang;
    if state == BarState::Idle {
        return vec![Part {
            alts: vec![
                tr(
                    lang,
                    "Belum ada yang diputar · Pilih reciter, lalu Enter",
                    "Nothing playing · Pick a reciter, then Enter",
                )
                .into(),
                tr(lang, "Pilih reciter, lalu Enter", "Pick a reciter, then Enter").into(),
            ],
            pick: 0,
            prio: 1,
        }];
    }
    let Some(tk) = app.current_track() else {
        return vec![];
    };
    let mut parts = Vec::new();
    if inner_w >= 90 {
        if let Some(s) = catalog().surah(tk.surah) {
            let mut bits: Vec<String> = Vec::new();
            let meaning = super::qf::surah_meaning(catalog(), tk.surah, lang);
            if !meaning.is_empty() {
                bits.push(meaning);
            }
            let place = match s.revelation_type.to_lowercase().as_str() {
                "meccan" | "makkiyah" | "mecca" => lbl("meccan", lang),
                "medinan" | "madaniyah" | "medina" => lbl("medinan", lang),
                _ => "",
            };
            if !place.is_empty() {
                bits.push(place.to_string());
            }
            if s.total_verses > 0 {
                bits.push(format!("{} {}", s.total_verses, tr(lang, "ayat", "ayahs")));
            }
            if !bits.is_empty() {
                // long → short: meaning · place · ayah count, then meaning · place, then meaning
                let mut alts = vec![bits.join(" · ")];
                for n in (1..bits.len()).rev() {
                    alts.push(bits[..n].join(" · "));
                }
                parts.push(Part {
                    alts,
                    pick: 0,
                    prio: 3,
                });
            }
        }
    }
    if let Some(ind) = ayah(app) {
        parts.push(Part {
            alts: vec![format!("{} {} {ind}", approx(), tr(lang, "ayat", "ayah"))],
            pick: 0,
            prio: 2,
        });
    }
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
    let mut alts = vec![full];
    if !riw.is_empty() {
        alts.push(tk.reciter_name.clone());
    }
    parts.push(Part {
        alts,
        pick: 0,
        prio: 1,
    });
    parts
}

// ---------- drawing ----------

/// 1-column inset + frame; content inside 2 columns of padding. Returns (card, content).
fn card_geom(r: Rect) -> (Rect, Rect) {
    let inset = u16::from(r.width >= 44);
    let card = Rect::new(r.x + inset, r.y, r.width.saturating_sub(2 * inset), r.height);
    let inner = Rect::new(
        card.x + 3, // │ + 2 columns of padding
        card.y + 1,
        card.width.saturating_sub(6),
        card.height.saturating_sub(2),
    );
    (card, inner)
}

fn hero_gap(width: u16) -> u16 {
    if width >= 100 {
        2
    } else {
        1
    }
}

pub fn draw(buf: &mut Buffer, app: &App, r: Rect, hits: &mut Hits) {
    if r.height == 0 || r.width == 0 {
        return;
    }
    let t = th();
    super::ui::fill(buf, r, swatch_style(t.get(Tok::Text), Some(t.get(Tok::Bg0))));
    let state = bar_state(app);
    if state == BarState::Idle {
        let qw = draw_queue(buf, app, r.right() - 1, r.y, hits);
        put(
            buf,
            r.x + 1,
            r.y,
            tr(app.lang, "Belum ada yang diputar", "Nothing playing"),
            theme::fg(Tok::Dim),
            r.width.saturating_sub(qw + 3),
        );
        return;
    }
    if r.height < 3 {
        draw_line(buf, app, r, state, hits);
        return;
    }
    let (card, inner) = card_geom(r);
    super::ui::fill(buf, card, sty(t.get(Tok::Text), t.get(Tok::BarBg)));
    if card.x > r.x && theme::rich() && !theme::ascii() {
        let sx = card.right();
        for y in r.y + 1..r.bottom() {
            put(buf, sx, y, "▄", sty(t.get(Tok::BarShadow), t.get(Tok::Bg0)), 1);
        }
    }
    let border = if state == BarState::Error {
        sty(t.get(Tok::Danger), t.get(Tok::BarBg))
    } else {
        sty(t.get(Tok::BarBorder), t.get(Tok::BarBg))
    };
    frame(buf, card, border);
    draw_border_title(buf, app, card, state, hits);
    if inner.width < 8 || inner.height == 0 {
        return;
    }
    if state == BarState::Error {
        draw_error(buf, app, inner, hits);
        return;
    }
    let st = app.status.as_ref();
    let (pos, dur) = (st.and_then(|s| s.position), st.and_then(|s| s.duration));
    let ratio = match (pos, dur) {
        (Some(p), Some(d)) if d > 0.0 => Some(p / d),
        _ => None,
    };
    let compact_rows = inner.height < 4;
    let narrow = inner.width < 50;
    let y0 = inner.y;

    // Row 1: transport centered in the card (computed first: the right zone must not overlap it)
    let gap = hero_gap(inner.width);
    let tb = transport(app, state, !narrow);
    let tw = btns_w(&tb, gap);
    let tx = inner.x + inner.width.saturating_sub(tw) / 2;
    let cluster_end = tx + tw;

    // Row 0: identity on the left; chips + volume on the right (or badge + queue on 5-row cards).
    let right_start = if narrow && compact_rows {
        // 40 columns, 5 rows: queue at the top right
        let qw = draw_queue(buf, app, inner.right(), y0, hits);
        inner.right() - qw - 1
    } else if narrow {
        inner.right()
    } else if compact_rows {
        // 5-row card: short badge + queue at the top right
        let qw = draw_queue(buf, app, inner.right(), y0, hits);
        let mut rs = inner.right() - qw;
        let min_id = 18u16.min(inner.width / 2);
        let room = rs.saturating_sub(inner.x + min_id + 2);
        if room > 0 {
            let bw = draw_badge(buf, app, rs.saturating_sub(1), y0, room.saturating_sub(1), true);
            if bw > 0 {
                rs = rs.saturating_sub(bw + 1);
            }
        }
        rs
    } else {
        draw_right(buf, app, inner, y0, state, inner.x + 14, true, hits)
    };
    draw_identity(buf, app, inner, y0, state, right_start, narrow, hits);

    if inner.height < 2 {
        return;
    }
    let y1 = y0 + 1;
    draw_btns(buf, app, tx, y1, &tb, gap, hits);
    if compact_rows && !narrow {
        // volume (and chips when roomy) on the right of the control row, outside the center zone
        draw_right(buf, app, inner, y1, state, cluster_end + 3, true, hits);
    }
    if inner.height < 3 {
        return;
    }
    progress_row(
        buf,
        app,
        Rect::new(inner.x, y0 + 2, inner.width, 1),
        state,
        pos,
        dur,
        ratio,
        hits,
    );
    if compact_rows {
        return;
    }
    draw_meta_row(buf, app, inner, y0 + 3, state, narrow, hits);
}

fn draw_error(buf: &mut Buffer, app: &App, inner: Rect, hits: &mut Hits) {
    let t = th();
    let (first, rest) = error_text(app);
    let ds = sty(t.get(Tok::Danger), t.get(Tok::BarBg)).add_modifier(Modifier::BOLD);
    put(buf, inner.x, inner.y, &format!("! {first}"), ds, inner.width);
    let label = tr(app.lang, "coba lagi", "retry");
    let pw = pill_w(label);
    let px = inner.right().saturating_sub(pw);
    if inner.height >= 2 {
        let y2 = inner.y + 1;
        put(
            buf,
            inner.x,
            y2,
            &rest,
            sty(t.get(Tok::Text2), t.get(Tok::BarBg)),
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
    } else {
        // single content row: the pill replaces the rest of the text
        let ds_w = px.saturating_sub(inner.x + 1);
        put(buf, inner.x, inner.y, &format!("! {first}"), ds, ds_w);
        pill(
            buf,
            app,
            px,
            inner.y,
            label,
            PillKind::Danger,
            Some(Hit::Ctrl(Ctrl::Retry)),
            hits,
        );
    }
}

/// Left identity: bold `1 Al-Fatihah` + Arabic (gold, a separate segment).
/// Idle: `Player`. Narrow: Arabic right-aligned.
#[allow(clippy::too_many_arguments)]
fn draw_identity(
    buf: &mut Buffer,
    app: &App,
    inner: Rect,
    y: u16,
    state: BarState,
    right_start: u16,
    narrow: bool,
    hits: &mut Hits,
) {
    let t = th();
    let bg = t.get(Tok::BarBg);
    let title_st = sty(t.get(Tok::Text), bg).add_modifier(Modifier::BOLD);
    let limit = if narrow {
        right_start
    } else {
        right_start.saturating_sub(2)
    }
    .max(inner.x);
    let max = limit.saturating_sub(inner.x);
    match (state, track_title(app)) {
        (BarState::Idle, _) | (_, None) => {
            let text = tr(app.lang, "Pemutar", "Player");
            let tw0 = put(buf, inner.x, y, text, title_st, max);
            hits.push(Rect::new(inner.x, y, tw0.max(1), 1), Hit::NowPlaying);
        }
        (_, Some((title, ar, _))) => {
            let right_limit = limit;
            let ar_w = w(&ar);
            let title_max = if narrow && ar_w > 0 {
                // leave room for the Arabic if the title still has space
                let want = max.saturating_sub(ar_w + 2);
                if w(&title) <= want {
                    want
                } else {
                    max
                }
            } else {
                max
            };
            let tw0 = put(buf, inner.x, y, &title, title_st, title_max);
            let mut end = inner.x + tw0;
            if ar_w > 0 {
                let ax = if narrow {
                    limit.saturating_sub(ar_w)
                } else {
                    inner.x + tw0 + 2
                };
                if ax > inner.x + tw0 && ax + ar_w <= right_limit {
                    put(buf, ax, y, &ar, sty(t.get(Tok::Gold), bg), ar_w);
                    end = ax + ar_w;
                }
            }
            hits.push(Rect::new(inner.x, y, end - inner.x, 1), Hit::NowPlaying);
        }
    }
}

/// Top-right zone: chips (mode/speed/sleep), then volume, right-aligned.
/// Returns the zone's starting x (inner.right() when empty).
#[allow(clippy::too_many_arguments)]
fn draw_right(
    buf: &mut Buffer,
    app: &App,
    inner: Rect,
    y: u16,
    state: BarState,
    left_limit: u16,
    want_chips: bool,
    hits: &mut Hits,
) -> u16 {
    let rw = inner.width;
    let mut segs: u16 = if rw >= 100 {
        8
    } else if rw >= 70 {
        6
    } else {
        0
    };
    let mut show_vol = state != BarState::Loading && rw >= 50;
    let mut ch = if want_chips && rw >= 90 && !matches!(state, BarState::Idle | BarState::Loading) {
        chips(app)
    } else if app.ambient_source().is_some() {
        ambient_chip(app).into_iter().collect()
    } else {
        Vec::new()
    };
    let gap = 3u16;
    let total = |show_vol: bool, segs: u16, ch: &[Btn]| -> u16 {
        let vw = if show_vol { volume_w(app, segs) } else { 0 };
        let cw = if ch.is_empty() {
            0
        } else {
            btns_w(ch, 1) + if show_vol { gap } else { 0 }
        };
        vw + cw
    };
    loop {
        let n = total(show_vol, segs, &ch);
        if n == 0 || inner.right().saturating_sub(n) >= left_limit {
            break;
        }
        if ch.len() > 1 && app.ambient_source().is_some() {
            ch.remove(ch.len() - 2);
        } else if !ch.is_empty() {
            ch.pop();
        } else if segs > 0 {
            segs = 0;
        } else if show_vol {
            show_vol = false;
        } else {
            break;
        }
    }
    let n = total(show_vol, segs, &ch);
    if n == 0 {
        return inner.right();
    }
    let start = inner.right() - n;
    let mut x = start;
    if !ch.is_empty() {
        x += draw_btns(buf, app, x, y, &ch, 1, hits);
        if show_vol {
            x += gap;
        }
    }
    if show_vol {
        volume(buf, app, x, y, segs, hits);
    }
    start
}

/// Bottom row: meta on the left, stream badge + queue position on the right.
fn draw_meta_row(
    buf: &mut Buffer,
    app: &App,
    inner: Rect,
    y: u16,
    state: BarState,
    narrow: bool,
    hits: &mut Hits,
) {
    let t = th();
    let qw = draw_queue(buf, app, inner.right(), y, hits);
    let right = inner.right().saturating_sub(qw + 1);
    let ms = sty(t.get(Tok::Text2), t.get(Tok::BarBg));
    let dim = sty(t.get(Tok::Dim), t.get(Tok::BarBg));
    if state == BarState::Idle {
        let meta = fit_meta(
            meta_parts(app, state, inner.width),
            right.saturating_sub(inner.x + 1),
        );
        put(buf, inner.x, y, &meta, dim, right.saturating_sub(inner.x));
        return;
    }
    if narrow {
        // 40 columns: short badge on the left if it fits, otherwise compact meta
        let room = right.saturating_sub(inner.x + 1);
        let bw = draw_badge(buf, app, inner.x, y, room, false);
        if bw == 0 {
            let meta = fit_meta(meta_parts(app, state, inner.width), room);
            put(buf, inner.x, y, &meta, ms, room);
        }
        return;
    }
    let meta_min = 28u16;
    let room = right.saturating_sub(inner.x + meta_min + 2);
    let bw = draw_badge(buf, app, right, y, room, true);
    let lim = if bw > 0 { right - bw - 2 } else { right };
    let budget = lim.saturating_sub(inner.x);
    let meta = fit_meta(meta_parts(app, state, inner.width), budget);
    put(buf, inner.x, y, &meta, ms, budget);
}

fn draw_line(buf: &mut Buffer, app: &App, r: Rect, state: BarState, hits: &mut Hits) {
    let t = th();
    let bg = t.get(Tok::BarBg);
    super::ui::fill(buf, r, sty(t.get(Tok::Text), bg));
    let y = r.y;
    let q = queue_label(app);
    let qw = pill_w(&q);
    let tb = transport(app, state, false);
    let tw = btns_w(&tb, 1);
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
        BarState::Error => sty(t.get(Tok::Danger), bg).add_modifier(Modifier::BOLD),
        BarState::Idle => sty(t.get(Tok::Dim), bg),
        _ => sty(t.get(Tok::Text), bg).add_modifier(Modifier::BOLD),
    };
    let tw_ = put(buf, r.x + 1, y, &title, ts, title_w);
    let rest = title_w.saturating_sub(tw_ + 1);
    if rest > 5 && !extra.is_empty() {
        put(buf, r.x + 2 + tw_, y, &extra, sty(t.get(Tok::Text2), bg), rest);
    }
    hits.push(Rect::new(r.x, y, title_w + 1, 1), Hit::NowPlaying);
    if r.width < right_w + 4 {
        return;
    }
    let mut x = cx + draw_btns(buf, app, cx, y, &tb, 1, hits) + 1;
    let qs = sty(t.get(Tok::BadgeQueueFg), t.get(Tok::BadgeQueueBg));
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
