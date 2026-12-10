//! Drawing: Now playing (reading), Library, Settings, MP3Quran, Catalog, layers.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use unicode_segmentation::UnicodeSegmentation;

use super::app::*;
use super::layout::{self, display_width, pad_to, truncate_ellipsis};
use super::mouse::{Act, Ctrl, Hit, Hits, ListId};
use super::palette;
use super::qf::surah_meaning;
use super::theme::{self, icon, Icon, Tok};
use super::ui::{action_row, browse_rows, chip, draw_table, fill, hline, put, subtabs, tc, tint, tr, TRow};
use crate::labels::{t, Lang};
use crate::quranify::catalog;
use crate::rtl::{self, AyahFormat, RtlMode};

/// Write a visual Arabic line; ayah markers (Arabic-Indic digits, brackets) are gold.
pub(super) fn put_arabic(buf: &mut Buffer, x: u16, y: u16, line: &str, style: Style, maxw: u16) {
    if y >= buf.area.bottom() {
        return;
    }
    let gold = style.patch(theme::fg(Tok::Gold));
    let mut cx = x;
    let end = x.saturating_add(maxw).min(buf.area.right());
    for g in line.graphemes(true) {
        let w = display_width(g) as u16;
        if cx + w > end {
            break;
        }
        let marker = g
            .chars()
            .all(|c| ('\u{0660}'..='\u{0669}').contains(&c) || matches!(c, '(' | ')' | '﴿' | '﴾'));
        if w > 0 {
            buf.set_stringn(cx, y, g, w as usize, if marker { gold } else { style });
        }
        cx += w;
    }
}

// ---------- Now playing ----------

struct Block {
    idx: usize,
    lines: Vec<(String, Style, bool)>,
}

pub fn draw_now_playing(buf: &mut Buffer, app: &App, area: Rect, hits: &mut Hits) {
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
    let cat = catalog();
    let s = cat.surah(n);
    // row 0: back + view chips
    let mut y = main.y;
    super::ui::back_link(buf, app, x0, y, hits);
    let chips = [
        ("عربي".to_string(), app.text.show_arabic, Act::ToggleArabic),
        ("ID".to_string(), app.text.show_id, Act::ToggleId),
        ("EN".to_string(), app.text.show_en, Act::ToggleEn),
        (
            format!("≈ {}", tr(lang, "Ikuti", "Follow")),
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
            if let Some((_, _, m)) = super::ui::track_title(app) {
                meta.push(m);
            }
        } else if app.tab != Tab::Reading {
            meta.push(
                tr(
                    lang,
                    "Teks saja (tidak sedang diputar)",
                    "Text only (not playing)",
                )
                .to_string(),
            );
        }
        meta.push(format!("{} {}", s.total_verses, t("ayahs", lang)));
        if let Some(a) = app.active_ayah() {
            meta.push(format!(
                "≈ {} {} {}",
                tr(lang, "ayat", "ayah"),
                a + 1,
                tr(lang, "(perkiraan)", "(estimate)")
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
            t("loading", lang).to_string()
        } else {
            app.text
                .error
                .clone()
                .unwrap_or_else(|| t("loading", lang).into())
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

/// Wrap plain (Latin) text by word.
pub fn wrap_plain(text: &str, width: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let w = display_width(word);
        let cur = display_width(&line);
        if !line.is_empty() && cur + 1 + w > width {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        if display_width(word) > width {
            line.push_str(&truncate_ellipsis(word, width));
        } else {
            line.push_str(word);
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

// ---------- queue ----------

/// Queue panel (drawer / docked / Library › Queue).
pub(super) fn draw_queue_panel(
    buf: &mut Buffer,
    app: &App,
    r: Rect,
    list: ListId,
    full: bool,
    hits: &mut Hits,
) {
    let lang = app.lang;
    let x0 = r.x + 2;
    let w = r.width.saturating_sub(4);
    let mut y = r.y;
    let n = app.queue_len();
    let title = format!("{}  {n}", tr(lang, "Antrean", "Queue"));
    put(buf, x0, y, &title, theme::bold(Tok::Text), w);
    if list == ListId::Drawer && app.overlay == Overlay::Drawer {
        let cl = format!("{} q", icon(Icon::Close));
        let cw = display_width(&cl) as u16;
        put(
            buf,
            r.right().saturating_sub(cw + 2),
            y,
            &cl,
            theme::fg(Tok::Dim),
            cw,
        );
        hits.push(
            Rect::new(r.right().saturating_sub(cw + 2), y, cw, 1),
            Hit::Action(Act::CloseOverlay),
        );
    }
    y += 2;
    // playback mode
    let mode = app.repeat_mode();
    let modes = [
        (
            tr(lang, "Beruntun", "Continuous"),
            RepeatMode::Continuous,
            Act::ModeContinuous,
        ),
        (
            tr(lang, "Ulang 1", "Repeat 1"),
            RepeatMode::RepeatOne,
            Act::ModeRepeatOne,
        ),
        (tr(lang, "Mati", "Off"), RepeatMode::Off, Act::ModeOff),
    ];
    let mut x = x0;
    for (label, m, act) in modes {
        let st = if mode == m {
            theme::active_chip()
        } else {
            theme::chip()
        };
        if let Some(rect) = chip(buf, x, y, label, st, r.right().saturating_sub(1)) {
            hits.push(rect, Hit::Action(act));
            x = rect.right() + 1;
        }
    }
    if let Some(rect) = chip(
        buf,
        x + 1,
        y,
        &format!("{} {}", icon(Icon::Shuffle), t("shuffle", lang)),
        theme::chip(),
        r.right().saturating_sub(1),
    ) {
        hits.push(rect, Hit::Ctrl(Ctrl::Shuffle));
        x = rect.right() + 1;
    }
    if full {
        if let Some(rect) = chip(
            buf,
            x + 1,
            y,
            tr(lang, "Kosongkan berikutnya", "Clear upcoming"),
            theme::chip(),
            r.right().saturating_sub(1),
        ) {
            hits.push(rect, Hit::Action(Act::ClearQueue));
        }
    }
    y += 2;
    let Some(ctrl) = app.player.as_ref().filter(|c| !c.playlist.tracks.is_empty()) else {
        put(
            buf,
            x0,
            y,
            tr(
                lang,
                "Antrean kosong. Tekan a pada surah/koleksi untuk menambah.",
                "Queue is empty. Press a on a surah/collection to add.",
            ),
            theme::fg(Tok::Dim),
            w,
        );
        return;
    };
    let cur = ctrl.playlist.index;
    let area = Rect::new(r.x, y, r.width, r.bottom().saturating_sub(y));
    let visible = area.height as usize;
    let sel = app.play_sel.min(n.saturating_sub(1));
    let offset = hits.view_offset(list, sel, n, visible);
    hits.push(area, Hit::Area(list));
    for (k, (i, tr_)) in ctrl
        .playlist
        .tracks
        .iter()
        .enumerate()
        .skip(offset)
        .take(visible)
        .enumerate()
    {
        let ly = area.y + k as u16;
        let line = Rect::new(r.x, ly, r.width, 1);
        let is_sel = i == sel;
        if is_sel {
            tint(buf, line, theme::selected());
            put(buf, r.x, ly, icon(Icon::Bar), theme::fg(Tok::Acc), 1);
        }
        let (mark, mst) = if i == cur {
            (icon(Icon::Note).to_string(), theme::bold(Tok::Gold))
        } else {
            (format!("{}", i + 1), theme::fg(Tok::Dim))
        };
        put(buf, x0, ly, &mark, mst, 3);
        let title = if tr_.surah > 0 {
            format!("{} {}", tr_.surah, tr_.surah_name)
        } else {
            tr_.surah_name.clone()
        };
        let btn_w: u16 = if full || is_sel { 8 } else { 0 };
        let tw = w.saturating_sub(4 + btn_w);
        let tst = if i == cur {
            theme::bold(Tok::Acc)
        } else {
            theme::fg(Tok::Text)
        };
        let used = put(buf, x0 + 4, ly, &title, tst, tw);
        if full {
            put(
                buf,
                x0 + 5 + used,
                ly,
                &tr_.reciter_name,
                theme::fg(Tok::Dim),
                tw.saturating_sub(used + 1),
            );
        }
        hits.push(
            Rect::new(r.x, ly, r.width.saturating_sub(btn_w + 2), 1),
            Hit::Row { list, index: i },
        );
        if btn_w > 0 {
            let bx = r.right().saturating_sub(btn_w + 1);
            let up = if theme::ascii() { "^" } else { "↑" };
            let dn = if theme::ascii() { "v" } else { "↓" };
            put(buf, bx + 1, ly, up, theme::fg(Tok::Text2), 1);
            hits.push(Rect::new(bx, ly, 3, 1), Hit::QueueUp(i));
            put(buf, bx + 3, ly, dn, theme::fg(Tok::Text2), 1);
            hits.push(Rect::new(bx + 3, ly, 2, 1), Hit::QueueDown(i));
            put(buf, bx + 6, ly, icon(Icon::Close), theme::fg(Tok::Danger), 1);
            hits.push(Rect::new(bx + 5, ly, 3, 1), Hit::QueueRemove(i));
        }
    }
}

pub fn draw_drawer_overlay(buf: &mut Buffer, app: &App, full: Rect, body: Rect, hits: &mut Hits) {
    hits.push(full, Hit::Absorb);
    let w = body.width.min(48).max(body.width.min(36));
    let r = Rect::new(body.right().saturating_sub(w), body.y, w, body.height);
    fill(buf, r, theme::on(Tok::Text, Tok::Bg1));
    if theme::rich() {
        for y in r.top()..r.bottom() {
            put(buf, r.x, y, "▏", theme::on(Tok::Acc, Tok::Bg1), 1);
        }
    }
    hits.push(r, Hit::Area(ListId::Drawer));
    let inner = Rect::new(r.x + 1, r.y, r.width.saturating_sub(1), r.height);
    draw_queue_panel(buf, app, inner, ListId::Drawer, false, hits);
}

// ---------- palette & help ----------

pub(super) fn overlay_box(buf: &mut Buffer, full: Rect, w: u16, h: u16, y: u16, hits: &mut Hits) -> Rect {
    hits.push(full, Hit::Absorb);
    let w = w.min(full.width.saturating_sub(2));
    let h = h.min(full.height.saturating_sub(y + 1));
    let r = Rect::new(full.x + (full.width - w) / 2, full.y + y, w, h);
    fill(buf, r, theme::on(Tok::Text, Tok::Bg2));
    if theme::rich() && r.height >= 3 {
        for x in r.left()..r.right() {
            put(buf, x, r.y, "▔", theme::on(Tok::Acc, Tok::Bg2), 1);
        }
    }
    hits.push(r, Hit::Area(ListId::Palette));
    r
}

pub fn draw_palette(buf: &mut Buffer, app: &App, full: Rect, hits: &mut Hits) {
    let lang = app.lang;
    let r = overlay_box(buf, full, 84, 22, if full.height >= 20 { 2 } else { 1 }, hits);
    let x0 = r.x + 2;
    let w = r.width.saturating_sub(4);
    let y = r.y + 1;
    let q = &app.palette.query;
    let shown = if q.is_empty() {
        tr(
            lang,
            "Ketik untuk mencari…  > perintah  @ reciter  # surah  : ayat",
            "Type to search…  > cmd  @ reciter  # surah  : ayah",
        )
        .to_string()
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
            tr(lang, "Tidak ada hasil.", "No results."),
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
            let hint_tok = if it.group == "Surah" { Tok::Gold } else { Tok::Dim };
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

pub fn draw_help(buf: &mut Buffer, app: &App, full: Rect, hits: &mut Hits) {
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
        tr(app.lang, "mati", "off").to_string()
    };
    let term = if app.kb_media {
        tr(app.lang, "protokol kitty aktif", "kitty protocol on")
    } else {
        tr(
            app.lang,
            "tidak tersedia di terminal ini",
            "not available in this terminal",
        )
    };
    for (k, v) in [
        (tr(app.lang, "Media OS", "OS media"), os),
        (tr(app.lang, "Media terminal", "Terminal media"), term.to_string()),
        (tr(app.lang, "Tema", "Theme"), {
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
    let title = tr(
        app.lang,
        "Pintasan tombol — Esc untuk menutup",
        "Keyboard shortcuts — Esc to close",
    );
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

// ---------- Library ----------

pub fn draw_library(buf: &mut Buffer, app: &App, area: Rect, hits: &mut Hits) {
    let lang = app.lang;
    let dl = app.queue.items.len();
    let labels = vec![
        tr(lang, "Favorit & Riwayat", "Favorites & History").to_string(),
        format!("{} {}", tr(lang, "Antrean", "Queue"), app.queue_len()),
        if dl > 0 {
            format!("{} {dl}", tr(lang, "Unduhan", "Downloads"))
        } else {
            tr(lang, "Unduhan", "Downloads").to_string()
        },
    ];
    let labels = if area.width < 60 {
        vec![
            tr(lang, "Favorit", "Favs").to_string(),
            tr(lang, "Antrean", "Queue").to_string(),
            tr(lang, "Unduhan", "DL").to_string(),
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
                    tr(
                        lang,
                        "Belum ada favorit. Tekan f pada reciter/surah/koleksi untuk menandai ★.",
                        "No favorites yet. Press f on a reciter/surah/collection to star it.",
                    ),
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
        .filter(|i| !matches!(i.status.as_str(), "antre" | "mengunduh"))
        .count();
    let total = q.items.len();
    let ratio = if total == 0 {
        0.0
    } else {
        done as f64 / total as f64
    };
    let info = format!(
        "{done}/{total} {} · {}{}",
        tr(lang, "berkas", "files"),
        crate::http::fmt_bytes(q.items.iter().map(|i| i.bytes).sum()),
        if q.running {
            tr(lang, " · berjalan (x berhenti)", " · running (x to stop)")
        } else {
            ""
        }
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
        tr(
            lang,
            "quranify.pro hanya diputar (stream), tidak diunduh",
            "quranify.pro is stream-only, never downloaded"
        )
    );
    put(buf, x0, r.y + 1, &dest, theme::fg(Tok::Dim), w);
    let tb = Rect::new(r.x, r.y + 3, r.width, r.height.saturating_sub(3));
    if q.items.is_empty() {
        put(
            buf,
            x0,
            tb.y,
            tr(
                lang,
                "Belum ada unduhan. Koleksi › MP3Quran: pilih qari lalu d.",
                "No downloads. Collections › MP3Quran: pick a reciter, then d.",
            ),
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
            let stok = match i.status.as_str() {
                "selesai" | "ada" => Tok::Acc,
                "mengunduh" => Tok::Acc,
                "antre" => Tok::Dim,
                _ => Tok::Danger,
            };
            TRow {
                cells: vec![
                    tc(i.name.clone(), theme::fg(Tok::Text)),
                    tc(i.status.clone(), theme::fg(stok)),
                    tc(crate::http::fmt_bytes(i.bytes), theme::fg(Tok::Text2)),
                    tc(pct, theme::fg(Tok::Dim)),
                ],
                section: false,
                mark: None,
            }
        })
        .collect();
    let header = vec![
        tr(lang, "Berkas", "File").into(),
        t("status", lang).into(),
        tr(lang, "Ukuran", "Size").into(),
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

// ---------- Settings ----------

fn setting_label(key: &str, lang: Lang) -> (&'static str, &'static str) {
    let id = lang == Lang::Id;
    match key {
        "ui_lang" => (
            if id { "Bahasa" } else { "Language" },
            "English / Bahasa Indonesia · L",
        ),
        "theme" => (
            if id { "Tema" } else { "Theme" },
            if id {
                "Enter: pilih dengan pratinjau · Ctrl+T"
            } else {
                "Enter: pick with preview · Ctrl+T"
            },
        ),
        "theme_auto" => (
            if id {
                "Ikuti terang/gelap terminal"
            } else {
                "Follow terminal light/dark"
            },
            if id {
                "saat start: Dawn / Madinah Night"
            } else {
                "at start: Dawn / Madinah Night"
            },
        ),
        "mouse" => (
            if id { "Tetikus" } else { "Mouse" },
            if id {
                "mati: seleksi teks terminal biasa"
            } else {
                "off: plain terminal selection"
            },
        ),
        "media_controls" => (
            if id {
                "Kontrol media OS"
            } else {
                "OS media controls"
            },
            if id {
                "tombol media, Pusat Kontrol, AirPods"
            } else {
                "media keys, Control Center, AirPods"
            },
        ),
        "rtl_mode" => (
            if id {
                "Teks Arab (RTL)"
            } else {
                "Arabic text (RTL)"
            },
            "",
        ),
        "arabic_script" => (
            if id { "Naskah" } else { "Script" },
            "simple / simple-clean / uthmani",
        ),
        "show_harakat" => (if id { "Harakat" } else { "Diacritics" }, ""),
        "ayah_marker" => (
            if id { "Penanda ayat" } else { "Ayah marker" },
            "paren (١) / ornament ﴿١﴾",
        ),
        "lang" => (
            if id {
                "Bahasa nama qari"
            } else {
                "Reciter name language"
            },
            "eng / ar",
        ),
        "out_dir" => (
            if id { "Folder unduhan" } else { "Download folder" },
            "MP3Quran / Tanzil",
        ),
        "workers" => (
            if id {
                "Unduhan paralel"
            } else {
                "Parallel downloads"
            },
            "1–16",
        ),
        _ => (
            if id {
                "Minimal ruang bebas (GB)"
            } else {
                "Min free space (GB)"
            },
            "",
        ),
    }
}

fn rtl_mode_label(app: &App) -> String {
    let lang = app.lang;
    let mode = app.rtl_mode();
    let (native, why) = rtl::terminal_native_bidi(&|k| std::env::var(k).ok());
    match mode {
        RtlMode::Shape => tr(lang, "Bentuk (bawaan)", "Shape (default)").to_string(),
        RtlMode::Off => tr(lang, "Mati — terminal RTL asli", "Off — native RTL terminal").to_string(),
        RtlMode::Auto => format!(
            "{} — {why}: {}",
            tr(lang, "Otomatis", "Auto"),
            if native {
                tr(lang, "bidi terminal", "terminal bidi")
            } else {
                tr(lang, "dibentuk", "shaped")
            }
        ),
    }
}

pub fn draw_settings(buf: &mut Buffer, app: &App, area: Rect, hits: &mut Hits) {
    let lang = app.lang;
    let groups: [(&str, std::ops::Range<usize>); 3] = [
        (tr(lang, "Tampilan", "Display"), 0..5),
        (tr(lang, "Teks Arab", "Arabic text"), 5..9),
        (
            tr(lang, "Unduhan MP3Quran", "MP3Quran downloads"),
            9..SETTING_KEYS.len(),
        ),
    ];
    // virtual rows: (Some(i) setting | None heading, text)
    let mut lines: Vec<(Option<usize>, String)> = Vec::new();
    for (title, range) in groups.iter() {
        if !lines.is_empty() {
            lines.push((None, String::new()));
        }
        lines.push((None, title.to_string()));
        for i in range.clone() {
            lines.push((Some(i), String::new()));
        }
    }
    lines.push((None, String::new()));
    lines.push((
        None,
        format!(
            "{}: {} · Enter {} · {}",
            tr(lang, "Warna", "Colors"),
            theme::profile().label(lang == Lang::Id),
            tr(lang, "ubah", "change"),
            tr(lang, "disimpan otomatis", "saved automatically")
        ),
    ));
    let x0 = area.x + 2;
    let w = area.width.saturating_sub(4);
    let lw = (w / 3).clamp(14, 26);
    let visible = area.height as usize;
    let sel_line = lines
        .iter()
        .position(|(i, _)| *i == Some(app.settings_sel))
        .unwrap_or(0);
    let offset = hits.view_offset(ListId::Settings, sel_line, lines.len(), visible);
    hits.push(area, Hit::Area(ListId::Settings));
    for (k, (idx, text)) in lines.iter().enumerate().skip(offset).take(visible) {
        let y = area.y + (k - offset) as u16;
        match idx {
            None if text.is_empty() => {}
            None if k + 1 == lines.len() => {
                put(buf, x0, y, text, theme::fg(Tok::Dim), w);
            }
            None => {
                put(buf, x0, y, text, theme::bold(Tok::Gold), w);
            }
            Some(i) => {
                let i = *i;
                let line = Rect::new(area.x, y, area.width, 1);
                let sel = i == app.settings_sel;
                if sel {
                    tint(buf, line, theme::selected());
                    put(buf, area.x, y, icon(Icon::Bar), theme::fg(Tok::Acc), 1);
                }
                let key = SETTING_KEYS[i];
                let (label, desc) = setting_label(key, lang);
                let lst = if sel {
                    theme::bold(Tok::Text)
                } else {
                    theme::fg(Tok::Text)
                };
                put(buf, x0, y, &pad_to(label, lw as usize), lst, lw);
                let value = if key == "rtl_mode" {
                    rtl_mode_label(app)
                } else {
                    app.setting_value(i)
                };
                let vw = put(
                    buf,
                    x0 + lw + 1,
                    y,
                    &value,
                    theme::fg(Tok::Acc),
                    w.saturating_sub(lw + 1),
                );
                let dx = x0 + lw + 3 + vw;
                if !desc.is_empty() && dx + 8 < x0 + w {
                    put(buf, dx, y, desc, theme::fg(Tok::Dim), (x0 + w).saturating_sub(dx));
                }
                hits.push(
                    line,
                    Hit::Row {
                        list: ListId::Settings,
                        index: i,
                    },
                );
            }
        }
    }
}

// ---------- MP3Quran ----------

pub(super) fn draw_mp3(buf: &mut Buffer, app: &App, area: Rect, hits: &mut Hits) {
    let lang = app.lang;
    let (list, detail) = super::ui::split_panes(app, area, 44);
    let focused = app.cur_focus() == Focus::List;
    if app.mp3.is_none() {
        let msg = if app.mp3_status.is_empty() {
            t("loading", lang).to_string()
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
        super::ui::list_header(buf, app, l, "MP3Quran", qs.len(), &app.qari.query, focused, hits);
        let mut info = vec![format!(
            "l {}: {}",
            tr(lang, "lengkap", "complete"),
            on_off(lang, app.qari.complete_only)
        )];
        if !app.qari.marked.is_empty() {
            info.push(format!(
                "{} {} · d {}",
                app.qari.marked.len(),
                t("selected", lang),
                tr(lang, "unduh", "download")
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
            super::ui::vsep(buf, d.x - 1, d);
        }
        let x0 = d.x + 2;
        let w = d.width.saturating_sub(4);
        let mut y = d.y;
        if list.is_none() {
            super::ui::back_link(buf, app, x0, y, hits);
            y += 1;
        }
        let cat = catalog();
        let moshaf = app.surah_moshaf();
        let Some(r) = app.surah_reciter() else {
            put(
                buf,
                x0,
                y,
                tr(
                    lang,
                    "Pilih qari (Enter) untuk melihat surah.",
                    "Pick a reciter (Enter) to see surahs.",
                ),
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
                &format!(
                    "{} · {} surah · m {}",
                    m.name,
                    m.surah_count,
                    tr(lang, "ganti mushaf", "switch moshaf")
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
                    format!("{} {}", icon(Icon::Play), tr(lang, "Putar", "Play")),
                    Act::PlayAll,
                    true,
                ),
                (
                    format!(
                        "{} {}",
                        if theme::ascii() { "v" } else { "↓" },
                        tr(lang, "Unduh", "Download")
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
                &format!("{marked} {}", t("selected", lang)),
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
            t("latin", lang).into(),
            t("meaning", lang).into(),
            t("ayahs", lang).into(),
            String::new(),
            t("arabic", lang).into(),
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

// ---------- Catalog ----------

pub(super) fn draw_catalog(buf: &mut Buffer, app: &App, area: Rect, hits: &mut Hits) {
    let mut x = area.x + 1;
    for (i, typ) in CATALOG_TYPES.iter().enumerate() {
        let st = if i == app.catalog_type {
            theme::active_chip()
        } else {
            theme::chip()
        };
        match chip(buf, x, area.y, typ, st, area.right()) {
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
        tr(
            app.lang,
            "{ } ganti jenis · Enter buka · data katalog publik",
            "{ } switch type · Enter open · public catalog data",
        ),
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
        t("name", app.lang).into(),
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
    let cat = catalog();
    match CATALOG_TYPES[app.catalog_type] {
        "reciters" => cat
            .reciters
            .iter()
            .map(|r| {
                vec![
                    r.id.to_string(),
                    r.name.clone(),
                    r.country_code.clone().unwrap_or_default(),
                    format!("{:?}", r.access()),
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
                    if s.is_free_preview() {
                        "free preview"
                    } else {
                        "gated"
                    }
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
                    s.translation.clone(),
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

// ---------- Settings › Theme ----------

/// Theme picker: list on the left (swatch, name, kind), info on the right, live preview.
pub fn draw_theme_picker(buf: &mut Buffer, app: &App, full: Rect, hits: &mut Hits) {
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
        tr(lang, "Tema", "Theme")
    );
    put(
        buf,
        r.x + 2,
        r.y + 1,
        &title,
        theme::on(Tok::Gold, Tok::Bg2).add_modifier(Modifier::BOLD),
        20,
    );
    let note = tr(lang, "pratinjau langsung", "live preview");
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
            name.push_str(if id { " ·kustom" } else { " ·custom" });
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
                format!("· {} · {} {b}", t.kind.label(id), tr(lang, "mewarisi", "extends"))
            }
            _ => format!("· {} · {}", t.kind.label(id), tr(lang, "bawaan", "built-in")),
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
            (tr(lang, "Teks", "Text"), Tok::Text),
            (tr(lang, "Teks 2", "Text 2"), Tok::Text2),
            (tr(lang, "Redup", "Dim"), Tok::Dim),
            (tr(lang, "Aksen", "Accent"), Tok::Acc),
            (tr(lang, "Emas", "Gold"), Tok::Gold),
        ];
        for (label, tok) in rows {
            if y >= top + body_h {
                break;
            }
            let c = super::theme_file::contrast(t.get(tok).rgb, bg);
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
                tr(lang, "Ikuti terang/gelap terminal", "Follow terminal light/dark"),
                super::app::on_off(lang, app.settings.theme_auto)
            );
            put(buf, rx, y, &auto, theme::on(Tok::Text2, Tok::Bg2), rw);
            y += 1;
        }
        if y < top + body_h {
            let prof = format!(
                "{}: {}",
                tr(lang, "Mode warna", "Colors"),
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
                tr(
                    lang,
                    "NO_COLOR aktif — tema tidak dipakai",
                    "NO_COLOR set — themes have no effect",
                ),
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
    let hint = format!(
        "+ {}: {}/<name>.toml",
        tr(lang, "kustom", "custom"),
        dir.display()
    );
    put(
        buf,
        x0,
        fy,
        &hint,
        theme::on(Tok::Dim, Tok::Bg2),
        r.width.saturating_sub(4),
    );
}
