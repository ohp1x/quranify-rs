//! Top bar, bottom navigation, and contextual keyboard hints.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::text::labels::t as translate;
use crate::tui::app::{App, Tab};
use crate::tui::layout::{self, display_width, WIDE_COLS};
use crate::tui::mouse::{Hit, Hits};
use crate::tui::theme::{self, icon, Icon, Tok};

use super::primitives::{chip, fill, put, tint};

pub(in crate::tui) fn draw_top(buf: &mut Buffer, app: &App, r: Rect, hits: &mut Hits) {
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
    // right: language + search
    let lang_label = format!(" {} ", lang.code().to_uppercase());
    let lw = display_width(&lang_label) as u16;
    let lang_x = r.right().saturating_sub(lw + 1);
    put(buf, lang_x, r.y, &lang_label, theme::chip(), lw);
    hits.push(Rect::new(lang_x, r.y, lw, 1), Hit::Lang);
    let right_limit = lang_x.saturating_sub(1);
    if wide {
        for (i, tab) in Tab::SECTIONS.iter().enumerate() {
            let parent = app.tab.is_reader() && app.prev_tab == *tab;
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
        if app.tab.is_reader() {
            let label = app.tab.label(lang);
            if let Some(rect) = chip(
                buf,
                x + 1,
                r.y,
                label,
                theme::active_chip(),
                right_limit.saturating_sub(14),
            ) {
                if app.tab == Tab::NowPlaying {
                    hits.push(rect, Hit::NowPlaying);
                }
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
    // search box → palette
    let avail = right_limit.saturating_sub(x + 2);
    let search = if avail >= 44 {
        format!(" / {}   Ctrl+P ", translate("palette.search_full", lang))
    } else if avail >= 24 {
        format!(" / {}  Ctrl+P ", translate("palette.search_short", lang))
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

pub(in crate::tui) fn draw_nav(buf: &mut Buffer, app: &App, r: Rect, hits: &mut Hits) {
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
        let parent = app.tab.is_reader() && app.prev_tab == *tab;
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

pub(in crate::tui) fn draw_hint(buf: &mut Buffer, app: &App, r: Rect, _hits: &mut Hits) {
    fill(buf, r, theme::on(Tok::Dim, Tok::Bg0));
    let help = format!("? {}", translate("help.title_short", app.lang));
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
