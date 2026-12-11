//! Command palette and keyboard help overlays.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use crate::text::labels::{t as translate, Lang};
use crate::tui::app::App;
use crate::tui::layout::{self, display_width, pad_to};
use crate::tui::mouse::{Hit, Hits, ListId};
use crate::tui::palette;
use crate::tui::theme::{self, icon, Icon, Tok};
use crate::tui::widgets::primitives::{fill, overlay_box, put};

pub(in crate::tui) fn draw_palette(buf: &mut Buffer, app: &App, full: Rect, hits: &mut Hits) {
    let lang = app.lang;
    let r = overlay_box(buf, full, 84, 22, if full.height >= 20 { 2 } else { 1 }, hits);
    let x0 = r.x + 2;
    let w = r.width.saturating_sub(4);
    let y = r.y + 1;
    let q = &app.palette.query;
    let shown = if q.is_empty() {
        translate("palette.search_prompt", lang).to_string()
    } else {
        q.clone()
    };
    let pst = if q.is_empty() {
        theme::on(Tok::Dim, Tok::Bg3)
    } else {
        theme::on(Tok::Text, Tok::Bg3).add_modifier(Modifier::BOLD)
    };
    fill(buf, Rect::new(x0, y, w, 1), theme::bg(Tok::Bg3));
    let used = put(
        buf,
        x0 + 1,
        y,
        &format!("{} {shown}", icon(Icon::More)),
        pst,
        w.saturating_sub(2),
    );
    if !q.is_empty() {
        put(buf, x0 + 1 + used, y, "▏", theme::on(Tok::Acc, Tok::Bg3), 1);
    }
    let items = palette::items(app, q);
    let area = Rect::new(r.x, y + 2, r.width, r.bottom().saturating_sub(y + 2));
    let visible = area.height as usize;
    let sel = app.palette.selected.min(items.len().saturating_sub(1));
    let offset = hits.view_offset(ListId::Palette, sel, items.len(), visible);
    if items.is_empty() {
        put(
            buf,
            x0,
            area.y,
            translate("palette.no_results", lang),
            theme::on(Tok::Dim, Tok::Bg2),
            w,
        );
    }
    for (k, (i, it)) in items.iter().enumerate().skip(offset).take(visible).enumerate() {
        let ly = area.y + k as u16;
        let line = Rect::new(r.x + 1, ly, r.width.saturating_sub(2), 1);
        let is_sel = i == sel;
        let bgt = if is_sel { Tok::Sel } else { Tok::Bg2 };
        if is_sel {
            fill(buf, line, theme::bg(Tok::Sel));
        }
        put(buf, x0, ly, &pad_to(it.group, 12), theme::on(Tok::Dim, bgt), 12);
        let hw = display_width(&it.hint) as u16;
        let lw = w.saturating_sub(14 + hw + 2);
        put(
            buf,
            x0 + 13,
            ly,
            &it.label,
            theme::on(Tok::Text, bgt).add_modifier(if is_sel { Modifier::BOLD } else { Modifier::empty() }),
            lw,
        );
        if hw > 0 && hw < w / 2 {
            let hint_tok = if it.group == translate("nav.surah", lang) {
                Tok::Gold
            } else {
                Tok::Dim
            };
            put(buf, x0 + w - hw, ly, &it.hint, theme::on(hint_tok, bgt), hw);
        }
        hits.push(
            line,
            Hit::Row {
                list: ListId::Palette,
                index: i,
            },
        );
    }
}

pub(in crate::tui) fn draw_help(buf: &mut Buffer, app: &App, full: Rect, hits: &mut Hits) {
    let groups = layout::full_help(app.lang);
    let r = overlay_box(buf, full, 100, full.height.saturating_sub(2), 1, hits);
    let two = r.width >= 90;
    let colw = if two {
        (r.width - 6) / 2
    } else {
        r.width.saturating_sub(4)
    };
    let mut lines: Vec<Vec<(String, Style)>> = Vec::new();
    // media-control status (subtle indicator)
    let os = if app.media_controls {
        app.media_status.label(app.lang == Lang::Id)
    } else {
        translate("common.off", app.lang).to_string()
    };
    let term = if app.kb_media {
        translate("media.kitty_on", app.lang)
    } else {
        translate("media.terminal_unavailable", app.lang)
    };
    for (k, v) in [
        (translate("media.os", app.lang), os),
        (translate("media.terminal", app.lang), term.to_string()),
        (translate("theme.title", app.lang), {
            let t = theme::current();
            format!(
                "{} {} · {} · Ctrl+T",
                t.name,
                t.kind.icon(),
                theme::profile().label(app.lang == Lang::Id)
            )
        }),
    ] {
        lines.push(vec![
            (pad_to(k, 18), theme::on(Tok::Dim, Tok::Bg2)),
            (v, theme::on(Tok::Dim, Tok::Bg2)),
        ]);
    }
    lines.push(vec![]);
    for (title, keys) in &groups {
        lines.push(vec![(
            title.to_string(),
            theme::on(Tok::Gold, Tok::Bg2).add_modifier(Modifier::BOLD),
        )]);
        for (k, a) in keys {
            lines.push(vec![
                (pad_to(k, 18), theme::on(Tok::Acc, Tok::Bg2)),
                (a.to_string(), theme::on(Tok::Text2, Tok::Bg2)),
            ]);
        }
        lines.push(vec![]);
    }
    let title = translate("help.title", app.lang);
    put(
        buf,
        r.x + 2,
        r.y + 1,
        title,
        theme::on(Tok::Text, Tok::Bg2).add_modifier(Modifier::BOLD),
        r.width.saturating_sub(4),
    );
    let body_h = r.height.saturating_sub(3) as usize;
    let per_col = if two {
        lines.len().div_ceil(2).max(body_h.min(lines.len()))
    } else {
        lines.len()
    };
    let cols: Vec<&[Vec<(String, Style)>]> = if two {
        let split = per_col.min(lines.len());
        // do not split a group: find the nearest blank line
        let mut cut = split;
        while cut > 0 && cut < lines.len() && !lines[cut - 1].is_empty() {
            cut -= 1;
        }
        if cut == 0 {
            cut = split;
        }
        vec![&lines[..cut], &lines[cut..]]
    } else {
        vec![&lines[..]]
    };
    let scroll = app.help_scroll as usize;
    for (ci, col) in cols.iter().enumerate() {
        let x = r.x + 2 + ci as u16 * (colw + 2);
        for (k, l) in col.iter().skip(scroll).take(body_h).enumerate() {
            let y = r.y + 3 + k as u16;
            let mut cx = x;
            for (text, st) in l {
                cx += put(buf, cx, y, text, *st, (x + colw).saturating_sub(cx));
            }
        }
    }
}
