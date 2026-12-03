//! Gambar TUI "Malam Madinah": bilah atas, seksi, bilah pemutar, navigasi, petunjuk.
//!
//! Semua daerah klik dicatat ke `app.hits` saat menggambar (lihat `mouse.rs`).

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::Frame;

use super::app::*;
use super::input::home_groups;
use super::layout::{
    self, chrome, display_width, fit_columns, pad_left, pad_to, truncate_ellipsis, Col, WIDE_COLS,
};
use super::mouse::{Act, Ctrl, Hit, Hits, ListId};
use super::qf::{surah_meaning, usable_moshafs, Browse, RowAction, View};
use super::theme::{self, icon, Icon, Tok};
use crate::labels::{t, Lang};
use crate::player::engine::PlayState;
use crate::player::fmt_time;
use crate::player::sources::Origin;
use crate::quranify::{catalog, Access};
use crate::rtl;

// ---------- primitif ----------

pub(super) fn tr(lang: Lang, id: &'static str, en: &'static str) -> &'static str {
    if lang == Lang::Id {
        id
    } else {
        en
    }
}

/// Tulis teks (dipotong ke `maxw` sel). Kembalikan lebar yang ditulis.
pub(super) fn put(buf: &mut Buffer, x: u16, y: u16, s: &str, style: Style, maxw: u16) -> u16 {
    if maxw == 0 || y >= buf.area.bottom() || x >= buf.area.right() {
        return 0;
    }
    let maxw = maxw.min(buf.area.right() - x);
    let s = truncate_ellipsis(s, maxw as usize);
    let (nx, _) = buf.set_stringn(x, y, &s, maxw as usize, style);
    nx.saturating_sub(x)
}

/// Kosongkan dan beri gaya seluruh `r`.
pub(super) fn fill(buf: &mut Buffer, r: Rect, style: Style) {
    let r = r.intersection(buf.area);
    for y in r.top()..r.bottom() {
        for x in r.left()..r.right() {
            let c = &mut buf[(x, y)];
            c.reset();
            c.set_style(style);
        }
    }
}

/// Beri gaya latar tanpa menghapus isi.
pub(super) fn tint(buf: &mut Buffer, r: Rect, style: Style) {
    let r = r.intersection(buf.area);
    buf.set_style(r, style);
}

/// Chip " label " di `x`; None jika tidak muat sebelum `max_x`.
pub(super) fn chip(buf: &mut Buffer, x: u16, y: u16, label: &str, style: Style, max_x: u16) -> Option<Rect> {
    let text = format!(" {label} ");
    let w = display_width(&text) as u16;
    if x.saturating_add(w) > max_x {
        return None;
    }
    put(buf, x, y, &text, style, w);
    Some(Rect::new(x, y, w, 1))
}

pub(super) fn hline(buf: &mut Buffer, x: u16, y: u16, w: u16, style: Style) {
    let ch = if theme::ascii() { "-" } else { "─" };
    for i in 0..w {
        put(buf, x + i, y, ch, style, 1);
    }
}

pub(super) fn arabic_name(r: &crate::quranify::QfReciter, app: &App) -> String {
    r.name_other_languages
        .iter()
        .find(|n| n.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)))
        .map(|n| rtl::shape_arabic(n, app.rtl))
        .unwrap_or_default()
}

fn initials(name: &str) -> String {
    let mut out = String::new();
    for w in name.split([' ', '-']).filter(|w| !w.is_empty()) {
        if let Some(c) = w.chars().find(|c| c.is_alphabetic()) {
            if out.chars().count() < 2 && (c.is_uppercase() || out.is_empty()) {
                out.extend(c.to_uppercase());
            }
        }
    }
    if out.is_empty() {
        "♪".into()
    } else {
        out
    }
}

fn access_icon(a: Access) -> (&'static str, Tok) {
    match a {
        Access::Stream => (icon(Icon::Dot), Tok::Acc),
        Access::StreamCollection => (icon(Icon::Lock), Tok::Prem),
        Access::NoAudio => (icon(Icon::Ring), Tok::Dim),
    }
}

fn origin_label(o: Origin, lang: Lang) -> &'static str {
    match o {
        Origin::Local => tr(lang, "⤓ lokal", "⤓ local"),
        Origin::Quranify => tr(lang, "aliran Quranify", "Quranify stream"),
        Origin::Stream => tr(lang, "aliran MP3Quran", "MP3Quran stream"),
    }
}

fn is_playing(app: &App) -> bool {
    app.status.as_ref().is_some_and(|s| s.state == PlayState::Playing)
}

// ---------- tabel umum ----------

/// Satu sel tabel.
pub(super) struct TCell {
    pub text: String,
    pub style: Style,
}

pub(super) fn tc(text: impl Into<String>, style: Style) -> TCell {
    TCell {
        text: text.into(),
        style,
    }
}

pub(super) struct TRow {
    pub cells: Vec<TCell>,
    pub section: bool,
    /// Tanda di kolom kiri (mis. ♪ sedang diputar).
    pub mark: Option<(String, Style)>,
}

/// Tabel tanpa bingkai: kolom pas lebar, baris terpilih disorot, hit dicatat.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_table(
    buf: &mut Buffer,
    area: Rect,
    header: Option<Vec<String>>,
    cols: &[Col],
    rows: &[TRow],
    selected: usize,
    focused: bool,
    list: ListId,
    hits: &mut Hits,
) {
    if area.height == 0 || area.width < 4 {
        return;
    }
    let inner_x = area.x + 1;
    let inner_w = area.width.saturating_sub(2);
    let widths = fit_columns(cols, inner_w, 2);
    let mut y = area.y;
    let header_rows = u16::from(header.is_some());
    if let Some(h) = header {
        let mut x = inner_x;
        for (i, w) in widths.iter().enumerate() {
            if *w == 0 {
                continue;
            }
            let label = h.get(i).cloned().unwrap_or_default();
            let text = if cols[i].right {
                pad_left(&label, *w as usize)
            } else {
                pad_to(&label, *w as usize)
            };
            put(buf, x, y, &text, theme::fg(Tok::Dim), *w);
            x += w + 2;
        }
        y += 1;
    }
    let visible = area.bottom().saturating_sub(y) as usize;
    let offset = if visible == 0 || selected < visible {
        0
    } else {
        selected + 1 - visible
    };
    let skip: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.section)
        .map(|(i, _)| i)
        .collect();
    hits.push(
        area,
        Hit::Table {
            list,
            offset,
            header_rows,
            border: false,
            row_h: 1,
            rows: rows.len(),
            skip,
        },
    );
    for (i, row) in rows.iter().enumerate().skip(offset).take(visible) {
        let line = Rect::new(area.x, y, area.width, 1);
        if row.section {
            let title = row.cells.first().map(|c| c.text.as_str()).unwrap_or("");
            let title = title.trim_matches(|c| c == '─' || c == ' ');
            put(buf, inner_x, y, title, theme::bold(Tok::Gold), inner_w);
            y += 1;
            continue;
        }
        let sel = i == selected;
        if sel {
            tint(
                buf,
                line,
                if focused {
                    theme::selected()
                } else {
                    theme::bg(Tok::Bg3)
                },
            );
            put(buf, area.x, y, icon(Icon::Bar), theme::fg(Tok::Acc), 1);
        }
        if let Some((m, st)) = &row.mark {
            put(buf, area.x, y, m, *st, 1);
        }
        let mut x = inner_x;
        for (ci, w) in widths.iter().enumerate() {
            if *w == 0 {
                continue;
            }
            if let Some(c) = row.cells.get(ci) {
                let text = if cols[ci].right {
                    pad_left(&c.text, *w as usize)
                } else {
                    truncate_ellipsis(&c.text, *w as usize)
                };
                let mut st = c.style;
                if sel {
                    st = st.add_modifier(Modifier::BOLD);
                }
                put(buf, x, y, &text, st, *w);
            }
            x += w + 2;
        }
        y += 1;
    }
    if rows.is_empty() && area.height > header_rows {
        put(buf, inner_x, y, "—", theme::fg(Tok::Dim), inner_w);
    }
}

/// Baris Browse → TRow (kolom sesuai urutan `order`).
pub(super) fn browse_rows(b: &Browse, order: &[usize], styles: &[Tok]) -> Vec<TRow> {
    b.rows
        .iter()
        .map(|r| TRow {
            cells: order
                .iter()
                .enumerate()
                .map(|(k, &i)| {
                    tc(
                        r.cells.get(i).cloned().unwrap_or_default(),
                        theme::fg(*styles.get(k).unwrap_or(&Tok::Text)),
                    )
                })
                .collect(),
            section: r.section,
            mark: None,
        })
        .collect()
}

// ---------- gambar utama ----------

pub fn draw(f: &mut Frame, app: &mut App) {
    let area = f.area();
    app.size = (area.width, area.height);
    let mut hits = Hits::new();
    let buf = f.buffer_mut();
    fill(buf, area, theme::on(Tok::Text, Tok::Bg0));
    if layout::too_small(area.width, area.height) {
        let msg = layout::resize_message(app.lang);
        let w = display_width(&msg) as u16;
        let x = area.x + area.width.saturating_sub(w) / 2;
        put(
            buf,
            x,
            area.y + area.height / 2,
            &msg,
            theme::bold(Tok::Warn),
            area.width,
        );
        app.hits = hits;
        return;
    }
    let ch = chrome(area.width, area.height);
    let top = Rect::new(area.x, area.y, area.width, ch.top_h);
    let body_h = ch.body_h(area.height);
    let body = Rect::new(area.x, top.bottom(), area.width, body_h);
    let player = Rect::new(area.x, body.bottom(), area.width, ch.player_h);
    let nav = Rect::new(area.x, player.bottom(), area.width, ch.nav_h);
    let hint = Rect::new(area.x, nav.bottom(), area.width, ch.hint_h);

    draw_top(buf, app, top, &mut hits);
    let mut home_cols = app.home_cols;
    match app.tab {
        Tab::Home => home_cols = draw_home(buf, app, body, &mut hits),
        Tab::Reciter => draw_reciter(buf, app, body, &mut hits),
        Tab::Surah => draw_surah(buf, app, body, &mut hits),
        Tab::Koleksi => draw_koleksi(buf, app, body, &mut hits),
        Tab::Pustaka => super::ui2::draw_pustaka(buf, app, body, &mut hits),
        Tab::Settings => super::ui2::draw_settings(buf, app, body, &mut hits),
        Tab::NowPlaying => super::ui2::draw_now_playing(buf, app, body, &mut hits),
    }
    draw_player(buf, app, player, &mut hits);
    if nav.height > 0 {
        draw_nav(buf, app, nav, &mut hits);
    }
    if hint.height > 0 {
        draw_hint(buf, app, hint, &mut hits);
    }
    match app.overlay {
        Overlay::Drawer => super::ui2::draw_drawer_overlay(buf, app, area, body, &mut hits),
        Overlay::Palette => super::ui2::draw_palette(buf, app, area, &mut hits),
        Overlay::Help => super::ui2::draw_help(buf, app, area, &mut hits),
        Overlay::None => {}
    }
    if let Some(inp) = &app.input {
        // baris input di atas petunjuk (atau baris terakhir isi)
        let y = if hint.height > 0 {
            hint.y
        } else {
            body.bottom().saturating_sub(1)
        };
        let r = Rect::new(area.x, y, area.width, 1);
        fill(buf, r, theme::on(Tok::Text, Tok::Bg3));
        let label = match inp.target {
            InputTarget::Filter(_) | InputTarget::QariSearch => format!(" / {}", inp.buffer),
            _ => format!(" {}: {}", inp.prompt, inp.buffer),
        };
        let w = put(
            buf,
            r.x,
            y,
            &label,
            theme::bold(Tok::Gold),
            r.width.saturating_sub(2),
        );
        put(buf, r.x + w, y, "▏", theme::fg(Tok::Acc), 1);
    }
    app.home_cols = home_cols;
    app.hits = hits;
}

fn draw_top(buf: &mut Buffer, app: &App, r: Rect, hits: &mut Hits) {
    fill(buf, r, theme::on(Tok::Text, Tok::Bg1));
    let wide = r.width >= WIDE_COLS;
    let lang = app.lang;
    let mut x = r.x;
    let brand = if r.width >= 64 {
        format!(" {} quranify ", icon(Icon::Moon))
    } else {
        format!(" {} ", icon(Icon::Moon))
    };
    let bw = put(buf, x, r.y, &brand, theme::bold(Tok::Gold), r.width);
    hits.push(Rect::new(x, r.y, bw, 1), Hit::Brand);
    x += bw + 1;
    // kanan: bahasa + pencarian
    let lang_label = format!(" {} ", lang.code().to_uppercase());
    let lw = display_width(&lang_label) as u16;
    let lang_x = r.right().saturating_sub(lw + 1);
    put(buf, lang_x, r.y, &lang_label, theme::chip(), lw);
    hits.push(Rect::new(lang_x, r.y, lw, 1), Hit::Lang);
    let right_limit = lang_x.saturating_sub(1);
    if wide {
        for (i, tab) in Tab::SECTIONS.iter().enumerate() {
            let parent = app.tab == Tab::NowPlaying && app.prev_tab == *tab;
            let st = if app.tab == *tab {
                theme::active_chip()
            } else if parent {
                theme::bold(Tok::Acc)
            } else {
                theme::fg(Tok::Text2)
            };
            match chip(buf, x, r.y, tab.label(lang), st, right_limit.saturating_sub(14)) {
                Some(rect) => {
                    hits.push(rect, Hit::Section(i));
                    x = rect.right();
                }
                None => break,
            }
        }
        if app.tab == Tab::NowPlaying {
            let label = format!("{} {}", icon(Icon::Note), Tab::NowPlaying.label(lang));
            if let Some(rect) = chip(
                buf,
                x + 1,
                r.y,
                &label,
                theme::active_chip(),
                right_limit.saturating_sub(14),
            ) {
                hits.push(rect, Hit::NowPlaying);
                x = rect.right();
            }
        }
    } else {
        let label = Tab::label(app.tab, lang);
        let w = put(
            buf,
            x,
            r.y,
            label,
            theme::bold(Tok::Text),
            right_limit.saturating_sub(x + 8),
        );
        x += w;
    }
    // kotak cari → palet
    let avail = right_limit.saturating_sub(x + 2);
    let search = if avail >= 44 {
        format!(
            " / {}   Ctrl+P ",
            tr(lang, "Cari reciter, surah, ayat…", "Search reciter, surah, ayah…")
        )
    } else if avail >= 24 {
        format!(" / {}  Ctrl+P ", tr(lang, "Cari…", "Search…"))
    } else if avail >= 5 {
        " / ".to_string()
    } else {
        String::new()
    };
    if !search.is_empty() {
        let sw = display_width(&search) as u16;
        let sx = right_limit.saturating_sub(sw + 1);
        put(buf, sx, r.y, &search, theme::on(Tok::Dim, Tok::Bg3), sw);
        hits.push(Rect::new(sx, r.y, sw, 1), Hit::Palette);
    }
}

fn draw_nav(buf: &mut Buffer, app: &App, r: Rect, hits: &mut Hits) {
    fill(buf, r, theme::on(Tok::Text2, Tok::Bg1));
    let n = Tab::SECTIONS.len() as u16;
    let slot = r.width / n;
    for (i, tab) in Tab::SECTIONS.iter().enumerate() {
        let x = r.x + slot * i as u16;
        let w = if i as u16 == n - 1 {
            r.width - slot * (n - 1)
        } else {
            slot
        };
        let full = tab.label(app.lang);
        let label = if display_width(full) + 2 <= w as usize {
            full
        } else {
            tab.short(app.lang)
        };
        let parent = app.tab == Tab::NowPlaying && app.prev_tab == *tab;
        let st = if app.tab == *tab {
            theme::active_chip()
        } else if parent {
            theme::bold(Tok::Acc)
        } else {
            theme::fg(Tok::Text2)
        };
        let lw = display_width(label) as u16;
        let rect = Rect::new(x, r.y, w, 1);
        if app.tab == *tab {
            tint(buf, rect, st);
        }
        put(buf, x + w.saturating_sub(lw) / 2, r.y, label, st, w);
        hits.push(rect, Hit::Section(i));
    }
}

fn draw_hint(buf: &mut Buffer, app: &App, r: Rect, _hits: &mut Hits) {
    fill(buf, r, theme::on(Tok::Dim, Tok::Bg0));
    let help = format!("? {}", tr(app.lang, "bantuan", "help"));
    let hw = display_width(&help) as u16;
    let avail = r.width.saturating_sub(hw + 3);
    if let Some(msg) = app.toast() {
        put(
            buf,
            r.x + 1,
            r.y,
            &format!("{} {msg}", icon(Icon::Dot)),
            theme::fg(Tok::Info),
            avail,
        );
    } else {
        let parts = layout::hints(app);
        let fit = layout::fit_hints(&parts, avail as usize);
        let mut x = r.x + 1;
        for (k, a) in fit {
            x += put(buf, x, r.y, k, theme::bold(Tok::Text2), avail);
            x += put(buf, x, r.y, &format!(" {a}   "), theme::fg(Tok::Dim), avail);
        }
    }
    put(
        buf,
        r.right().saturating_sub(hw + 1),
        r.y,
        &help,
        theme::fg(Tok::Dim),
        hw,
    );
}

// ---------- bilah pemutar ----------

fn progress(buf: &mut Buffer, x: u16, y: u16, w: u16, ratio: f64, hits: &mut Hits) {
    if w < 3 {
        return;
    }
    let done = ((w as f64 - 1.0) * ratio.clamp(0.0, 1.0)).round() as u16;
    for i in 0..w {
        let (s, st) = if i < done {
            (icon(Icon::Done), theme::fg(Tok::Acc))
        } else if i == done {
            (icon(Icon::Knob), theme::fg(Tok::Text))
        } else {
            (icon(Icon::Rest), theme::fg(Tok::Border))
        };
        put(buf, x + i, y, s, st, 1);
    }
    hits.push(Rect::new(x, y, w, 1), Hit::Progress);
}

fn ctrl_btn(buf: &mut Buffer, x: u16, y: u16, label: &str, style: Style, c: Ctrl, hits: &mut Hits) -> u16 {
    let w = put(buf, x, y, label, style, display_width(label) as u16);
    hits.push(Rect::new(x, y, w, 1), Hit::Ctrl(c));
    x + w
}

/// Kontrol pemutar mulai `x`; kembalikan x akhir.
fn controls(buf: &mut Buffer, app: &App, x: u16, y: u16, compact: bool, hits: &mut Hits) -> u16 {
    let has = app.queue_len() > 0;
    let base = if has {
        theme::fg(Tok::Text2)
    } else {
        theme::fg(Tok::Dim)
    };
    let play_icon = if is_playing(app) {
        icon(Icon::Pause)
    } else {
        icon(Icon::Play)
    };
    let play_st = if has { theme::active_chip() } else { theme::chip() };
    let rep_st = match app.repeat_mode() {
        RepeatMode::Off => theme::fg(Tok::Dim),
        RepeatMode::RepeatOne => theme::bold(Tok::Gold),
        RepeatMode::Continuous => theme::fg(Tok::Acc),
    };
    let sp = if compact { 1 } else { 2 };
    let mut x = x;
    if !compact {
        x = ctrl_btn(buf, x, y, icon(Icon::Shuffle), base, Ctrl::Shuffle, hits) + sp;
    }
    x = ctrl_btn(buf, x, y, icon(Icon::Prev), base, Ctrl::Prev, hits) + sp;
    x = ctrl_btn(buf, x, y, &format!(" {play_icon} "), play_st, Ctrl::Play, hits) + sp;
    x = ctrl_btn(buf, x, y, icon(Icon::Next), base, Ctrl::Next, hits);
    if !compact {
        x += sp;
        x = ctrl_btn(buf, x, y, icon(Icon::Repeat), rep_st, Ctrl::Repeat, hits);
        if app.repeat_mode() == RepeatMode::RepeatOne {
            x += put(buf, x, y, "1", theme::bold(Tok::Gold), 1);
        }
    }
    x
}

fn controls_width(compact: bool) -> u16 {
    let a = theme::ascii();
    let ic = |s: &str| display_width(s) as u16;
    let play = 2 + if a { 2 } else { 1 };
    if compact {
        ic(icon(Icon::Prev)) + 1 + play + 1 + ic(icon(Icon::Next))
    } else {
        ic(icon(Icon::Shuffle))
            + 2
            + ic(icon(Icon::Prev))
            + 2
            + play
            + 2
            + ic(icon(Icon::Next))
            + 2
            + ic(icon(Icon::Repeat))
            + 1
    }
}

fn volume(buf: &mut Buffer, app: &App, x: u16, y: u16, hits: &mut Hits) -> u16 {
    let vol = app.status.as_ref().map(|s| s.volume).unwrap_or(70) as u16;
    let segs = 5u16;
    let on = ((vol * segs) + 50) / 100;
    let mut cx = x;
    put(buf, cx, y, "-", theme::fg(Tok::Dim), 1);
    hits.push(Rect::new(x, y, 1, 1), Hit::Ctrl(Ctrl::VolDown));
    cx += 2;
    for i in 0..segs {
        let (s, st) = if i < on {
            (icon(Icon::VolOn), theme::fg(Tok::Acc))
        } else {
            (icon(Icon::VolOff), theme::fg(Tok::Border))
        };
        put(buf, cx + i, y, s, st, 1);
    }
    hits.push(Rect::new(cx, y, segs, 1), Hit::Volume { max: segs });
    cx += segs + 1;
    put(buf, cx, y, "+", theme::fg(Tok::Dim), 1);
    hits.push(Rect::new(cx, y, 1, 1), Hit::Ctrl(Ctrl::VolUp));
    cx + 1 - x
}

/// (judul, nama Arab terbentuk, meta) trek aktif.
pub(super) fn track_title(app: &App) -> Option<(String, String, String)> {
    let tr_ = app.current_track()?;
    let title = if tr_.surah > 0 {
        let name = if tr_.surah_name.is_empty() {
            format!("Surah {}", tr_.surah)
        } else {
            tr_.surah_name.clone()
        };
        format!("{} {name}", tr_.surah)
    } else {
        tr_.surah_name.clone()
    };
    let ar = if tr_.surah_name_ar.is_empty() {
        catalog()
            .surah(tr_.surah)
            .map(|s| rtl::shape_arabic(&s.name_arabic, app.rtl))
            .unwrap_or_default()
    } else {
        rtl::shape_arabic(&tr_.surah_name_ar, app.rtl)
    };
    let mut meta = vec![tr_.reciter_name.clone()];
    let riw = if !tr_.riwayah.is_empty() {
        tr_.riwayah.clone()
    } else {
        tr_.moshaf_name.clone()
    };
    if !riw.is_empty() {
        meta.push(riw);
    }
    meta.push(origin_label(tr_.origin, app.lang).into());
    Some((title, ar, meta.join(" · ")))
}

fn ayah_indicator(app: &App) -> Option<String> {
    let tr_ = app.current_track()?;
    let v = app.verses_for(tr_.surah)?;
    let st = app.status.as_ref()?;
    let i = estimate_ayah(v, tr_.surah, st.position?, st.duration?)?;
    Some(format!(
        "≈ {} {}/{}",
        tr(app.lang, "ayat", "ayah"),
        i + 1,
        v.len()
    ))
}

fn draw_player(buf: &mut Buffer, app: &App, r: Rect, hits: &mut Hits) {
    if r.height == 0 {
        return;
    }
    fill(buf, r, theme::on(Tok::Text, Tok::Bg1));
    let st = app.status.as_ref();
    let pos = st.and_then(|s| s.position);
    let dur = st.and_then(|s| s.duration);
    let ratio = match (pos, dur) {
        (Some(p), Some(d)) if d > 0.0 => p / d,
        _ => 0.0,
    };
    let info = track_title(app);
    let idle = tr(
        app.lang,
        "Belum ada yang diputar — pilih reciter, lalu Enter",
        "Nothing playing — pick a reciter, then Enter",
    );
    let eq = if is_playing(app) {
        icon(Icon::Eq)
    } else {
        icon(Icon::Note)
    };
    let queue_label = format!("{} {}", icon(Icon::Queue), app.queue_len());
    let qw = display_width(&queue_label) as u16;
    if r.height >= 3 {
        let t0 = fmt_time(pos);
        let t1 = fmt_time(dur);
        let y0 = r.y;
        let t0w = put(buf, r.x + 2, y0, &t0, theme::fg(Tok::Text2), 8);
        let tw = display_width(&t1) as u16;
        put(
            buf,
            r.right().saturating_sub(tw + 2),
            y0,
            &t1,
            theme::fg(Tok::Text2),
            tw,
        );
        let px = r.x + 3 + t0w;
        let pw = r.right().saturating_sub(tw + 3).saturating_sub(px);
        progress(buf, px, y0, pw, ratio, hits);
        let y1 = r.y + 1;
        let cw = controls_width(false);
        let cx = r.x + r.width.saturating_sub(cw) / 2;
        let title_w = cx.saturating_sub(r.x + 4);
        match &info {
            Some((title, ar, meta)) => {
                put(buf, r.x + 2, y1, eq, theme::fg(Tok::Acc), 3);
                let w = put(
                    buf,
                    r.x + 6,
                    y1,
                    title,
                    theme::bold(Tok::Text),
                    title_w.saturating_sub(4),
                );
                let aw = display_width(ar) as u16;
                if !ar.is_empty() && w + 2 + aw <= title_w.saturating_sub(4) {
                    put(buf, r.x + 8 + w, y1, ar, theme::fg(Tok::Gold), aw);
                }
                put(
                    buf,
                    r.x + 6,
                    y1 + 1,
                    meta,
                    theme::fg(Tok::Dim),
                    title_w.saturating_sub(4),
                );
            }
            None => {
                put(buf, r.x + 2, y1, idle, theme::fg(Tok::Dim), title_w);
            }
        }
        hits.push(Rect::new(r.x, y1, title_w + 2, 2), Hit::NowPlaying);
        controls(buf, app, cx, y1, false, hits);
        let right = r.right().saturating_sub(2);
        let qx = right.saturating_sub(qw);
        put(buf, qx, y1, &queue_label, theme::fg(Tok::Text2), qw);
        hits.push(Rect::new(qx, y1, qw, 1), Hit::Ctrl(Ctrl::Queue));
        let vx = qx.saturating_sub(12);
        if vx > cx + cw + 2 {
            volume(buf, app, vx, y1, hits);
        }
        let y2 = r.y + 2;
        if let Some(ind) = ayah_indicator(app) {
            let iw = display_width(&ind) as u16;
            put(
                buf,
                r.x + r.width.saturating_sub(iw) / 2,
                y2,
                &ind,
                theme::fg(Tok::Gold),
                iw,
            );
        }
        let mode = match app.repeat_mode() {
            RepeatMode::Continuous => tr(app.lang, "Beruntun", "Continuous"),
            RepeatMode::RepeatOne => tr(app.lang, "Ulang 1", "Repeat 1"),
            RepeatMode::Off => tr(app.lang, "Ulang mati", "Repeat off"),
        };
        let open = format!("{mode} · n {}", tr(app.lang, "buka", "open"));
        let ow = display_width(&open) as u16;
        put(buf, right.saturating_sub(ow), y2, &open, theme::fg(Tok::Dim), ow);
    } else if r.height == 2 {
        progress(buf, r.x, r.y, r.width, ratio, hits);
        let y = r.y + 1;
        let cw = controls_width(true);
        let times = format!("{}/{}", fmt_time(pos), fmt_time(dur));
        let tw = display_width(&times) as u16;
        let show_times = r.width >= 64;
        let right_w = cw + 2 + qw + if show_times { tw + 2 } else { 0 };
        let cx = r.right().saturating_sub(right_w + 1);
        let title_w = cx.saturating_sub(r.x + 6);
        match &info {
            Some((title, _, meta)) => {
                put(buf, r.x + 1, y, eq, theme::fg(Tok::Acc), 3);
                let w = put(buf, r.x + 5, y, title, theme::bold(Tok::Text), title_w);
                put(
                    buf,
                    r.x + 6 + w,
                    y,
                    meta,
                    theme::fg(Tok::Dim),
                    title_w.saturating_sub(w + 1),
                );
            }
            None => {
                put(buf, r.x + 1, y, idle, theme::fg(Tok::Dim), title_w + 4);
            }
        }
        hits.push(Rect::new(r.x, y, title_w + 5, 1), Hit::NowPlaying);
        let mut x = controls(buf, app, cx, y, true, hits) + 2;
        if show_times {
            put(buf, x, y, &times, theme::fg(Tok::Text2), tw);
            x += tw + 2;
        }
        put(buf, x, y, &queue_label, theme::fg(Tok::Text2), qw);
        hits.push(Rect::new(x, y, qw, 1), Hit::Ctrl(Ctrl::Queue));
    } else {
        let y = r.y;
        let cw = controls_width(true);
        let cx = r.right().saturating_sub(cw + qw + 3);
        let title_w = cx.saturating_sub(r.x + 2);
        match &info {
            Some((title, _, _)) => {
                let w = put(buf, r.x + 1, y, title, theme::bold(Tok::Text), title_w);
                let rest = title_w.saturating_sub(w + 1);
                if rest > 5 {
                    put(buf, r.x + 2 + w, y, &fmt_time(pos), theme::fg(Tok::Dim), rest);
                }
            }
            None => {
                put(buf, r.x + 1, y, idle, theme::fg(Tok::Dim), title_w);
            }
        }
        hits.push(Rect::new(r.x, y, title_w + 1, 1), Hit::NowPlaying);
        let x = controls(buf, app, cx, y, true, hits) + 1;
        put(buf, x, y, &queue_label, theme::fg(Tok::Text2), qw);
        hits.push(Rect::new(x, y, qw, 1), Hit::Ctrl(Ctrl::Queue));
    }
}

// ---------- beranda ----------

struct HomeEl {
    y: u16,
    h: u16,
    kind: HomeKind,
}

enum HomeKind {
    Hero,
    Title(usize, String, bool),
    Card(usize, u16, u16),
}

fn draw_home(buf: &mut Buffer, app: &App, area: Rect, hits: &mut Hits) -> usize {
    let b = app.b(BrowseId::Home);
    let pad = if area.width >= 80 { 2 } else { 1 };
    let inner = Rect::new(
        area.x + pad,
        area.y,
        area.width.saturating_sub(pad * 2),
        area.height,
    );
    let gap = 2u16;
    let min_card = 24u16;
    let compact = inner.width < 52 || area.height < 14;
    let cols = if compact {
        1
    } else {
        (((inner.width + gap) / (min_card + gap)).max(1) as usize).min(6)
    };
    let cw = if compact {
        inner.width
    } else {
        (inner.width - gap * (cols as u16 - 1)) / cols as u16
    };
    let card_h: u16 = if compact { 1 } else { 3 };
    let row_gap: u16 = u16::from(!compact);
    let mut els = Vec::new();
    let mut y = 0u16;
    if !compact && area.height >= 20 {
        els.push(HomeEl {
            y,
            h: 5,
            kind: HomeKind::Hero,
        });
        y += 6;
    }
    let groups = home_groups(&b.rows);
    let titles: Vec<String> = b
        .rows
        .iter()
        .filter(|r| r.section)
        .map(|r| r.cells[0].trim_matches(|c| c == '─' || c == ' ').to_string())
        .collect();
    let fav_title = t("favorites", app.lang);
    let recent_title = t("recent", app.lang);
    for (gi, (s, e)) in groups.iter().enumerate() {
        let title = titles.get(gi).cloned().unwrap_or_default();
        let see_all = title != fav_title && title != recent_title;
        els.push(HomeEl {
            y,
            h: 1,
            kind: HomeKind::Title(gi, title, see_all),
        });
        y += 1 + u16::from(!compact);
        for (k, idx) in (*s..*e).enumerate() {
            let col = (k % cols) as u16;
            let row = (k / cols) as u16;
            els.push(HomeEl {
                y: y + row * (card_h + row_gap),
                h: card_h,
                kind: HomeKind::Card(idx, inner.x + col * (cw + gap), cw),
            });
        }
        let nrows = (e - s).div_ceil(cols) as u16;
        y += nrows * (card_h + row_gap) + 1;
    }
    // gulir agar kartu terpilih tampak (beserta judul seksinya bila muat)
    let sel = b.selected;
    let mut offset = 0u16;
    if let Some(se) = els
        .iter()
        .find(|e| matches!(e.kind, HomeKind::Card(i, _, _) if i == sel))
    {
        let bottom = se.y + se.h + 1;
        if bottom > area.height {
            offset = bottom - area.height;
            if let Some(ti) = els
                .iter()
                .filter(|e| matches!(e.kind, HomeKind::Title(..)) && e.y <= se.y)
                .map(|e| e.y)
                .max()
            {
                if bottom - ti <= area.height {
                    offset = offset.min(ti);
                }
            }
        }
    }
    hits.push(area, Hit::Area(ListId::Home));
    for el in &els {
        if el.y < offset || el.y + el.h > offset + area.height {
            continue;
        }
        let vy = area.y + el.y - offset;
        match &el.kind {
            HomeKind::Hero => draw_hero(buf, app, Rect::new(inner.x, vy, inner.width, el.h), hits),
            HomeKind::Title(gi, title, see_all) => {
                put(buf, inner.x, vy, title, theme::bold(Tok::Text), inner.width);
                if *see_all {
                    let label = format!("{} {}", tr(app.lang, "Lihat semua", "See all"), icon(Icon::More));
                    let w = display_width(&label) as u16;
                    let x = inner.right().saturating_sub(w);
                    put(buf, x, vy, &label, theme::fg(Tok::Acc), w);
                    hits.push(Rect::new(x, vy, w, 1), Hit::Action(Act::SeeAll(*gi)));
                }
            }
            HomeKind::Card(idx, x, w) => {
                let rect = Rect::new(*x, vy, *w, el.h);
                draw_card(buf, app, &b.rows[*idx], *idx, *idx == sel, rect, compact);
                hits.push(
                    rect,
                    Hit::Row {
                        list: ListId::Home,
                        index: *idx,
                    },
                );
            }
        }
    }
    cols
}

fn card_icon(a: &RowAction, idx: usize) -> (String, Tok) {
    let cat = catalog();
    match a {
        RowAction::OpenReciter(id) | RowAction::PlayReciterSurah(id, _) => match cat.reciter(*id) {
            Some(r) => (initials(&r.name), theme::hue(*id as u64)),
            None => (icon(Icon::Dot).into(), Tok::Acc),
        },
        RowAction::OpenCollection(_) | RowAction::PlayCollection(..) => {
            (icon(Icon::Note).into(), theme::hue(idx as u64 + 1))
        }
        RowAction::OpenGroup(_) => (icon(Icon::Star).into(), Tok::Gold),
        RowAction::PlayStory(_) => (icon(Icon::Moon).into(), Tok::Prem),
        RowAction::Goto(_) => (icon(Icon::More).into(), Tok::Acc),
        _ => (icon(Icon::Dot).into(), Tok::Dim),
    }
}

fn draw_card(
    buf: &mut Buffer,
    app: &App,
    row: &super::qf::Row,
    idx: usize,
    sel: bool,
    r: Rect,
    compact: bool,
) {
    let bg = if sel { Tok::Sel } else { Tok::Bg2 };
    let base = if sel {
        theme::selected()
    } else {
        theme::on(Tok::Text, Tok::Bg2)
    };
    fill(buf, r, base);
    if sel {
        for y in r.top()..r.bottom() {
            put(buf, r.x, y, icon(Icon::Bar), theme::on(Tok::Acc, bg), 1);
        }
    }
    let (ic, hue) = card_icon(&row.action, idx);
    let name = row.cells.first().cloned().unwrap_or_default();
    let sub = row.cells.get(1).cloned().unwrap_or_default();
    let meta = row.cells.get(2).cloned().unwrap_or_default();
    let playing = match (&row.action, app.current_track()) {
        (RowAction::OpenReciter(id), Some(tr_)) => tr_.reciter_id == *id,
        _ => false,
    };
    let name_st = theme::on(Tok::Text, bg).add_modifier(Modifier::BOLD);
    let icw = display_width(&ic).max(1) as u16;
    if compact {
        put(
            buf,
            r.x + 2,
            r.y,
            &ic,
            theme::on(hue, bg).add_modifier(Modifier::BOLD),
            icw,
        );
        let nx = r.x + 3 + icw;
        let nw = put(buf, nx, r.y, &name, name_st, r.width.saturating_sub(icw + 4));
        let rest = r.right().saturating_sub(nx + nw + 2);
        if rest > 6 {
            put(buf, nx + nw + 2, r.y, &sub, theme::on(Tok::Dim, bg), rest);
        }
        return;
    }
    put(
        buf,
        r.x + 2,
        r.y,
        &ic,
        theme::on(hue, bg).add_modifier(Modifier::BOLD),
        icw,
    );
    let tx = r.x + 3 + icw;
    let tw = r.right().saturating_sub(tx + 1);
    put(buf, tx, r.y, &name, name_st, tw);
    if playing {
        put(
            buf,
            r.right().saturating_sub(2),
            r.y,
            icon(Icon::Note),
            theme::on(Tok::Gold, bg),
            1,
        );
    }
    let sub_tok = if sub.contains("premium") || sub.contains("login") {
        Tok::Prem
    } else {
        Tok::Text2
    };
    put(buf, tx, r.y + 1, &sub, theme::on(sub_tok, bg), tw);
    put(buf, tx, r.y + 2, &meta, theme::on(Tok::Dim, bg), tw);
}

fn draw_hero(buf: &mut Buffer, app: &App, r: Rect, hits: &mut Hits) {
    let lang = app.lang;
    let gap = 2;
    let w1 = (r.width - gap) * 3 / 5;
    let left = Rect::new(r.x, r.y, w1, r.height);
    let right = Rect::new(r.x + w1 + gap, r.y, r.width - w1 - gap, r.height);
    fill(buf, left, theme::on(Tok::Text, Tok::AccSoft));
    let lw = left.width.saturating_sub(4);
    let on_l = |t: Tok| theme::on(t, Tok::AccSoft);
    match app.library.recent.first() {
        Some(f) => {
            put(
                buf,
                left.x + 2,
                left.y + 1,
                tr(lang, "LANJUTKAN", "CONTINUE"),
                on_l(Tok::Acc).add_modifier(Modifier::BOLD),
                lw,
            );
            put(
                buf,
                left.x + 2,
                left.y + 2,
                &f.title,
                on_l(Tok::Text).add_modifier(Modifier::BOLD),
                lw,
            );
            let sub = match (f.kind.as_str(), f.surah) {
                ("reciter", Some(s)) => catalog()
                    .surah(s)
                    .map(|x| format!("Surah {} · {}", s, x.transliteration))
                    .unwrap_or_default(),
                (k, _) => k.to_string(),
            };
            let btn = format!(" {} {}  c ", icon(Icon::Play), tr(lang, "Lanjutkan", "Continue"));
            let bw = display_width(&btn) as u16;
            put(
                buf,
                left.x + 2,
                left.y + 3,
                &sub,
                on_l(Tok::Text2),
                lw.saturating_sub(bw + 2),
            );
            put(
                buf,
                left.right().saturating_sub(bw + 2),
                left.y + 3,
                &btn,
                theme::active_chip(),
                bw,
            );
            hits.push(left, Hit::Action(Act::Continue));
        }
        None => {
            put(
                buf,
                left.x + 2,
                left.y + 1,
                "Assalamu'alaikum",
                on_l(Tok::Gold).add_modifier(Modifier::BOLD),
                lw,
            );
            put(
                buf,
                left.x + 2,
                left.y + 2,
                tr(
                    lang,
                    "Pilih reciter atau surah untuk mulai mendengarkan.",
                    "Pick a reciter or surah to start listening.",
                ),
                on_l(Tok::Text),
                lw,
            );
            put(
                buf,
                left.x + 2,
                left.y + 3,
                tr(
                    lang,
                    "Ctrl+P cari apa saja · 2 Reciter · 3 Surah",
                    "Ctrl+P search anything · 2 Reciter · 3 Surah",
                ),
                on_l(Tok::Text2),
                lw,
            );
            hits.push(left, Hit::Palette);
        }
    }
    // Reciter-mu: favorit pertama, lalu riwayat, lalu reciter teratas
    fill(buf, right, theme::on(Tok::Text, Tok::GoldSoft));
    let on_r = |t: Tok| theme::on(t, Tok::GoldSoft);
    let rw = right.width.saturating_sub(4);
    let cat = catalog();
    let pick = app
        .library
        .favorites
        .iter()
        .chain(app.library.recent.iter())
        .find(|f| f.kind == "reciter")
        .and_then(|f| f.id.as_i64())
        .or_else(|| {
            cat.group("top-reciters")
                .and_then(|g| g.reciter_ids.first().copied())
        });
    put(
        buf,
        right.x + 2,
        right.y + 1,
        tr(lang, "RECITER-MU", "YOUR RECITER"),
        on_r(Tok::Gold).add_modifier(Modifier::BOLD),
        rw,
    );
    if let Some(r) = pick.and_then(|id| cat.reciter(id)) {
        let w = put(
            buf,
            right.x + 2,
            right.y + 2,
            &r.name,
            on_r(Tok::Text).add_modifier(Modifier::BOLD),
            rw,
        );
        let ar = arabic_name(r, app);
        let aw = display_width(&ar) as u16;
        if !ar.is_empty() && w + 3 + aw <= rw {
            put(
                buf,
                right.right().saturating_sub(aw + 2),
                right.y + 2,
                &ar,
                on_r(Tok::Gold),
                aw,
            );
        }
        let n = r.surah_count.unwrap_or(r.surah_numbers.len() as u32);
        let sub = format!(
            "{} · {} surah · {}",
            r.country_name.clone().unwrap_or_default(),
            n,
            r.riwayah()
        );
        put(buf, right.x + 2, right.y + 3, &sub, on_r(Tok::Text2), rw);
        if let Some(i) = app
            .b(BrowseId::Home)
            .rows
            .iter()
            .position(|row| row.action == RowAction::OpenReciter(r.id))
        {
            hits.push(
                right,
                Hit::Row {
                    list: ListId::Home,
                    index: i,
                },
            );
        }
    }
}

// ---------- panel ----------

/// Bagi area menjadi (daftar, detail) atau satu panel (sempit).
pub(super) fn split_panes(app: &App, area: Rect, list_w: u16) -> (Option<Rect>, Option<Rect>) {
    if area.width >= WIDE_COLS {
        let lw = list_w.min(area.width / 2);
        let list = Rect::new(area.x, area.y, lw, area.height);
        let detail = Rect::new(
            area.x + lw + 1,
            area.y,
            area.width.saturating_sub(lw + 1),
            area.height,
        );
        (Some(list), Some(detail))
    } else if app.cur_focus() == Focus::List {
        (Some(area), None)
    } else {
        (None, Some(area))
    }
}

/// Garis pemisah vertikal di kolom `x`.
pub(super) fn vsep(buf: &mut Buffer, x: u16, area: Rect) {
    let ch = if theme::ascii() { "|" } else { "│" };
    for y in area.top()..area.bottom() {
        put(buf, x, y, ch, theme::fg(Tok::Border), 1);
    }
}

/// Judul panel daftar + kotak filter.
#[allow(clippy::too_many_arguments)]
pub(super) fn list_header(
    buf: &mut Buffer,
    app: &App,
    r: Rect,
    title: &str,
    count: usize,
    query: &str,
    focused: bool,
    hits: &mut Hits,
) {
    let st = if focused {
        theme::bold(Tok::Text)
    } else {
        theme::bold(Tok::Text2)
    };
    let w = put(buf, r.x + 1, r.y, title, st, r.width.saturating_sub(2));
    put(buf, r.x + 2 + w, r.y, &count.to_string(), theme::fg(Tok::Dim), 6);
    let label = if query.is_empty() {
        format!("/ {}", tr(app.lang, "filter", "filter"))
    } else {
        format!("/ {query}")
    };
    let lw = display_width(&label) as u16 + 2;
    let x = r.right().saturating_sub(lw + 1);
    if x > r.x + w + 8 {
        let s = if query.is_empty() { Tok::Dim } else { Tok::Gold };
        put(buf, x, r.y, &format!(" {label} "), theme::on(s, Tok::Bg2), lw);
        hits.push(Rect::new(x, r.y, lw, 1), Hit::Action(Act::Search));
    }
}

/// Tombol aksi berderet.
pub(super) fn action_row(
    buf: &mut Buffer,
    x: u16,
    y: u16,
    max_x: u16,
    btns: &[(String, Act, bool)],
    hits: &mut Hits,
) {
    let mut x = x;
    for (label, act, primary) in btns {
        let st = if *primary {
            theme::active_chip()
        } else {
            theme::chip()
        };
        match chip(buf, x, y, label, st, max_x) {
            Some(r) => {
                hits.push(r, Hit::Action(*act));
                x = r.right() + 1;
            }
            None => break,
        }
    }
}

pub(super) fn back_link(buf: &mut Buffer, app: &App, x: u16, y: u16, hits: &mut Hits) -> u16 {
    let label = format!("{} {}  Esc", icon(Icon::Back), tr(app.lang, "Kembali", "Back"));
    let w = put(buf, x, y, &label, theme::fg(Tok::Acc), 16);
    hits.push(Rect::new(x, y, w, 1), Hit::Action(Act::Back));
    w
}

fn fav_btn(app: &App, fav: bool) -> (String, Act, bool) {
    (
        format!(
            "{} {}",
            if fav {
                icon(Icon::Star)
            } else {
                icon(Icon::StarOff)
            },
            t("favorite", app.lang)
        ),
        Act::Favorite,
        false,
    )
}

// ---------- reciter ----------

fn draw_reciter(buf: &mut Buffer, app: &App, area: Rect, hits: &mut Hits) {
    let (list, detail) = split_panes(app, area, 38);
    if let Some(l) = list {
        draw_rec_list(buf, app, l, hits);
    }
    if let Some(d) = detail {
        if list.is_some() {
            vsep(buf, d.x - 1, d);
        }
        draw_rec_detail(buf, app, d, list.is_none(), hits);
    }
}

fn draw_rec_list(buf: &mut Buffer, app: &App, r: Rect, hits: &mut Hits) {
    let b = app.b(BrowseId::RecList);
    let focused = app.cur_focus() == Focus::List;
    list_header(buf, app, r, "Reciter", b.track_rows(), &b.query, focused, hits);
    let y = r.y + 1;
    let mut x = r.x + 1;
    let lang = app.lang;
    let none = b.filters.group.is_none() && b.filters.country.is_none() && b.filters.riwayah.is_none();
    let chips = [
        (t("all", lang).to_string(), none, 0usize),
        (
            b.filters.group.clone().unwrap_or_else(|| t("group", lang).into()),
            b.filters.group.is_some(),
            1,
        ),
        (
            b.filters
                .country
                .clone()
                .unwrap_or_else(|| t("country", lang).into()),
            b.filters.country.is_some(),
            2,
        ),
        (
            b.filters
                .riwayah
                .clone()
                .unwrap_or_else(|| t("riwayah", lang).into()),
            b.filters.riwayah.is_some(),
            3,
        ),
    ];
    for (label, active, i) in chips {
        let label = truncate_ellipsis(&label, 14);
        let st = if active {
            theme::active_chip()
        } else {
            theme::chip()
        };
        match chip(buf, x, y, &label, st, r.right()) {
            Some(rect) => {
                hits.push(rect, Hit::Filter(i));
                x = rect.right() + 1;
            }
            None => break,
        }
    }
    let body = Rect::new(r.x, r.y + 3, r.width, r.height.saturating_sub(3));
    draw_two_line_list(buf, app, b, body, focused, ListId::RecList, hits);
}

/// Daftar reciter dua baris (nama / negara · riwayat).
fn draw_two_line_list(
    buf: &mut Buffer,
    app: &App,
    b: &Browse,
    area: Rect,
    focused: bool,
    list: ListId,
    hits: &mut Hits,
) {
    let cat = catalog();
    let row_h: u16 = if area.height >= 12 { 2 } else { 1 };
    let visible = (area.height / row_h) as usize;
    let sel = b.selected;
    let offset = if visible == 0 || sel < visible {
        0
    } else {
        sel + 1 - visible
    };
    hits.push(
        area,
        Hit::Table {
            list,
            offset,
            header_rows: 0,
            border: false,
            row_h,
            rows: b.rows.len(),
            skip: vec![],
        },
    );
    let playing_id = app.current_track().map(|t| t.reciter_id);
    for (k, (i, row)) in b.rows.iter().enumerate().skip(offset).take(visible).enumerate() {
        let y = area.y + k as u16 * row_h;
        let rect = Rect::new(area.x, y, area.width, row_h);
        let is_sel = i == sel;
        if is_sel {
            tint(
                buf,
                rect,
                if focused {
                    theme::selected()
                } else {
                    theme::bg(Tok::Bg3)
                },
            );
            for yy in y..y + row_h {
                put(buf, area.x, yy, icon(Icon::Bar), theme::fg(Tok::Acc), 1);
            }
        }
        let id = match row.action {
            RowAction::OpenReciter(id) | RowAction::PlayReciterSurah(id, _) => Some(id),
            _ => None,
        };
        let (ic, tok) = id
            .and_then(|id| cat.reciter(id))
            .map(|r| access_icon(r.access()))
            .unwrap_or((icon(Icon::Dot), Tok::Acc));
        put(buf, area.x + 2, y, ic, theme::fg(tok), 1);
        let name = row.cells.get(1).cloned().unwrap_or_default();
        let nst = if is_sel {
            theme::bold(Tok::Text)
        } else {
            theme::fg(Tok::Text)
        };
        let nw = area.width.saturating_sub(7);
        put(buf, area.x + 4, y, &name, nst, nw);
        if playing_id.is_some() && playing_id == id {
            put(
                buf,
                area.right().saturating_sub(2),
                y,
                icon(Icon::Note),
                theme::bold(Tok::Gold),
                1,
            );
        }
        if row_h == 2 {
            let sub = [row.cells.get(2), row.cells.get(4).or(row.cells.get(3))]
                .into_iter()
                .flatten()
                .filter(|s| !s.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join(" · ");
            put(buf, area.x + 4, y + 1, &sub, theme::fg(Tok::Dim), nw);
        }
    }
}

fn draw_rec_detail(buf: &mut Buffer, app: &App, r: Rect, solo: bool, hits: &mut Hits) {
    let cat = catalog();
    let lang = app.lang;
    let b = app.b(BrowseId::RecDetail);
    let Some(id) = app.rec_selected() else { return };
    let Some(rec) = cat.reciter(id) else { return };
    let focused = app.cur_focus() == Focus::Detail;
    let x0 = r.x + 2;
    let wmax = r.width.saturating_sub(4);
    let mut y = r.y;
    if solo {
        back_link(buf, app, x0, y, hits);
        y += 1;
    }
    let tall = r.height >= 18;
    let mono = tall && wmax >= 50;
    if mono {
        let hue = theme::hue(id as u64);
        fill(buf, Rect::new(x0, y, 6, 3), theme::on(hue, Tok::Bg3));
        put(
            buf,
            x0 + 2,
            y + 1,
            &initials(&rec.name),
            theme::on(hue, Tok::Bg3).add_modifier(Modifier::BOLD),
            2,
        );
    }
    let tx = if mono { x0 + 8 } else { x0 };
    let tw = r.right().saturating_sub(tx + 2);
    let fav = app.library.is_favorite("reciter", &serde_json::json!(id));
    let name = if fav {
        format!("{} {}", rec.name, icon(Icon::Star))
    } else {
        rec.name.clone()
    };
    let nw = put(buf, tx, y, &name, theme::bold(Tok::Text), tw);
    let ar = arabic_name(rec, app);
    let aw = display_width(&ar) as u16;
    if !ar.is_empty() && nw + aw + 4 <= tw {
        put(
            buf,
            r.right().saturating_sub(aw + 2),
            y,
            &ar,
            theme::bold(Tok::Gold),
            aw,
        );
    }
    let moshafs = usable_moshafs(rec);
    let n = rec.surah_count.unwrap_or(rec.surah_numbers.len() as u32);
    let (ic, tok) = access_icon(rec.access());
    let status = match rec.access() {
        Access::Stream => t("playable", lang),
        Access::StreamCollection => t("collection_only", lang),
        Access::NoAudio => t("no_audio", lang),
    };
    put(buf, tx, y + 1, ic, theme::fg(tok), 1);
    put(
        buf,
        tx + 2,
        y + 1,
        &format!(
            "{} · {} surah · {} riwayat · {status}",
            rec.country_name.clone().unwrap_or_default(),
            n,
            moshafs.len()
        ),
        theme::fg(Tok::Text2),
        tw.saturating_sub(2),
    );
    let mut x = tx;
    if !moshafs.is_empty() {
        let cur = b.moshaf_idx.min(moshafs.len() - 1);
        for (i, m) in moshafs.iter().enumerate() {
            let label = if m.name.is_empty() {
                format!("#{}", i + 1)
            } else {
                truncate_ellipsis(&m.name, 28)
            };
            let st = if i == cur {
                theme::active_chip()
            } else {
                theme::chip()
            };
            match chip(buf, x, y + 2, &label, st, r.right().saturating_sub(1)) {
                Some(rect) => {
                    hits.push(rect, Hit::Riwayat(i));
                    x = rect.right() + 1;
                }
                None => break,
            }
        }
    }
    y += if tall { 4 } else { 3 };
    action_row(
        buf,
        x0,
        y,
        r.right(),
        &[
            (
                format!("{} {}", icon(Icon::Play), t("play_all", lang)),
                Act::PlayAll,
                true,
            ),
            (
                format!("{} {}", icon(Icon::Shuffle), t("shuffle", lang)),
                Act::Shuffle,
                false,
            ),
            (format!("+ {}", tr(lang, "Antrean", "Queue")), Act::AddAll, false),
            fav_btn(app, fav),
        ],
        hits,
    );
    y += if tall { 2 } else { 1 };
    let table = Rect::new(r.x, y, r.width, r.bottom().saturating_sub(y));
    if b.rows.is_empty() {
        let msg = rec.reason.clone().unwrap_or_else(|| {
            tr(
                lang,
                "Tidak ada audio publik — hanya di quranify.pro.",
                "No public audio — quranify.pro only.",
            )
            .into()
        });
        put(buf, x0, y, &msg, theme::fg(Tok::Prem), wmax);
        return;
    }
    let playing = app
        .current_track()
        .filter(|t| t.reciter_id == id)
        .map(|t| t.surah);
    if b.columns.len() == 6 {
        // # | Surah | Arti | Ayat | Tempat | Arab
        let cols = [
            layout::rcol(3, false, 0),
            layout::col(14, true, 0),
            layout::col(12, true, 2),
            layout::rcol(4, false, 3),
            layout::col(9, false, 4),
            layout::rcol(10, false, 1),
        ];
        let header = vec![
            "#".into(),
            "Surah".into(),
            t("meaning", lang).into(),
            t("ayahs", lang).into(),
            t("place", lang).into(),
            t("arabic", lang).into(),
        ];
        let mut rows = browse_rows(
            b,
            &[0, 1, 3, 4, 5, 2],
            &[Tok::Dim, Tok::Text, Tok::Text2, Tok::Dim, Tok::Dim, Tok::Gold],
        );
        for (row, src) in rows.iter_mut().zip(&b.rows) {
            if let RowAction::PlayReciterSurah(_, n) = src.action {
                if playing == Some(n) {
                    row.mark = Some((icon(Icon::Note).into(), theme::bold(Tok::Gold)));
                    row.cells[1].style = theme::bold(Tok::Acc);
                }
            }
        }
        draw_table(
            buf,
            table,
            Some(header),
            &cols,
            &rows,
            b.selected,
            focused,
            ListId::RecDetail,
            hits,
        );
    } else {
        let cols = [
            layout::rcol(3, false, 0),
            layout::col(16, true, 0),
            layout::rcol(10, false, 1),
            layout::col(12, true, 2),
        ];
        let header = vec![
            "#".into(),
            t("name", lang).into(),
            t("arabic", lang).into(),
            t("collections", lang).into(),
        ];
        let rows = browse_rows(b, &[0, 1, 2, 3], &[Tok::Dim, Tok::Text, Tok::Gold, Tok::Text2]);
        draw_table(
            buf,
            table,
            Some(header),
            &cols,
            &rows,
            b.selected,
            focused,
            ListId::RecDetail,
            hits,
        );
    }
}

// ---------- surah ----------

fn draw_surah(buf: &mut Buffer, app: &App, area: Rect, hits: &mut Hits) {
    let (list, detail) = split_panes(app, area, 40);
    if let Some(l) = list {
        let b = app.b(BrowseId::SurList);
        let focused = app.cur_focus() == Focus::List;
        list_header(buf, app, l, "Surah", b.track_rows(), &b.query, focused, hits);
        let cols = [
            layout::rcol(3, false, 0),
            layout::col(12, true, 0),
            layout::rcol(3, false, 2),
            layout::rcol(9, false, 1),
        ];
        let playing = app.current_track().map(|t| t.surah);
        let mut rows = browse_rows(b, &[0, 1, 4, 2], &[Tok::Dim, Tok::Text, Tok::Dim, Tok::Gold]);
        for (row, src) in rows.iter_mut().zip(&b.rows) {
            if let RowAction::OpenSurah(n) = src.action {
                if playing == Some(n) {
                    row.mark = Some((icon(Icon::Note).into(), theme::bold(Tok::Gold)));
                }
            }
        }
        let body = Rect::new(l.x, l.y + 2, l.width, l.height.saturating_sub(2));
        draw_table(
            buf,
            body,
            None,
            &cols,
            &rows,
            b.selected,
            focused,
            ListId::SurList,
            hits,
        );
    }
    if let Some(d) = detail {
        if list.is_some() {
            vsep(buf, d.x - 1, d);
        }
        draw_surah_detail(buf, app, d, list.is_none(), hits);
    }
}

fn place_label(rev: &str, lang: Lang) -> &'static str {
    match rev.to_lowercase().as_str() {
        "meccan" | "makkiyah" | "mecca" => t("meccan", lang),
        "medinan" | "madaniyah" | "medina" => t("medinan", lang),
        _ => "",
    }
}

fn draw_surah_detail(buf: &mut Buffer, app: &App, r: Rect, solo: bool, hits: &mut Hits) {
    let cat = catalog();
    let lang = app.lang;
    let n = app.sur_selected();
    let Some(s) = cat.surah(n) else { return };
    let b = app.b(BrowseId::SurDetail);
    let focused = app.cur_focus() == Focus::Detail;
    let x0 = r.x + 2;
    let wmax = r.width.saturating_sub(4);
    let mut y = r.y;
    if solo {
        back_link(buf, app, x0, y, hits);
        y += 1;
    }
    let tw = put(
        buf,
        x0,
        y,
        &format!("{} · {}", s.id, s.transliteration),
        theme::bold(Tok::Text),
        wmax,
    );
    let ar = rtl::shape_arabic(&s.name_arabic, app.rtl);
    let aw = display_width(&ar) as u16;
    if tw + aw + 4 <= wmax {
        put(
            buf,
            r.right().saturating_sub(aw + 2),
            y,
            &ar,
            theme::bold(Tok::Gold),
            aw,
        );
    }
    put(
        buf,
        x0,
        y + 1,
        &format!(
            "{} · {} {} · {}",
            surah_meaning(cat, n, lang),
            s.total_verses,
            t("ayahs", lang),
            place_label(&s.revelation_type, lang)
        ),
        theme::fg(Tok::Text2),
        wmax,
    );
    y += 2;
    let fav = app.library.is_favorite("surah", &serde_json::json!(n));
    action_row(
        buf,
        x0,
        y,
        r.right(),
        &[
            (
                format!("{} {}", icon(Icon::Play), t("play", lang)),
                Act::PlayAll,
                true,
            ),
            (format!("+ {}", tr(lang, "Antrean", "Queue")), Act::AddAll, false),
            fav_btn(app, fav),
        ],
        hits,
    );
    y += 2;
    let preview_h: u16 = if r.height >= 26 {
        7
    } else if r.height >= 20 {
        4
    } else {
        0
    };
    if preview_h > 0 {
        put(
            buf,
            x0,
            y,
            tr(lang, "Pratinjau", "Preview"),
            theme::bold(Tok::Text2),
            wmax,
        );
        let hint = format!("t {}", tr(lang, "baca lengkap", "read all"));
        let hw = display_width(&hint) as u16;
        put(
            buf,
            r.right().saturating_sub(hw + 2),
            y,
            &hint,
            theme::fg(Tok::Dim),
            hw,
        );
        let mut py = y + 1;
        let end = y + preview_h;
        match app.verses_for(n) {
            Some(v) => {
                for verse in v.iter().take(3) {
                    if py >= end {
                        break;
                    }
                    let f = rtl::AyahFormat {
                        width: wmax as usize,
                        align: true,
                        prepare: true,
                        opts: app.rtl,
                        surah: Some(n),
                    };
                    for l in rtl::format_arabic_ayah(&verse.arabic, verse.ayah, f) {
                        if py >= end {
                            break;
                        }
                        super::ui2::put_arabic(buf, x0, py, &l, theme::fg(Tok::Text), wmax);
                        py += 1;
                    }
                    let tr_ = if lang == Lang::Id { &verse.id } else { &verse.en };
                    if py < end && !tr_.is_empty() {
                        put(
                            buf,
                            x0,
                            py,
                            &format!("{}. {tr_}", verse.ayah),
                            theme::fg(Tok::Dim),
                            wmax,
                        );
                        py += 1;
                    }
                }
            }
            None => {
                let msg = app
                    .text
                    .error
                    .clone()
                    .unwrap_or_else(|| t("loading", lang).into());
                put(buf, x0, py, &msg, theme::fg(Tok::Dim), wmax);
            }
        }
        y = end + 1;
    }
    put(
        buf,
        x0,
        y,
        &format!(
            "{} ({})",
            tr(lang, "Dengarkan dengan", "Listen with"),
            b.track_rows()
        ),
        theme::bold(Tok::Text2),
        wmax,
    );
    y += 1;
    let table = Rect::new(r.x, y, r.width, r.bottom().saturating_sub(y));
    let cols = [
        layout::col(18, true, 0),
        layout::col(10, false, 1),
        layout::col(14, true, 2),
    ];
    let header = vec![
        t("reciter", lang).into(),
        t("country", lang).into(),
        t("riwayah", lang).into(),
    ];
    let rows = browse_rows(b, &[1, 2, 3], &[Tok::Text, Tok::Text2, Tok::Dim]);
    draw_table(
        buf,
        table,
        Some(header),
        &cols,
        &rows,
        b.selected,
        focused,
        ListId::SurDetail,
        hits,
    );
}

// ---------- koleksi ----------

pub(super) fn subtabs(buf: &mut Buffer, r: Rect, labels: &[String], active: usize, hits: &mut Hits) {
    let mut x = r.x + 1;
    for (i, l) in labels.iter().enumerate() {
        let st = if i == active {
            theme::active_chip()
        } else {
            theme::chip()
        };
        match chip(buf, x, r.y, l, st, r.right()) {
            Some(rect) => {
                hits.push(rect, Hit::SubTab(i));
                x = rect.right() + 1;
            }
            None => break,
        }
    }
}

fn mark_premium(rows: &mut [TRow], col: usize) {
    for row in rows.iter_mut() {
        if row.cells.get(col).is_some_and(|c| c.text.contains("login")) {
            row.cells[col].text = format!("{} premium", icon(Icon::Lock));
            row.cells[col].style = theme::fg(Tok::Prem);
        }
    }
}

fn draw_koleksi(buf: &mut Buffer, app: &App, area: Rect, hits: &mut Hits) {
    let lang = app.lang;
    let labels: Vec<String> = if area.width < 72 {
        vec![
            "Kol".into(),
            "Grup".into(),
            tr(lang, "Cerita", "Story").into(),
            "MP3".into(),
            "Kat".into(),
        ]
    } else {
        vec![
            t("collections", lang).into(),
            t("groups", lang).into(),
            tr(lang, "Cerita Audio", "Audio Stories").into(),
            "MP3Quran".into(),
            tr(lang, "Katalog", "Catalog").into(),
        ]
    };
    subtabs(
        buf,
        Rect::new(area.x, area.y, area.width, 1),
        &labels,
        app.kol_sub,
        hits,
    );
    let body = Rect::new(area.x, area.y + 2, area.width, area.height.saturating_sub(2));
    let focused = app.cur_focus() == Focus::List;
    match app.kol_sub {
        KOL_KOLEKSI => {
            let (list, detail) = split_panes(app, body, 40);
            if let Some(l) = list {
                let b = app.b(BrowseId::ColList);
                list_header(
                    buf,
                    app,
                    l,
                    t("collections", lang),
                    b.track_rows(),
                    &b.query,
                    focused,
                    hits,
                );
                let cols = [layout::col(14, true, 0), layout::rcol(3, false, 1)];
                let rows = browse_rows(b, &[0, 1], &[Tok::Text, Tok::Dim]);
                let tb = Rect::new(l.x, l.y + 2, l.width, l.height.saturating_sub(2));
                draw_table(
                    buf,
                    tb,
                    None,
                    &cols,
                    &rows,
                    b.selected,
                    focused,
                    ListId::ColList,
                    hits,
                );
            }
            if let Some(d) = detail {
                if list.is_some() {
                    vsep(buf, d.x - 1, d);
                }
                draw_col_detail(buf, app, d, list.is_none(), hits);
            }
        }
        KOL_GRUP => {
            let (list, detail) = split_panes(app, body, 36);
            if let Some(l) = list {
                let b = app.b(BrowseId::GrpList);
                list_header(buf, app, l, t("groups", lang), b.track_rows(), "", focused, hits);
                let cols = [layout::col(14, true, 0), layout::rcol(3, false, 1)];
                let rows = browse_rows(b, &[0, 1], &[Tok::Text, Tok::Dim]);
                let tb = Rect::new(l.x, l.y + 2, l.width, l.height.saturating_sub(2));
                draw_table(
                    buf,
                    tb,
                    None,
                    &cols,
                    &rows,
                    b.selected,
                    focused,
                    ListId::GrpList,
                    hits,
                );
            }
            if let Some(d) = detail {
                if list.is_some() {
                    vsep(buf, d.x - 1, d);
                }
                let b = app.b(BrowseId::GrpDetail);
                let mut y = d.y;
                if list.is_none() {
                    back_link(buf, app, d.x + 2, y, hits);
                    y += 1;
                }
                let slug = match &b.view {
                    View::Group(s) => s.as_str(),
                    _ => "",
                };
                let title = catalog().group(slug).map(|g| g.title.clone()).unwrap_or_default();
                put(
                    buf,
                    d.x + 2,
                    y,
                    &title,
                    theme::bold(Tok::Text),
                    d.width.saturating_sub(4),
                );
                put(
                    buf,
                    d.x + 2,
                    y + 1,
                    &format!("{} reciter · Enter {}", b.track_rows(), tr(lang, "buka", "open")),
                    theme::fg(Tok::Text2),
                    d.width.saturating_sub(4),
                );
                y += 3;
                let tb = Rect::new(d.x, y, d.width, d.bottom().saturating_sub(y));
                draw_two_line_list(buf, app, b, tb, !focused, ListId::GrpDetail, hits);
            }
        }
        KOL_CERITA => {
            let b = app.b(BrowseId::Stories);
            put(
                buf,
                body.x + 2,
                body.y,
                tr(
                    lang,
                    "Cerita nabi — cuplikan gratis bisa diputar; yang berbayar hanya ditampilkan.",
                    "Prophet stories — free previews play; paid ones are listed only.",
                ),
                theme::fg(Tok::Text2),
                body.width.saturating_sub(4),
            );
            let cols = [
                layout::col(18, true, 0),
                layout::col(14, false, 1),
                layout::col(14, true, 2),
            ];
            let mut rows = browse_rows(b, &[0, 1, 2], &[Tok::Text, Tok::Acc, Tok::Dim]);
            mark_premium(&mut rows, 1);
            let tb = Rect::new(body.x, body.y + 2, body.width, body.height.saturating_sub(2));
            draw_table(
                buf,
                tb,
                None,
                &cols,
                &rows,
                b.selected,
                true,
                ListId::Stories,
                hits,
            );
        }
        KOL_MP3 => super::ui2::draw_mp3(buf, app, body, hits),
        _ => super::ui2::draw_catalog(buf, app, body, hits),
    }
}

fn draw_col_detail(buf: &mut Buffer, app: &App, r: Rect, solo: bool, hits: &mut Hits) {
    let lang = app.lang;
    let b = app.b(BrowseId::ColDetail);
    let View::Collection(slug) = &b.view else { return };
    let Some(c) = catalog().collection(slug) else {
        return;
    };
    let x0 = r.x + 2;
    let wmax = r.width.saturating_sub(4);
    let mut y = r.y;
    if solo {
        back_link(buf, app, x0, y, hits);
        y += 1;
    }
    let fav = app.library.is_favorite("collection", &serde_json::json!(c.slug));
    let title = if fav {
        format!("{} {}", c.title, icon(Icon::Star))
    } else {
        c.title.clone()
    };
    put(buf, x0, y, &title, theme::bold(Tok::Text), wmax);
    let sub = if c.subtitle.is_empty() {
        &c.description
    } else {
        &c.subtitle
    };
    put(
        buf,
        x0,
        y + 1,
        &format!("{} {} · {sub}", c.track_count, t("tracks", lang)),
        theme::fg(Tok::Text2),
        wmax,
    );
    y += 2;
    action_row(
        buf,
        x0,
        y,
        r.right(),
        &[
            (
                format!("{} {}", icon(Icon::Play), t("play_all", lang)),
                Act::PlayAll,
                true,
            ),
            (
                format!("{} {}", icon(Icon::Shuffle), t("shuffle", lang)),
                Act::Shuffle,
                false,
            ),
            (format!("+ {}", tr(lang, "Antrean", "Queue")), Act::AddAll, false),
            fav_btn(app, fav),
        ],
        hits,
    );
    y += 2;
    let tb = Rect::new(r.x, y, r.width, r.bottom().saturating_sub(y));
    let cols = [
        layout::rcol(3, false, 0),
        layout::col(16, true, 0),
        layout::col(14, true, 1),
        layout::col(12, false, 2),
    ];
    let header = vec![
        "#".into(),
        t("name", lang).into(),
        t("reciter", lang).into(),
        t("status", lang).into(),
    ];
    let mut rows = browse_rows(b, &[0, 1, 2, 3], &[Tok::Dim, Tok::Text, Tok::Text2, Tok::Acc]);
    mark_premium(&mut rows, 3);
    draw_table(
        buf,
        tb,
        Some(header),
        &cols,
        &rows,
        b.selected,
        app.cur_focus() == Focus::Detail,
        ListId::ColDetail,
        hits,
    );
}

/// Baris tab Katalog (dipakai juga oleh navigasi).
pub fn catalog_rows(app: &App) -> Vec<Vec<String>> {
    super::ui2::catalog_rows(app)
}
