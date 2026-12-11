use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use crate::text::labels::{self, t as translate, Lang};
use crate::tui::app::{on_off, App};
use crate::tui::layout::display_width;
use crate::tui::mouse::{Hit, Hits, ListId};
use crate::tui::theme::{self, Tok};
use crate::tui::theme_file;
use crate::tui::widgets::primitives::{overlay_box, put, tint, wrap_plain};

/// Theme picker: list on the left (swatch, name, kind), info on the right, live preview.
pub(in crate::tui) fn draw_theme_picker(buf: &mut Buffer, app: &App, full: Rect, hits: &mut Hits) {
    let lang = app.lang;
    let id = lang == Lang::Id;
    let n = app.themes.themes.len() as u16;
    let h = (n + 8).max(18);
    let r = overlay_box(buf, full, 88, h, if full.height >= h + 4 { 2 } else { 1 }, hits);
    hits.push(r, Hit::Area(ListId::Themes));
    let sel = app.theme_pick.as_ref().map(|p| p.sel).unwrap_or(0);
    let cur = theme::current();
    let title = format!(
        "{} {}",
        if theme::ascii() { "*" } else { "◐" },
        translate("theme.title", lang)
    );
    put(
        buf,
        r.x + 2,
        r.y + 1,
        &title,
        theme::on(Tok::Gold, Tok::Bg2).add_modifier(Modifier::BOLD),
        20,
    );
    let note = translate("theme.live_preview", lang);
    let nw = display_width(note) as u16;
    if r.width > nw + 24 {
        put(
            buf,
            r.right() - nw - 2,
            r.y + 1,
            note,
            theme::on(Tok::Dim, Tok::Bg2),
            nw,
        );
    }
    let two = r.width >= 70;
    let lw = if two {
        38u16.min(r.width.saturating_sub(4))
    } else {
        r.width.saturating_sub(4)
    };
    let x0 = r.x + 2;
    let top = r.y + 3;
    let body_h = r.height.saturating_sub(6);
    let scroll = (sel as u16).saturating_sub(body_h.saturating_sub(1));
    for (i, t) in app.themes.themes.iter().enumerate().skip(scroll as usize) {
        let y = top + i as u16 - scroll;
        if y >= top + body_h {
            break;
        }
        let is_sel = i == sel;
        let bgt = if is_sel { Tok::Sel } else { Tok::Bg2 };
        let line = Rect::new(x0, y, lw, 1);
        if is_sel {
            tint(buf, line, theme::selected());
            put(buf, x0, y, "▌", theme::on(Tok::BorderFocus, bgt), 1);
        }
        let mut x = x0 + 2;
        for tok in [Tok::Bg0, Tok::Bg2, Tok::Acc, Tok::Gold, Tok::Text] {
            let s = t.get(tok);
            let st = match s.color() {
                Some(c) => Style::default().fg(c),
                None => Style::default(),
            };
            put(buf, x, y, if theme::ascii() { "#" } else { "█" }, st, 1);
            x += 1;
        }
        let saved = app.settings.theme == t.id;
        let mut name = t.name.clone();
        if t.is_custom() {
            name.push_str(translate("theme.custom_label", lang));
        }
        if !app.themes.warnings_for(t).is_empty() {
            name.push_str(" ⚠");
        }
        let nst = if is_sel {
            theme::selected()
        } else {
            theme::on(Tok::Text2, Tok::Bg2)
        };
        let tag = format!(
            "{}{} {}",
            if saved { "✓ " } else { "" },
            t.kind.icon(),
            t.kind.label(id)
        );
        let tw = display_width(&tag) as u16;
        put(buf, x + 1, y, &name, nst, lw.saturating_sub(x - x0 + 2 + tw));
        put(
            buf,
            x0 + lw - tw,
            y,
            &tag,
            if is_sel {
                theme::selected()
            } else {
                theme::on(Tok::Dim, Tok::Bg2)
            },
            tw,
        );
        hits.push(
            line,
            Hit::Row {
                list: ListId::Themes,
                index: i,
            },
        );
    }
    // right pane: the previewed theme
    if two {
        let rx = x0 + lw + 3;
        let rw = r.right().saturating_sub(rx + 2);
        for y in top..top + body_h {
            put(
                buf,
                rx - 2,
                y,
                if theme::ascii() { "|" } else { "│" },
                theme::on(Tok::Border, Tok::Bg2),
                1,
            );
        }
        let t = app.themes.themes.get(sel).unwrap_or(&cur);
        let mut y = top;
        let nm = put(
            buf,
            rx,
            y,
            &t.name,
            theme::on(Tok::Text, Tok::Bg2).add_modifier(Modifier::BOLD),
            rw,
        );
        let origin = match &t.extends {
            Some(b) if t.is_custom() => {
                format!(
                    "· {} · {} {b}",
                    t.kind.label(id),
                    translate("theme.extends", lang)
                )
            }
            _ => format!("· {} · {}", t.kind.label(id), translate("theme.built_in", lang)),
        };
        put(
            buf,
            rx + nm + 1,
            y,
            &origin,
            theme::on(Tok::Dim, Tok::Bg2),
            rw.saturating_sub(nm + 1),
        );
        y += 2;
        for l in wrap_plain(t.describe(id), rw as usize).into_iter().take(2) {
            put(buf, rx, y, &l, theme::on(Tok::Text2, Tok::Bg2), rw);
            y += 1;
        }
        y += 1;
        let bg = t.get(Tok::Bg0).rgb;
        let rows = [
            (translate("theme.sample_text", lang), Tok::Text),
            (translate("theme.sample_text_secondary", lang), Tok::Text2),
            (translate("theme.sample_dim", lang), Tok::Dim),
            (translate("theme.sample_accent", lang), Tok::Acc),
            (translate("theme.sample_gold", lang), Tok::Gold),
        ];
        for (label, tok) in rows {
            if y >= top + body_h {
                break;
            }
            let c = theme_file::contrast(t.get(tok).rgb, bg);
            let grade = if c >= 7.0 {
                "AAA"
            } else if c >= 4.5 {
                "AA"
            } else {
                "<AA"
            };
            put(
                buf,
                rx,
                y,
                if theme::ascii() { "##" } else { "██" },
                theme::on(tok, Tok::Bg2),
                2,
            );
            put(buf, rx + 3, y, label, theme::on(tok, Tok::Bg2), 9);
            put(
                buf,
                rx + 13,
                y,
                &format!("{c:.1}:1 {grade}"),
                theme::on(Tok::Dim, Tok::Bg2),
                rw.saturating_sub(13),
            );
            y += 1;
        }
        y += 1;
        if y < top + body_h {
            let auto = format!(
                "{}: {}",
                translate("theme.follow_terminal", lang),
                on_off(lang, app.settings.theme_auto)
            );
            put(buf, rx, y, &auto, theme::on(Tok::Text2, Tok::Bg2), rw);
            y += 1;
        }
        if y < top + body_h {
            let prof = format!(
                "{}: {}",
                translate("theme.color_mode", lang),
                theme::profile().label(lang == Lang::Id)
            );
            put(buf, rx, y, &prof, theme::on(Tok::Dim, Tok::Bg2), rw);
            y += 1;
        }
        if theme::profile() == theme::Profile::Mono && y < top + body_h {
            put(
                buf,
                rx,
                y,
                translate("theme.no_color", lang),
                theme::on(Tok::Warn, Tok::Bg2),
                rw,
            );
            y += 1;
        }
        for wmsg in app.themes.warnings_for(t).into_iter().take(2) {
            if y >= top + body_h {
                break;
            }
            let short = wmsg.rsplit(": ").next().unwrap_or(wmsg);
            put(
                buf,
                rx,
                y,
                &format!("⚠ {short}"),
                theme::on(Tok::Warn, Tok::Bg2),
                rw,
            );
            y += 1;
        }
    }
    // footer
    let fy = r.bottom().saturating_sub(2);
    let dir = app.themes_dir();
    let hint = labels::format("theme.custom_path", lang, &[("path", &dir.display().to_string())]);
    put(
        buf,
        x0,
        fy,
        &hint,
        theme::on(Tok::Dim, Tok::Bg2),
        r.width.saturating_sub(4),
    );
}
