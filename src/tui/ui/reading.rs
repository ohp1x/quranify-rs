//! Surah reading and the Now Playing screen.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use crate::labels::{self, t as translate, Lang};
use crate::player::sources::Origin;
use crate::rtl::{self, AyahFormat};
use crate::tui::app::{App, Tab};
use crate::tui::layout::display_width;
use crate::tui::mouse::{Act, Hit, Hits, ListId};
use crate::tui::qf::surah_meaning;
use crate::tui::theme::{self, icon, Icon, Tok};

use super::queue::draw_queue_panel;
use super::widgets::{back_link, chip, fill, hline, put, put_arabic, wrap_plain};

struct Block {
    idx: usize,
    lines: Vec<(String, Style, bool)>,
}

pub(super) fn draw_reader(buf: &mut Buffer, app: &App, area: Rect, hits: &mut Hits) {
    let lang = app.lang;
    let dock = app.tab == Tab::NowPlaying && area.width >= 120;
    let (main, drawer) = if dock {
        let dw = 40u16;
        (
            Rect::new(area.x, area.y, area.width - dw - 1, area.height),
            Some(Rect::new(area.right() - dw, area.y, dw, area.height)),
        )
    } else {
        (area, None)
    };
    if let Some(d) = drawer {
        fill(buf, d, theme::on(Tok::Text, Tok::Bg1));
        draw_queue_panel(buf, app, d, ListId::Drawer, false, hits);
    }
    let colw = main.width.saturating_sub(4).min(100);
    let x0 = main.x + (main.width.saturating_sub(colw)) / 2;
    let n = app.text.surah;
    let cat = app.catalog();
    let s = cat.surah(n);
    // row 0: back + view chips
    let mut y = main.y;
    back_link(buf, app, x0, y, hits);
    let chips = [
        ("عربي".to_string(), app.text.show_arabic, Act::ToggleArabic),
        ("ID".to_string(), app.text.show_id, Act::ToggleId),
        ("EN".to_string(), app.text.show_en, Act::ToggleEn),
        (
            format!("≈ {}", translate("reading.follow", lang)),
            app.text.follow,
            Act::Follow,
        ),
    ];
    let chips = &chips[..if app.tab == Tab::Reading { 3 } else { 4 }];
    let total: u16 = chips.iter().map(|(l, _, _)| display_width(l) as u16 + 3).sum();
    let mut cx = (x0 + colw).saturating_sub(total);
    if cx > x0 + 16 {
        for (label, on, act) in chips.iter().cloned() {
            let label = if label == "عربي" {
                rtl::shape_arabic(&label, app.rtl)
            } else {
                label
            };
            let st = if on { theme::active_chip() } else { theme::chip() };
            if let Some(r) = chip(buf, cx, y, &label, st, x0 + colw + 1) {
                hits.push(r, Hit::Action(act));
                cx = r.right() + 1;
            }
        }
    }
    y += 1;
    // title
    if let Some(s) = s {
        if main.height >= 14 {
            y += 1;
        }
        let title = format!("{} · {}", s.transliteration, surah_meaning(cat, n, lang));
        let tw = put(buf, x0, y, &title, theme::bold(Tok::Text), colw);
        let ar = rtl::shape_arabic(&s.name_arabic, app.rtl);
        let aw = display_width(&ar) as u16;
        if tw + aw + 3 <= colw {
            put(buf, x0 + colw - aw, y, &ar, theme::bold(Tok::Gold), aw);
        }
        y += 1;
        let mut meta = Vec::new();
        if app.reading_is_playing() {
            if let Some((_, _, m)) = track_title(app) {
                meta.push(m);
            }
        } else if app.tab != Tab::Reading {
            meta.push(translate("reading.text_only", lang).to_string());
        }
        meta.push(format!("{} {}", s.total_verses, translate("reading.ayahs", lang)));
        if let Some(a) = app.active_ayah() {
            meta.push(format!(
                "≈ {} {} {}",
                translate("reading.ayah_lower", lang),
                a + 1,
                translate("reading.estimate", lang)
            ));
        }
        put(buf, x0, y, &meta.join(" · "), theme::fg(Tok::Dim), colw);
        y += 1;
        hline(buf, x0, y, colw, theme::fg(Tok::Border));
        y += 1;
    }
    let view = Rect::new(main.x, y, main.width, main.bottom().saturating_sub(y));
    hits.push(view, Hit::Area(ListId::Reading));
    let Some(verses) = app.verses_for(n) else {
        let msg = if app.text.loading {
            translate("common.loading", lang).to_string()
        } else {
            app.text
                .error
                .clone()
                .unwrap_or_else(|| translate("common.loading", lang).into())
        };
        put(buf, x0, y, &msg, theme::fg(Tok::Dim), colw);
        return;
    };
    let active = app.active_ayah();
    let tw = colw.saturating_sub(2) as usize;
    let mut blocks: Vec<Block> = Vec::with_capacity(verses.len());
    for (i, v) in verses.iter().enumerate() {
        let is_active = active == Some(i);
        let past = active.is_some_and(|a| i < a);
        let ar_tok = if is_active {
            Tok::Gold
        } else if past {
            Tok::Text2
        } else {
            Tok::QuranArabic
        };
        let mut lines = Vec::new();
        if app.text.show_arabic {
            let f = AyahFormat {
                width: tw,
                align: true,
                prepare: true,
                opts: app.rtl,
                surah: Some(v.surah),
            };
            for l in rtl::format_arabic_ayah(&v.arabic, v.ayah, f) {
                lines.push((l, theme::fg(ar_tok), true));
            }
        }
        let mut first = true;
        for (on, text, tok) in [
            (app.text.show_id, &v.id, Tok::Text2),
            (app.text.show_en, &v.en, Tok::Dim),
        ] {
            if !on || text.is_empty() {
                continue;
            }
            let body = if first || !app.text.show_arabic {
                format!("{}. {text}", v.ayah)
            } else {
                text.clone()
            };
            first = false;
            for l in wrap_plain(&body, tw) {
                lines.push((l, theme::fg(tok), false));
            }
        }
        if lines.is_empty() {
            lines.push((format!("{}", v.ayah), theme::fg(Tok::Dim), false));
        }
        blocks.push(Block { idx: i, lines });
    }
    // virtual position of each block (1 row apart)
    let mut starts = Vec::with_capacity(blocks.len());
    let mut acc = 0u16;
    for b in &blocks {
        starts.push(acc);
        acc = acc.saturating_add(b.lines.len() as u16 + 1);
    }
    let total_h = acc;
    let max_scroll = total_h.saturating_sub(view.height);
    let mut scroll = app.text.scroll.min(max_scroll);
    match (app.text.follow, active, app.text.cursor) {
        (true, Some(i), _) => {
            scroll = starts[i.min(starts.len() - 1)]
                .saturating_sub(view.height / 3)
                .min(max_scroll)
        }
        (_, _, Some(c)) => {
            let c = c.min(starts.len() - 1);
            let h = blocks[c].lines.len() as u16;
            if starts[c] < scroll || starts[c] + h > scroll + view.height {
                scroll = starts[c].saturating_sub(2).min(max_scroll);
            }
        }
        _ => {}
    }
    app.text.view_scroll.set(scroll);
    for (b, start) in blocks.iter().zip(&starts) {
        let h = b.lines.len() as u16;
        if start + h <= scroll || *start >= scroll + view.height {
            continue;
        }
        let is_active = active == Some(b.idx);
        let is_cursor = app.text.cursor == Some(b.idx);
        let top = view.y as i32 + *start as i32 - scroll as i32;
        let vis_top = top.max(view.y as i32) as u16;
        let vis_bot = ((top + h as i32) as u16).min(view.bottom());
        let rect = Rect::new(
            x0.saturating_sub(1),
            vis_top,
            colw + 2,
            vis_bot.saturating_sub(vis_top),
        );
        if is_active {
            fill(buf, rect, theme::bg(Tok::QuranActiveBg));
        } else if is_cursor {
            fill(buf, rect, theme::bg(Tok::Bg2));
        }
        let bgs = if is_active {
            theme::bg(Tok::QuranActiveBg)
        } else if is_cursor {
            theme::bg(Tok::Bg2)
        } else {
            Style::default()
        };
        for (k, (text, st, arabic)) in b.lines.iter().enumerate() {
            let ly = top + k as i32;
            if ly < view.y as i32 || ly >= view.bottom() as i32 {
                continue;
            }
            let ly = ly as u16;
            let st = st.patch(bgs);
            if *arabic {
                let st = if is_active {
                    st.add_modifier(Modifier::BOLD)
                } else {
                    st
                };
                put_arabic(buf, x0 + 1, ly, text, st, colw - 1);
            } else {
                put(buf, x0 + 1, ly, text, st, colw - 1);
            }
            if is_active {
                put(
                    buf,
                    x0.saturating_sub(1),
                    ly,
                    icon(Icon::Bar),
                    theme::on(Tok::Gold, Tok::GoldSoft),
                    1,
                );
            }
        }
        if rect.height > 0 {
            hits.push(
                rect,
                Hit::Row {
                    list: ListId::Reading,
                    index: b.idx,
                },
            );
        }
    }
}

fn origin_label(o: Origin, lang: Lang) -> &'static str {
    match o {
        Origin::Local => translate("player.local_badge", lang),
        Origin::Quranify => translate("player.quranify_stream", lang),
        Origin::Stream => translate("player.mp3_stream", lang),
    }
}

/// (title, shaped Arabic name, meta) of the active track.
pub(in crate::tui) fn track_title(app: &App) -> Option<(String, String, String)> {
    let tr_ = app.current_track()?;
    let title = if tr_.surah > 0 {
        let name = if tr_.surah_name.is_empty() {
            labels::format(
                "reading.surah_number",
                app.lang,
                &[("surah", &tr_.surah.to_string())],
            )
        } else {
            tr_.surah_name.clone()
        };
        format!("{} {name}", tr_.surah)
    } else {
        tr_.surah_name.clone()
    };
    let ar = if tr_.surah_name_ar.is_empty() {
        app.catalog()
            .surah(tr_.surah)
            .map(|s| rtl::shape_arabic(&s.name_arabic, app.rtl))
            .unwrap_or_default()
    } else {
        rtl::shape_arabic(&tr_.surah_name_ar, app.rtl)
    };
    let mut meta = vec![tr_.reciter_name.clone()];
    let riw = if !tr_.riwayah.is_empty() {
        tr_.riwayah.clone()
    } else {
        tr_.moshaf_name.clone()
    };
    if !riw.is_empty() {
        meta.push(riw);
    }
    meta.push(origin_label(tr_.origin, app.lang).into());
    Some((title, ar, meta.join(" · ")))
}
