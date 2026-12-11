//! Shared drawing primitives, pane controls, and overlay frames.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use unicode_segmentation::UnicodeSegmentation;

use crate::text::labels::t as translate;
use crate::tui::app::{App, Focus};
use crate::tui::layout::{display_width, truncate_ellipsis, WIDE_COLS};
use crate::tui::mouse::{Act, Hit, Hits, ListId};
use crate::tui::theme::{self, icon, Icon, Tok};

/// Write text (clipped to `maxw` cells). Returns the width written.
pub(in crate::tui) fn put(buf: &mut Buffer, x: u16, y: u16, s: &str, style: Style, maxw: u16) -> u16 {
    if maxw == 0 || y >= buf.area.bottom() || x >= buf.area.right() {
        return 0;
    }
    let maxw = maxw.min(buf.area.right() - x);
    let s = truncate_ellipsis(s, maxw as usize);
    let (nx, _) = buf.set_stringn(x, y, &s, maxw as usize, style);
    nx.saturating_sub(x)
}

/// Clear and style all of `r`.
pub(in crate::tui) fn fill(buf: &mut Buffer, r: Rect, style: Style) {
    let r = r.intersection(buf.area);
    for y in r.top()..r.bottom() {
        for x in r.left()..r.right() {
            let c = &mut buf[(x, y)];
            c.reset();
            c.set_style(style);
        }
    }
}

/// Style the background without erasing the content.
pub(in crate::tui) fn tint(buf: &mut Buffer, r: Rect, style: Style) {
    let r = r.intersection(buf.area);
    buf.set_style(r, style);
}

/// A " label " chip at `x`; None if it does not fit before `max_x`.
pub(in crate::tui) fn chip(
    buf: &mut Buffer,
    x: u16,
    y: u16,
    label: &str,
    style: Style,
    max_x: u16,
) -> Option<Rect> {
    let text = format!(" {label} ");
    let w = display_width(&text) as u16;
    if x.saturating_add(w) > max_x {
        return None;
    }
    put(buf, x, y, &text, style, w);
    Some(Rect::new(x, y, w, 1))
}

pub(in crate::tui) fn hline(buf: &mut Buffer, x: u16, y: u16, w: u16, style: Style) {
    let ch = if theme::ascii() { "-" } else { "─" };
    for i in 0..w {
        put(buf, x + i, y, ch, style, 1);
    }
}

/// Split the area into (list, detail) or a single pane (narrow).
pub(in crate::tui) fn split_panes(app: &App, area: Rect, list_w: u16) -> (Option<Rect>, Option<Rect>) {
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

/// Vertical divider at column `x`.
pub(in crate::tui) fn vsep(buf: &mut Buffer, x: u16, area: Rect) {
    let ch = if theme::ascii() { "|" } else { "│" };
    for y in area.top()..area.bottom() {
        put(buf, x, y, ch, theme::fg(Tok::Border), 1);
    }
}

/// List pane title + filter box.
#[allow(clippy::too_many_arguments)]
pub(in crate::tui) fn list_header(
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
        format!("/ {}", translate("common.filter", app.lang))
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

/// A row of action buttons.
pub(in crate::tui) fn action_row(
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

pub(in crate::tui) fn back_link(buf: &mut Buffer, app: &App, x: u16, y: u16, hits: &mut Hits) -> u16 {
    let label = format!("{} {}  Esc", icon(Icon::Back), translate("common.back", app.lang));
    let w = put(buf, x, y, &label, theme::fg(Tok::Acc), 16);
    hits.push(Rect::new(x, y, w, 1), Hit::Action(Act::Back));
    w
}

pub(in crate::tui) fn fav_btn(app: &App, fav: bool) -> (String, Act, bool) {
    (
        format!(
            "{} {}",
            if fav {
                icon(Icon::Star)
            } else {
                icon(Icon::StarOff)
            },
            translate("library.favorite", app.lang)
        ),
        Act::Favorite,
        false,
    )
}

pub(in crate::tui) fn subtabs(buf: &mut Buffer, r: Rect, labels: &[String], active: usize, hits: &mut Hits) {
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

/// Write a visual Arabic line; ayah markers (Arabic-Indic digits, brackets) are gold.
pub(in crate::tui) fn put_arabic(buf: &mut Buffer, x: u16, y: u16, line: &str, style: Style, maxw: u16) {
    if y >= buf.area.bottom() {
        return;
    }
    let gold = style.patch(theme::fg(Tok::Gold));
    let mut cx = x;
    let end = x.saturating_add(maxw).min(buf.area.right());
    for g in line.graphemes(true) {
        let w = display_width(g) as u16;
        if cx + w > end {
            break;
        }
        let marker = g
            .chars()
            .all(|c| ('\u{0660}'..='\u{0669}').contains(&c) || matches!(c, '(' | ')' | '﴿' | '﴾'));
        if w > 0 {
            buf.set_stringn(cx, y, g, w as usize, if marker { gold } else { style });
        }
        cx += w;
    }
}

/// Wrap plain (Latin) text by word.
pub(in crate::tui) fn wrap_plain(text: &str, width: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let w = display_width(word);
        let cur = display_width(&line);
        if !line.is_empty() && cur + 1 + w > width {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        if display_width(word) > width {
            line.push_str(&truncate_ellipsis(word, width));
        } else {
            line.push_str(word);
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

pub(in crate::tui) fn overlay_box(
    buf: &mut Buffer,
    full: Rect,
    w: u16,
    h: u16,
    y: u16,
    hits: &mut Hits,
) -> Rect {
    hits.push(full, Hit::Absorb);
    let w = w.min(full.width.saturating_sub(2));
    let h = h.min(full.height.saturating_sub(y + 1));
    let r = Rect::new(full.x + (full.width - w) / 2, full.y + y, w, h);
    fill(buf, r, theme::on(Tok::Text, Tok::Bg2));
    if theme::rich() && r.height >= 3 {
        for x in r.left()..r.right() {
            put(buf, x, r.y, "▔", theme::on(Tok::Acc, Tok::Bg2), 1);
        }
    }
    hits.push(r, Hit::Area(ListId::Palette));
    r
}
