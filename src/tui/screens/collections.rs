use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::catalog::draw_catalog;
use super::mp3quran::draw_mp3;
use super::reciters::draw_two_line_list;
use crate::text::labels::{self, t as translate};
use crate::tui::app::{App, BrowseId, Focus, COLL_COLLECTIONS, COLL_GROUPS, COLL_MP3, COLL_STORIES};
use crate::tui::layout;
use crate::tui::mouse::{Act, Hits, ListId};
use crate::tui::qf::View;
use crate::tui::theme::{self, icon, Icon, Tok};
use crate::tui::widgets::primitives::{
    action_row, back_link, fav_btn, list_header, put, split_panes, subtabs, vsep,
};
use crate::tui::widgets::table::{browse_rows, draw_table, TRow};

fn mark_premium(rows: &mut [TRow], col: usize) {
    for row in rows.iter_mut() {
        if row.cells.get(col).is_some_and(|c| c.text.contains("login")) {
            row.cells[col].text = format!("{} premium", icon(Icon::Lock));
            row.cells[col].style = theme::fg(Tok::Prem);
        }
    }
}

pub(in crate::tui) fn draw_collections(buf: &mut Buffer, app: &App, area: Rect, hits: &mut Hits) {
    let lang = app.lang;
    let labels: Vec<String> = if area.width < 72 {
        vec![
            translate("nav.collections_shorter", lang).into(),
            translate("catalog.groups", lang).into(),
            translate("nav.story_short", lang).into(),
            "MP3".into(),
            translate("nav.catalog_short", lang).into(),
        ]
    } else {
        vec![
            translate("catalog.collections", lang).into(),
            translate("catalog.groups", lang).into(),
            translate("nav.audio_stories", lang).into(),
            "MP3Quran".into(),
            translate("nav.tab_catalog", lang).into(),
        ]
    };
    subtabs(
        buf,
        Rect::new(area.x, area.y, area.width, 1),
        &labels,
        app.coll_sub,
        hits,
    );
    let body = Rect::new(area.x, area.y + 2, area.width, area.height.saturating_sub(2));
    if matches!(app.coll_sub, COLL_COLLECTIONS | COLL_GROUPS | COLL_STORIES)
        && app.catalog().surah_collections.is_empty()
        && app.catalog().reciter_collections.is_empty()
        && app.catalog().audio_stories.is_empty()
    {
        if let Some(notice) = app.catalog_notice() {
            put(
                buf,
                body.x + 2,
                body.y,
                &notice,
                theme::fg(Tok::Dim),
                body.width.saturating_sub(4),
            );
            return;
        }
    }
    let focused = app.cur_focus() == Focus::List;
    match app.coll_sub {
        COLL_COLLECTIONS => {
            let (list, detail) = split_panes(app, body, 40);
            if let Some(l) = list {
                let b = app.b(BrowseId::ColList);
                list_header(
                    buf,
                    app,
                    l,
                    translate("catalog.collections", lang),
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
        COLL_GROUPS => {
            let (list, detail) = split_panes(app, body, 36);
            if let Some(l) = list {
                let b = app.b(BrowseId::GrpList);
                list_header(
                    buf,
                    app,
                    l,
                    translate("catalog.groups", lang),
                    b.track_rows(),
                    "",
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
                let title = app
                    .catalog()
                    .group(slug)
                    .map(|g| g.title.clone())
                    .unwrap_or_default();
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
                    &labels::format(
                        "catalog.group_details",
                        lang,
                        &[("count", &b.track_rows().to_string())],
                    ),
                    theme::fg(Tok::Text2),
                    d.width.saturating_sub(4),
                );
                y += 3;
                let tb = Rect::new(d.x, y, d.width, d.bottom().saturating_sub(y));
                draw_two_line_list(buf, app, b, tb, !focused, ListId::GrpDetail, hits);
            }
        }
        COLL_STORIES => {
            let b = app.b(BrowseId::Stories);
            put(
                buf,
                body.x + 2,
                body.y,
                translate("catalog.story_access_help", lang),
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
        COLL_MP3 => draw_mp3(buf, app, body, hits),
        _ => draw_catalog(buf, app, body, hits),
    }
}

fn draw_col_detail(buf: &mut Buffer, app: &App, r: Rect, solo: bool, hits: &mut Hits) {
    let lang = app.lang;
    let b = app.b(BrowseId::ColDetail);
    let View::Collection(slug) = &b.view else { return };
    let Some(c) = app.catalog().collection(slug) else {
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
        &format!("{} {} · {sub}", c.track_count, translate("catalog.tracks", lang)),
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
        translate("common.name", lang).into(),
        translate("catalog.reciter", lang).into(),
        translate("common.status", lang).into(),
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
