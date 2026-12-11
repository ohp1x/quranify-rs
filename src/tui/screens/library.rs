use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::providers::http::DlStatus;
use crate::text::labels::{self, t as translate};
use crate::tui::app::{App, BrowseId, QueueStatus, LIB_LIBRARY, LIB_QUEUE};
use crate::tui::layout;
use crate::tui::mouse::{Hits, ListId};
use crate::tui::theme::{self, Tok};
use crate::tui::widgets::primitives::{put, subtabs};
use crate::tui::widgets::queue::draw_queue_panel;
use crate::tui::widgets::table::{browse_rows, draw_table, tc, TRow};

pub(in crate::tui) fn draw_library(buf: &mut Buffer, app: &App, area: Rect, hits: &mut Hits) {
    let lang = app.lang;
    let dl = app.queue.items.len();
    let labels = vec![
        translate("library.favorites_and_history", lang).to_string(),
        format!("{} {}", translate("player.queue", lang), app.queue_len()),
        if dl > 0 {
            format!("{} {dl}", translate("library.downloads", lang))
        } else {
            translate("library.downloads", lang).to_string()
        },
    ];
    let labels = if area.width < 60 {
        vec![
            translate("library.favorites_short", lang).to_string(),
            translate("player.queue", lang).to_string(),
            translate("library.downloads_short", lang).to_string(),
        ]
    } else {
        labels
    };
    subtabs(
        buf,
        Rect::new(area.x, area.y, area.width, 1),
        &labels,
        app.lib_sub,
        hits,
    );
    let body = Rect::new(area.x, area.y + 2, area.width, area.height.saturating_sub(2));
    match app.lib_sub {
        LIB_LIBRARY => {
            let b = app.b(BrowseId::Library);
            let cols = [layout::col(20, true, 0), layout::col(10, false, 1)];
            let rows = browse_rows(b, &[0, 1], &[Tok::Text, Tok::Dim]);
            if b.track_rows() == 0 {
                put(
                    buf,
                    body.x + 2,
                    body.y,
                    translate("library.no_favorites", lang),
                    theme::fg(Tok::Dim),
                    body.width.saturating_sub(4),
                );
            }
            let tb = Rect::new(body.x, body.y + 1, body.width, body.height.saturating_sub(1));
            draw_table(
                buf,
                tb,
                None,
                &cols,
                &rows,
                b.selected,
                true,
                ListId::Library,
                hits,
            );
        }
        LIB_QUEUE => draw_queue_panel(buf, app, body, ListId::PlayQueue, true, hits),
        _ => draw_downloads(buf, app, body, hits),
    }
}

fn draw_downloads(buf: &mut Buffer, app: &App, r: Rect, hits: &mut Hits) {
    let lang = app.lang;
    let q = &app.queue;
    let x0 = r.x + 2;
    let w = r.width.saturating_sub(4);
    let done = q
        .items
        .iter()
        .filter(|i| matches!(i.status, QueueStatus::Finished(..)))
        .count();
    let total = q.items.len();
    let ratio = if total == 0 {
        0.0
    } else {
        done as f64 / total as f64
    };
    let activity = if q.running {
        translate("downloads.running_hint", lang)
    } else {
        ""
    };
    let info = labels::format(
        "downloads.progress",
        lang,
        &[
            ("done", &done.to_string()),
            ("total", &total.to_string()),
            (
                "size",
                &crate::providers::http::fmt_bytes(q.items.iter().map(|i| i.bytes).sum()),
            ),
            ("activity", activity),
        ],
    );
    let iw = put(buf, x0, r.y, &info, theme::fg(Tok::Text2), w);
    let bar_w = w.saturating_sub(iw + 2).min(40);
    if bar_w >= 6 {
        let filled = ((bar_w as f64) * ratio).round() as u16;
        let (on, off) = if theme::ascii() {
            ("#", "-")
        } else {
            ("━", "─")
        };
        let bx = x0 + iw + 2;
        for i in 0..bar_w {
            let (ch, tk) = if i < filled {
                (on, Tok::Acc)
            } else {
                (off, Tok::Border)
            };
            put(buf, bx + i, r.y, ch, theme::fg(tk), 1);
        }
    }
    let dest = format!(
        "MP3Quran → {}  ·  {}",
        app.settings.out_path().join("audio").display(),
        translate("downloads.quranify_stream_only", lang)
    );
    put(buf, x0, r.y + 1, &dest, theme::fg(Tok::Dim), w);
    let tb = Rect::new(r.x, r.y + 3, r.width, r.height.saturating_sub(3));
    if q.items.is_empty() {
        put(
            buf,
            x0,
            tb.y,
            translate("downloads.empty", lang),
            theme::fg(Tok::Dim),
            w,
        );
        return;
    }
    let cols = [
        layout::col(20, true, 0),
        layout::col(10, false, 1),
        layout::rcol(9, false, 2),
        layout::rcol(4, false, 1),
    ];
    let rows: Vec<TRow> = q
        .items
        .iter()
        .map(|i| {
            let pct = match i.expected {
                Some(e) if e > 0 => format!("{}%", (i.bytes * 100 / e).min(100)),
                _ => String::new(),
            };
            let stok = match i.status {
                QueueStatus::Queued => Tok::Dim,
                QueueStatus::Downloading | QueueStatus::Finished(DlStatus::Ok | DlStatus::Skip, _) => {
                    Tok::Acc
                }
                QueueStatus::Finished(..) => Tok::Danger,
            };
            TRow {
                cells: vec![
                    tc(i.name.clone(), theme::fg(Tok::Text)),
                    tc(i.status.label(lang), theme::fg(stok)),
                    tc(crate::providers::http::fmt_bytes(i.bytes), theme::fg(Tok::Text2)),
                    tc(pct, theme::fg(Tok::Dim)),
                ],
                section: false,
                mark: None,
            }
        })
        .collect();
    let header = vec![
        translate("downloads.file", lang).into(),
        translate("common.status", lang).into(),
        translate("downloads.size", lang).into(),
        "%".into(),
    ];
    draw_table(
        buf,
        tb,
        Some(header),
        &cols,
        &rows,
        q.selected,
        true,
        ListId::Downloads,
        hits,
    );
}
