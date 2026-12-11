use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;

use crate::text::labels::{t as translate, Lang};
use crate::text::rtl;
use crate::tui::app::{App, BrowseId, Focus};
use crate::tui::layout::{self, display_width};
use crate::tui::mouse::{Act, Hit, Hits, ListId};
use crate::tui::qf::{surah_meaning, RowAction};
use crate::tui::theme::{self, icon, Icon, Tok};
use crate::tui::widgets::primitives::{
    action_row, back_link, chip, fav_btn, fill, list_header, put, put_arabic, split_panes, vsep, wrap_plain,
};
use crate::tui::widgets::table::{browse_rows, draw_table};

pub(in crate::tui) fn draw_surah(buf: &mut Buffer, app: &App, area: Rect, hits: &mut Hits) {
    let lang = app.lang;
    let (list, detail) = split_panes(app, area, 40);
    if let Some(l) = list {
        let b = app.b(BrowseId::SurList);
        let focused = app.cur_focus() == Focus::List;
        list_header(
            buf,
            app,
            l,
            translate("nav.surah", lang),
            b.track_rows(),
            &b.query,
            focused,
            hits,
        );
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
        "meccan" | "makkiyah" | "mecca" => translate("reading.meccan", lang),
        "medinan" | "madaniyah" | "medina" => translate("reading.medinan", lang),
        _ => "",
    }
}

fn draw_surah_detail(buf: &mut Buffer, app: &App, r: Rect, solo: bool, hits: &mut Hits) {
    let cat = app.catalog();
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
    let head_h = if r.height >= 17 { 4 } else { 2 };
    let header = Rect::new(r.x, y, r.width, head_h);
    fill(buf, header, theme::bg(Tok::GoldSoft));
    let baseline = y + u16::from(head_h == 4);
    let title = format!("{:03}  {}", s.id, s.transliteration);
    let tw = put(
        buf,
        x0,
        baseline,
        &title,
        theme::on(Tok::Text, Tok::GoldSoft).add_modifier(Modifier::BOLD),
        wmax,
    );
    let ar = rtl::shape_arabic(&s.name_arabic, app.rtl);
    let aw = display_width(&ar) as u16;
    if tw + aw + 2 <= wmax {
        put(
            buf,
            r.right() - aw - 2,
            baseline,
            &ar,
            theme::on(Tok::Gold, Tok::GoldSoft),
            aw,
        );
    }
    let meta = format!(
        "{} · {} · {} {}",
        surah_meaning(cat, n, lang),
        place_label(&s.revelation_type, lang),
        s.total_verses,
        translate("reading.ayahs", lang)
    );
    put(
        buf,
        x0,
        baseline + 1,
        &meta,
        theme::on(Tok::Text2, Tok::GoldSoft),
        wmax,
    );
    y = header.bottom();
    let listen = translate("reading.listen", lang);
    let Some(active) = chip(buf, x0, y, listen, theme::active_chip(), r.right()) else {
        return;
    };
    let read = format!("{}  t", translate("nav.read", lang));
    if let Some(rect) = chip(buf, active.right() + 1, y, &read, theme::chip(), r.right()) {
        hits.push(rect, Hit::Action(Act::ReadSurah));
    }
    let fav = fav_btn(app, app.library.is_favorite("surah", &serde_json::json!(n)));
    let fw = display_width(&fav.0) as u16 + 2;
    if r.right().saturating_sub(fw + 1) > active.right() + display_width(&read) as u16 + 4 {
        action_row(buf, r.right() - fw - 1, y, r.right(), &[fav], hits);
    }
    y += 1;
    let side_by_side = r.width >= 76 && r.bottom().saturating_sub(y) >= 8;
    let card_h = if r.height >= 17 { 4 } else { 2 };
    let (card, list) = if side_by_side {
        let cw = (r.width / 3).clamp(26, 38);
        (
            Rect::new(r.right() - cw, y + 1, cw, 5),
            Rect::new(r.x, y + 1, r.width - cw - 1, r.bottom() - y - 1),
        )
    } else {
        let card = Rect::new(r.x, y, r.width, card_h);
        (
            card,
            Rect::new(
                r.x,
                card.bottom(),
                r.width,
                r.bottom().saturating_sub(card.bottom()),
            ),
        )
    };
    fill(buf, card, theme::bg(Tok::AccSoft));
    let cx = card.x + 1;
    let cw = card.width.saturating_sub(2);
    let selected = b.rows.get(b.selected).and_then(|row| row.cells.get(1));
    let label = translate("reading.selected_reciter", lang);
    let name = selected
        .map(String::as_str)
        .unwrap_or(translate("reading.no_reciters", lang));
    let (name_line, title) = if card.height >= 4 {
        put(buf, cx, card.y, label, theme::on(Tok::Acc, Tok::AccSoft), cw);
        (card.y + 1, name.to_string())
    } else {
        (card.y, format!("{label} · {name}"))
    };
    put(
        buf,
        cx,
        name_line,
        &title,
        theme::on(Tok::Text, Tok::AccSoft).add_modifier(Modifier::BOLD),
        cw,
    );
    if selected.is_some() {
        action_row(
            buf,
            cx,
            card.bottom() - 1,
            card.right(),
            &[
                (
                    format!("{} {}", icon(Icon::Play), translate("common.play", lang)),
                    Act::PlaySelectedQari,
                    true,
                ),
                (
                    format!("+ {}", translate("player.queue", lang)),
                    Act::QueueSelectedQari,
                    false,
                ),
            ],
            hits,
        );
    }
    if side_by_side {
        if let Some(verse) = app.verses_for(n).and_then(|v| v.first()) {
            let top = card.bottom() + 1;
            put(
                buf,
                cx,
                top,
                &format!("{} · 1", translate("reading.ayah", lang)),
                theme::fg(Tok::Gold),
                cw,
            );
            let format = rtl::AyahFormat {
                width: cw as usize,
                align: true,
                prepare: true,
                opts: app.rtl,
                surah: Some(n),
            };
            let mut line_y = top + 1;
            for line in rtl::format_arabic_ayah(&verse.arabic, verse.ayah, format) {
                if line_y >= r.bottom() {
                    break;
                }
                put_arabic(buf, cx, line_y, &line, theme::fg(Tok::QuranArabic), cw);
                line_y += 1;
            }
            let translation = if lang == Lang::Id { &verse.id } else { &verse.en };
            for line in wrap_plain(translation, cw as usize) {
                if line_y >= r.bottom() {
                    break;
                }
                put(buf, cx, line_y, &line, theme::fg(Tok::Text2), cw);
                line_y += 1;
            }
        }
    }
    if list.height == 0 {
        return;
    }
    put(
        buf,
        list.x + 1,
        list.y,
        &format!(
            "{} · {}",
            translate("reading.choose_reciter", lang),
            b.track_rows()
        ),
        theme::bold(Tok::Text2),
        list.width - 2,
    );
    let table = Rect::new(list.x, list.y + 1, list.width, list.height - 1);
    let cols = [
        layout::col(18, true, 0),
        layout::col(10, false, 1),
        layout::col(14, true, 2),
    ];
    let header = vec![
        translate("catalog.reciter", lang).into(),
        translate("catalog.country", lang).into(),
        translate("catalog.riwayah", lang).into(),
    ];
    let rows = browse_rows(b, &[1, 2, 3], &[Tok::Text, Tok::Text2, Tok::Dim]);
    draw_table(
        buf,
        table,
        (table.height >= 4).then_some(header),
        &cols,
        &rows,
        b.selected,
        focused,
        ListId::SurDetail,
        hits,
    );
}
