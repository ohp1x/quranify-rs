use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;

use crate::catalog::{Access, QfReciter};
use crate::text::labels::{self, t as translate};
use crate::text::rtl;
use crate::tui::app::{App, BrowseId, Focus};
use crate::tui::layout::{self, display_width, truncate_ellipsis};
use crate::tui::mouse::{Act, Hit, Hits, ListId};
use crate::tui::qf::{usable_moshafs, Browse, RowAction};
use crate::tui::theme::{self, icon, Icon, Tok};
use crate::tui::widgets::primitives::{
    action_row, back_link, chip, fav_btn, fill, list_header, put, split_panes, tint, vsep,
};
use crate::tui::widgets::table::{browse_rows, draw_table};

fn arabic_name(r: &QfReciter, app: &App) -> String {
    r.name_other_languages
        .iter()
        .find(|n| n.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)))
        .map(|n| rtl::shape_arabic(n, app.rtl))
        .unwrap_or_default()
}

pub(super) fn initials(name: &str) -> String {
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

pub(in crate::tui) fn draw_reciter(buf: &mut Buffer, app: &App, area: Rect, hits: &mut Hits) {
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
    let lang = app.lang;
    let b = app.b(BrowseId::RecList);
    let focused = app.cur_focus() == Focus::List;
    list_header(
        buf,
        app,
        r,
        translate("catalog.reciter", lang),
        b.track_rows(),
        &b.query,
        focused,
        hits,
    );
    let y = r.y + 1;
    let mut x = r.x + 1;
    let none = b.filters.group.is_none() && b.filters.country.is_none() && b.filters.riwayah.is_none();
    let chips = [
        (translate("common.all", lang).to_string(), none, 0usize),
        (
            b.filters
                .group
                .clone()
                .unwrap_or_else(|| translate("catalog.group", lang).into()),
            b.filters.group.is_some(),
            1,
        ),
        (
            b.filters
                .country
                .clone()
                .unwrap_or_else(|| translate("catalog.country", lang).into()),
            b.filters.country.is_some(),
            2,
        ),
        (
            b.filters
                .riwayah
                .clone()
                .unwrap_or_else(|| translate("catalog.riwayah", lang).into()),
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

/// Two-line reciter list (name / country · riwayah).
pub(super) fn draw_two_line_list(
    buf: &mut Buffer,
    app: &App,
    b: &Browse,
    area: Rect,
    focused: bool,
    list: ListId,
    hits: &mut Hits,
) {
    let cat = app.catalog();
    let row_h: u16 = if area.height >= 12 { 2 } else { 1 };
    let visible = (area.height / row_h) as usize;
    let sel = b.selected;
    let offset = hits.view_offset(list, sel, b.rows.len(), visible);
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
    let cat = app.catalog();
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
        Access::Stream => translate("catalog.playable", lang),
        Access::StreamCollection => translate("catalog.collection_only", lang),
        Access::NoAudio => translate("catalog.no_audio", lang),
    };
    put(buf, tx, y + 1, ic, theme::fg(tok), 1);
    put(
        buf,
        tx + 2,
        y + 1,
        &labels::format(
            "catalog.reciter_details",
            lang,
            &[
                ("country", rec.country_name.as_deref().unwrap_or_default()),
                ("surahs", &n.to_string()),
                ("riwayahs", &moshafs.len().to_string()),
                ("status", status),
            ],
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
                format!("{} {}", icon(Icon::Play), translate("common.play_all", lang)),
                Act::PlayAll,
                true,
            ),
            (
                format!("{} {}", icon(Icon::Shuffle), translate("player.shuffle", lang)),
                Act::Shuffle,
                false,
            ),
            (
                format!("+ {}", translate("player.queue", lang)),
                Act::AddAll,
                false,
            ),
            fav_btn(app, fav),
        ],
        hits,
    );
    y += if tall { 2 } else { 1 };
    let table = Rect::new(r.x, y, r.width, r.bottom().saturating_sub(y));
    if b.rows.is_empty() {
        let msg = rec
            .reason
            .clone()
            .unwrap_or_else(|| translate("catalog.no_public_audio_online", lang).into());
        put(buf, x0, y, &msg, theme::fg(Tok::Prem), wmax);
        return;
    }
    let playing = app
        .current_track()
        .filter(|t| t.reciter_id == id)
        .map(|t| t.surah);
    if b.columns.len() == 6 {
        // # | Surah | Meaning | Ayahs | Place | Arabic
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
            translate("nav.surah", lang).into(),
            translate("reading.meaning", lang).into(),
            translate("reading.ayahs", lang).into(),
            translate("reading.place", lang).into(),
            translate("reading.arabic", lang).into(),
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
            translate("common.name", lang).into(),
            translate("reading.arabic", lang).into(),
            translate("catalog.collections", lang).into(),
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
