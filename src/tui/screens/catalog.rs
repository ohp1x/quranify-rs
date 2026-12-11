use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::catalog::Access;
use crate::text::labels::t as translate;
use crate::text::rtl;
use crate::tui::app::{App, CATALOG_TYPES};
use crate::tui::layout;
use crate::tui::mouse::{Hit, Hits, ListId};
use crate::tui::qf::surah_meaning;
use crate::tui::theme::{self, Tok};
use crate::tui::widgets::primitives::{chip, put};
use crate::tui::widgets::table::{draw_table, tc, TRow};

pub(in crate::tui) fn draw_catalog(buf: &mut Buffer, app: &App, area: Rect, hits: &mut Hits) {
    let mut x = area.x + 1;
    let type_labels = [
        "catalog.type_reciters",
        "catalog.type_collections",
        "catalog.type_reciter_groups",
        "catalog.type_stories",
        "catalog.type_surahs",
        "catalog.type_languages",
    ];
    for (i, key) in type_labels.iter().enumerate() {
        let st = if i == app.catalog_type {
            theme::active_chip()
        } else {
            theme::chip()
        };
        match chip(buf, x, area.y, translate(key, app.lang), st, area.right()) {
            Some(r) => {
                hits.push(r, Hit::Filter(i));
                x = r.right() + 1;
            }
            None => break,
        }
    }
    put(
        buf,
        area.x + 2,
        area.y + 1,
        &app.catalog_notice()
            .unwrap_or_else(|| translate("catalog.type_hint", app.lang).into()),
        theme::fg(Tok::Dim),
        area.width.saturating_sub(4),
    );
    let cols = [
        layout::col(4, false, 1),
        layout::col(16, true, 0),
        layout::col(6, false, 2),
        layout::col(6, false, 3),
        layout::col(10, true, 4),
    ];
    let rows: Vec<TRow> = catalog_rows(app)
        .into_iter()
        .map(|r| TRow {
            cells: r
                .into_iter()
                .enumerate()
                .map(|(k, c)| {
                    let tok = [Tok::Dim, Tok::Text, Tok::Text2, Tok::Acc, Tok::Dim][k.min(4)];
                    tc(c, theme::fg(tok))
                })
                .collect(),
            section: false,
            mark: None,
        })
        .collect();
    let header = vec![
        "ID".into(),
        translate("common.name", app.lang).into(),
        String::new(),
        String::new(),
        String::new(),
    ];
    let tb = Rect::new(area.x, area.y + 3, area.width, area.height.saturating_sub(3));
    draw_table(
        buf,
        tb,
        Some(header),
        &cols,
        &rows,
        app.catalog_sel,
        true,
        ListId::Catalog,
        hits,
    );
}
pub fn catalog_rows(app: &App) -> Vec<Vec<String>> {
    let cat = app.catalog();
    match CATALOG_TYPES[app.catalog_type] {
        "reciters" => cat
            .reciters
            .iter()
            .map(|r| {
                vec![
                    r.id.to_string(),
                    r.name.clone(),
                    r.country_code.clone().unwrap_or_default(),
                    translate(
                        match r.access() {
                            Access::Stream => "catalog.access_stream",
                            Access::StreamCollection => "catalog.access_collection",
                            Access::NoAudio => "catalog.access_no_audio",
                        },
                        app.lang,
                    )
                    .into(),
                    r.slug.clone().unwrap_or_default(),
                ]
            })
            .collect(),
        "collections" => cat
            .surah_collections
            .iter()
            .map(|c| {
                vec![
                    c.slug.clone(),
                    c.title.clone(),
                    c.track_count.to_string(),
                    c.is_special.to_string(),
                    c.page.clone(),
                ]
            })
            .collect(),
        "reciter-collections" => cat
            .reciter_collections
            .iter()
            .map(|g| {
                vec![
                    g.slug.clone(),
                    g.title.clone(),
                    g.reciter_ids.len().to_string(),
                    String::new(),
                    g.page.clone(),
                ]
            })
            .collect(),
        "stories" => cat
            .audio_stories
            .iter()
            .map(|s| {
                vec![
                    s.id.to_string(),
                    s.title.clone(),
                    translate(
                        if s.is_free_preview() {
                            "catalog.free_preview_lower"
                        } else {
                            "catalog.story_gated"
                        },
                        app.lang,
                    )
                    .into(),
                    s.languages.len().to_string(),
                    s.description.chars().take(60).collect(),
                ]
            })
            .collect(),
        "surahs" => cat
            .surahs
            .iter()
            .map(|s| {
                vec![
                    s.id.to_string(),
                    s.transliteration.clone(),
                    rtl::shape_arabic(&s.name_arabic, app.rtl),
                    s.total_verses.to_string(),
                    surah_meaning(cat, s.id, app.lang),
                ]
            })
            .collect(),
        _ => cat
            .site_languages
            .iter()
            .map(|l| {
                vec![
                    l.code.clone(),
                    l.name.clone(),
                    rtl::shape_arabic(&l.native, app.rtl),
                    l.dir.clone(),
                    l.url.clone(),
                ]
            })
            .collect(),
    }
}
