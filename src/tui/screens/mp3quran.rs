use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::text::labels::{self, t as translate};
use crate::text::rtl;
use crate::tui::app::{on_off, App, Focus};
use crate::tui::layout;
use crate::tui::mouse::{Act, Hits, ListId};
use crate::tui::qf::surah_meaning;
use crate::tui::theme::{self, icon, Icon, Tok};
use crate::tui::widgets::primitives::{action_row, back_link, list_header, put, split_panes, vsep};
use crate::tui::widgets::table::{draw_table, tc, TRow};

pub(in crate::tui) fn draw_mp3(buf: &mut Buffer, app: &App, area: Rect, hits: &mut Hits) {
    let lang = app.lang;
    let (list, detail) = split_panes(app, area, 44);
    let focused = app.cur_focus() == Focus::List;
    if app.mp3.is_none() {
        let msg = if app.mp3_status.is_empty() {
            translate("common.loading", lang).to_string()
        } else {
            app.mp3_status.clone()
        };
        put(
            buf,
            area.x + 2,
            area.y,
            &msg,
            theme::fg(Tok::Dim),
            area.width.saturating_sub(4),
        );
        return;
    }
    if let Some(l) = list {
        let qs = app.qari_list();
        list_header(buf, app, l, "MP3Quran", qs.len(), &app.qari.query, focused, hits);
        let mut info = vec![format!(
            "l {}: {}",
            translate("catalog.complete_lower", lang),
            on_off(lang, app.qari.complete_only)
        )];
        if !app.qari.marked.is_empty() {
            info.push(format!(
                "{} {} · d {}",
                app.qari.marked.len(),
                translate("common.selected", lang),
                translate("downloads.download_lower", lang)
            ));
        }
        put(
            buf,
            l.x + 1,
            l.y + 1,
            &info.join(" · "),
            theme::fg(Tok::Dim),
            l.width.saturating_sub(2),
        );
        let cols = [
            layout::col(1, false, 0),
            layout::col(16, true, 0),
            layout::rcol(2, false, 2),
            layout::col(3, false, 1),
        ];
        let rows: Vec<TRow> = qs
            .iter()
            .map(|r| TRow {
                cells: vec![
                    tc(
                        if app.qari.marked.contains(&r.id) {
                            icon(Icon::Dot)
                        } else {
                            " "
                        },
                        theme::fg(Tok::Gold),
                    ),
                    tc(r.name.clone(), theme::fg(Tok::Text)),
                    tc(r.moshafs.len().to_string(), theme::fg(Tok::Dim)),
                    tc(if r.has_complete() { "114" } else { "" }, theme::fg(Tok::Acc)),
                ],
                section: false,
                mark: None,
            })
            .collect();
        let tb = Rect::new(l.x, l.y + 2, l.width, l.height.saturating_sub(2));
        draw_table(
            buf,
            tb,
            None,
            &cols,
            &rows,
            app.qari.selected,
            focused,
            ListId::Qari,
            hits,
        );
    }
    if let Some(d) = detail {
        if list.is_some() {
            vsep(buf, d.x - 1, d);
        }
        let x0 = d.x + 2;
        let w = d.width.saturating_sub(4);
        let mut y = d.y;
        if list.is_none() {
            back_link(buf, app, x0, y, hits);
            y += 1;
        }
        let cat = app.catalog();
        let moshaf = app.surah_moshaf();
        let Some(r) = app.surah_reciter() else {
            put(
                buf,
                x0,
                y,
                translate("catalog.pick_mp3_reciter_for_surahs", lang),
                theme::fg(Tok::Dim),
                w,
            );
            return;
        };
        put(buf, x0, y, &r.name, theme::bold(Tok::Text), w);
        if let Some(m) = moshaf {
            put(
                buf,
                x0,
                y + 1,
                &labels::format(
                    "catalog.mp3_reciter_details",
                    lang,
                    &[("reciter", &m.name), ("count", &m.surah_count.to_string())],
                ),
                theme::fg(Tok::Text2),
                w,
            );
        }
        y += 2;
        let marked = app.surah.marked.len();
        action_row(
            buf,
            x0,
            y,
            d.right(),
            &[
                (
                    format!("{} {}", icon(Icon::Play), translate("common.play", lang)),
                    Act::PlayAll,
                    true,
                ),
                (
                    format!(
                        "{} {}",
                        if theme::ascii() { "v" } else { "↓" },
                        translate("downloads.download", lang)
                    ),
                    Act::Download,
                    false,
                ),
            ],
            hits,
        );
        if marked > 0 {
            put(
                buf,
                x0 + 26,
                y,
                &format!("{marked} {}", translate("common.selected", lang)),
                theme::fg(Tok::Gold),
                w.saturating_sub(26),
            );
        }
        y += 2;
        let cols = [
            layout::col(1, false, 0),
            layout::rcol(3, false, 0),
            layout::col(12, true, 0),
            layout::col(12, true, 2),
            layout::rcol(4, false, 1),
            layout::col(1, false, 1),
            layout::col(8, false, 3),
        ];
        let rows: Vec<TRow> = cat
            .surahs
            .iter()
            .map(|s| {
                let avail = match moshaf {
                    Some(m) if m.surah_list.contains(&s.id) => (icon(Icon::Done), Tok::Acc),
                    Some(_) => ("·", Tok::Dim),
                    None => ("", Tok::Dim),
                };
                TRow {
                    cells: vec![
                        tc(
                            if app.surah.marked.contains(&s.id) {
                                icon(Icon::Dot)
                            } else {
                                " "
                            },
                            theme::fg(Tok::Gold),
                        ),
                        tc(s.id.to_string(), theme::fg(Tok::Dim)),
                        tc(s.transliteration.clone(), theme::fg(Tok::Text)),
                        tc(surah_meaning(cat, s.id, lang), theme::fg(Tok::Text2)),
                        tc(s.total_verses.to_string(), theme::fg(Tok::Dim)),
                        tc(avail.0, theme::fg(avail.1)),
                        tc(rtl::shape_arabic(&s.name_arabic, app.rtl), theme::fg(Tok::Gold)),
                    ],
                    section: false,
                    mark: None,
                }
            })
            .collect();
        let header = vec![
            String::new(),
            "#".into(),
            translate("reading.latin", lang).into(),
            translate("reading.meaning", lang).into(),
            translate("reading.ayahs", lang).into(),
            String::new(),
            translate("reading.arabic", lang).into(),
        ];
        let tb = Rect::new(d.x, y, d.width, d.bottom().saturating_sub(y));
        draw_table(
            buf,
            tb,
            Some(header),
            &cols,
            &rows,
            app.surah.selected,
            !focused,
            ListId::QariSurah,
            hits,
        );
    }
}
