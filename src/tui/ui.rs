//! Rendering ratatui.

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Gauge, Paragraph, Row, Table, TableState};
use ratatui::Frame;
use unicode_width::UnicodeWidthStr;

use super::app::{App, Tab, CATALOG_TYPES, SETTING_KEYS};
use super::layout::{
    self, chrome, footer_hints, logo_for_width, mini_buttons_width, pane_split, project_row, resize_message,
    tab_strip, too_small, truncate_ellipsis, visible_cols, MiniMode, PaneSplit,
};
use super::mouse::{
    Hit, Hits, ListId, BTN_CONT, BTN_NEXT_L, BTN_PAUSE, BTN_PLAY, BTN_PREV_L, BTN_REPEAT, BTN_STOP,
    BTN_VOLDN, BTN_VOLUP,
};
use super::qf::surah_meaning;
use crate::http::fmt_bytes;
use crate::labels::{t, Lang};
use crate::player::engine::PlayState;
use crate::quranify::catalog;
use crate::rtl::{self, format_arabic_ayah, AyahFormat, RtlOptions};
use crate::textcache::Verse;

const ACCENT: Color = Color::Rgb(0x2e, 0xc4, 0x8b);
const DIM: Color = Color::Rgb(0x8a, 0x8f, 0x98);
const GOLD: Color = Color::Rgb(0xe8, 0xc0, 0x6a);

fn sel_style() -> Style {
    Style::default()
        .bg(Color::Rgb(0x1f, 0x4e, 0x3d))
        .fg(Color::White)
        .add_modifier(Modifier::BOLD)
}

fn header_style() -> Style {
    Style::default().fg(GOLD).add_modifier(Modifier::BOLD)
}

pub fn draw(f: &mut Frame, app: &mut App) {
    let mut hits = Hits::new();
    let area = f.area();
    if too_small(area.width, area.height) {
        let msg = resize_message(app.lang);
        f.render_widget(
            Paragraph::new(msg).style(Style::default().fg(GOLD).add_modifier(Modifier::BOLD)),
            area,
        );
        app.hits = hits;
        return;
    }
    let ch = chrome(area.width, area.height);
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(3),
            Constraint::Length(ch.mini_h),
            Constraint::Length(ch.footer_h),
        ])
        .split(area);
    draw_tabs(f, app, chunks[0], &mut hits);
    match app.tab {
        Tab::Quranify => draw_quranify(f, app, chunks[1], &mut hits),
        Tab::Qari => draw_qari(f, app, chunks[1], &mut hits),
        Tab::Surah => draw_surah(f, app, chunks[1], &mut hits),
        Tab::Player => draw_player(f, app, chunks[1], &mut hits),
        Tab::Catalog => draw_catalog(f, app, chunks[1], &mut hits),
        Tab::Text => draw_text(f, app, chunks[1], &mut hits),
        Tab::Queue => draw_queue(f, app, chunks[1], &mut hits),
        Tab::Settings => draw_settings(f, app, chunks[1], &mut hits),
    }
    draw_mini(f, app, chunks[2], ch.mini_mode, &mut hits);
    draw_footer(f, app, chunks[3], &mut hits);
    app.hits = hits;
}

fn draw_tabs(f: &mut Frame, app: &App, area: Rect, hits: &mut Hits) {
    if area.width == 0 {
        return;
    }
    let logo = logo_for_width(area.width);
    let logo_w = chip_width(logo).min(area.width);
    f.render_widget(
        Paragraph::new(Span::styled(
            logo,
            Style::default()
                .fg(Color::Black)
                .bg(ACCENT)
                .add_modifier(Modifier::BOLD),
        )),
        Rect::new(area.x, area.y, logo_w, 1),
    );
    hits.push(Rect::new(area.x, area.y, logo_w, 1), Hit::Logo);
    let rest = area.width.saturating_sub(logo_w);
    if rest == 0 {
        return;
    }
    let strip = tab_strip(rest, app.lang, app.tab.index());
    let y = area.y;
    let right = area.x.saturating_add(area.width);
    let mut x = area.x.saturating_add(logo_w);
    let mut spans: Vec<Span<'static>> = Vec::new();
    let hi = Style::default()
        .fg(ACCENT)
        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED);
    let dim = Style::default().fg(DIM);
    if strip.left_more {
        let prev = strip.tabs.first().map(|(i, _)| i.saturating_sub(1)).unwrap_or(0);
        put_chip(hits, &mut spans, &mut x, y, "‹".into(), dim, Hit::Tab(prev));
    }
    for (n, (idx, label)) in strip.tabs.iter().enumerate() {
        if n > 0 || strip.left_more {
            if x + 1 >= right {
                break;
            }
            spans.push(Span::styled("│".to_string(), dim));
            x = x.saturating_add(1);
        }
        let text = format!(" {label} ");
        if x >= right {
            break;
        }
        let w = chip_width(&text);
        if x.saturating_add(w) > right {
            let avail = right.saturating_sub(x) as usize;
            if avail == 0 {
                break;
            }
            let cut = truncate_ellipsis(text.trim(), avail);
            if cut.is_empty() {
                break;
            }
            put_chip(
                hits,
                &mut spans,
                &mut x,
                y,
                cut,
                if *idx == app.tab.index() { hi } else { dim },
                Hit::Tab(*idx),
            );
            break;
        }
        put_chip(
            hits,
            &mut spans,
            &mut x,
            y,
            text,
            if *idx == app.tab.index() { hi } else { dim },
            Hit::Tab(*idx),
        );
    }
    if strip.right_more && x < right {
        let next = strip
            .tabs
            .last()
            .map(|(i, _)| (i + 1).min(Tab::ALL.len() - 1))
            .unwrap_or(0);
        put_chip(hits, &mut spans, &mut x, y, "›".into(), dim, Hit::Tab(next));
    }
    f.render_widget(
        Paragraph::new(Line::from(spans)),
        Rect::new(area.x.saturating_add(logo_w), y, rest, 1),
    );
}

fn table<'a>(header: Vec<String>, rows: Vec<Row<'a>>, widths: Vec<Constraint>, title: String) -> Table<'a> {
    Table::new(rows, widths)
        .header(Row::new(header.into_iter().map(Cell::from)).style(header_style()))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(title)
                .border_style(Style::default().fg(DIM)),
        )
        .row_highlight_style(sel_style())
        .highlight_symbol("▶ ")
}

#[allow(clippy::too_many_arguments)]
fn render_click_table(
    f: &mut Frame,
    area: Rect,
    widget: Table<'_>,
    selected: usize,
    rows: usize,
    hits: &mut Hits,
    list: ListId,
    skip: Vec<usize>,
) {
    let mut state = TableState::default().with_selected(Some(selected));
    f.render_stateful_widget(widget, area, &mut state);
    hits.push(
        area,
        Hit::Table {
            list,
            offset: state.offset(),
            has_header: true,
            rows,
            skip,
        },
    );
}

fn chip_width(text: &str) -> u16 {
    UnicodeWidthStr::width(text) as u16
}

fn put_chip(
    hits: &mut Hits,
    spans: &mut Vec<Span<'static>>,
    x: &mut u16,
    y: u16,
    text: String,
    style: Style,
    hit: Hit,
) {
    let w = chip_width(&text);
    if w == 0 {
        return;
    }
    hits.push(Rect::new(*x, y, w, 1), hit);
    spans.push(Span::styled(text, style));
    *x = x.saturating_add(w);
}

fn slim_headers_rows(
    headers: Vec<String>,
    cells: Vec<Vec<String>>,
    view: &str,
    width: u16,
) -> (Vec<String>, Vec<Vec<String>>, Vec<Constraint>) {
    let keep = visible_cols(view, headers.len(), width);
    let headers = project_row(&headers, &keep);
    let cells = cells.into_iter().map(|r| project_row(&r, &keep)).collect();
    let cons = layout::widths_for(view, headers.len(), width);
    (headers, cells, cons)
}

fn draw_quranify(f: &mut Frame, app: &App, area: Rect, hits: &mut Hits) {
    let b = &app.browse;
    let show_header = area.height >= 7;
    let show_filters = area.width >= 56 && area.height >= 8;
    let mut cs = vec![Constraint::Length(1)];
    if show_header {
        cs.push(Constraint::Length(1));
    }
    if show_filters {
        cs.push(Constraint::Length(1));
    }
    cs.push(Constraint::Min(3));
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(cs)
        .split(area);
    let mut ci = 0usize;
    let crumb_a = chunks[ci];
    ci += 1;
    let header_a = if show_header {
        let a = chunks[ci];
        ci += 1;
        Some(a)
    } else {
        None
    };
    let filter_a = if show_filters {
        let a = chunks[ci];
        ci += 1;
        Some(a)
    } else {
        None
    };
    let table_a = chunks[ci];

    // Baris 0: [<<]  remah  …  [/ Cari]  [*]
    let y = chunks[0].y;
    let mut x = chunks[0].x;
    let mut spans: Vec<Span<'static>> = Vec::new();
    let chip = Style::default().fg(GOLD);
    let link = Style::default().fg(ACCENT);
    put_chip(hits, &mut spans, &mut x, y, "[<<]".into(), chip, Hit::Back);
    spans.push(Span::raw(" "));
    x = x.saturating_add(1);
    let parts: Vec<String> = b.crumb.split(" › ").map(|s| s.to_string()).collect();
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            let sep = " › ";
            spans.push(Span::styled(sep.to_string(), Style::default().fg(DIM)));
            x = x.saturating_add(chip_width(sep));
        }
        put_chip(hits, &mut spans, &mut x, y, part.clone(), link, Hit::Crumb(i));
    }
    if !b.query.is_empty() {
        let q = format!("  /{}", b.query);
        spans.push(Span::styled(q.clone(), Style::default().fg(GOLD)));
        x = x.saturating_add(chip_width(&q));
    }
    // tombol kanan
    let fav_on = app
        .browse
        .favorite_target(&super::qf::Ctx {
            cat: catalog(),
            lib: &app.library,
            lang: app.lang,
            rtl: app.rtl,
        })
        .map(|(k, id, _)| app.library.is_favorite(&k, &id))
        .unwrap_or(false);
    let search_l = format!("[/ {}]", t("search", app.lang).trim_end_matches('…'));
    let fav_l = if fav_on { "[*]" } else { "[ ]" }.to_string();
    let right_w = chip_width(&search_l) + 1 + chip_width(&fav_l);
    let right_x = chunks[0]
        .x
        .saturating_add(chunks[0].width)
        .saturating_sub(right_w + 1);
    if right_x > x + 1 {
        let pad = " ".repeat((right_x.saturating_sub(x)) as usize);
        spans.push(Span::raw(pad));
        x = right_x;
    } else {
        spans.push(Span::raw("  "));
        x = x.saturating_add(2);
    }
    put_chip(hits, &mut spans, &mut x, y, search_l, chip, Hit::Search);
    spans.push(Span::raw(" "));
    x = x.saturating_add(1);
    put_chip(hits, &mut spans, &mut x, y, fav_l, chip, Hit::Favorite);
    f.render_widget(Paragraph::new(Line::from(spans)), crumb_a);

    if let Some(ha) = header_a {
        f.render_widget(
            Paragraph::new(truncate_ellipsis(&format!(" {}", b.header), ha.width as usize))
                .style(Style::default().add_modifier(Modifier::BOLD)),
            ha,
        );
    }

    if let Some(fa) = filter_a {
        let fy = fa.y;
        let mut fx = fa.x.saturating_add(1);
        let mut fspans = Vec::new();
        let f_right = fa.x.saturating_add(fa.width);
        let group = app.browse.filters.group.as_deref().unwrap_or(t("all", app.lang));
        let country = app
            .browse
            .filters
            .country
            .as_deref()
            .unwrap_or(t("all", app.lang));
        let riw = app
            .browse
            .filters
            .riwayah
            .as_deref()
            .unwrap_or(t("all", app.lang));
        for (label, val, hit) in [
            (t("group", app.lang), group, Hit::FilterGroup),
            (t("country", app.lang), country, Hit::FilterCountry),
            (t("riwayah", app.lang), riw, Hit::FilterRiwayah),
        ] {
            let text = format!("[{label}: {val}]");
            let tw = chip_width(&text);
            if fx.saturating_add(tw) > f_right {
                break;
            }
            put_chip(
                hits,
                &mut fspans,
                &mut fx,
                fy,
                text,
                Style::default().fg(ACCENT),
                hit,
            );
            if fx < f_right {
                fspans.push(Span::raw(" "));
                fx = fx.saturating_add(1);
            }
        }
        f.render_widget(Paragraph::new(Line::from(fspans)), fa);
    }

    let keep = visible_cols(b.view.name(), b.columns.len(), table_a.width);
    let headers = project_row(&b.columns, &keep);
    let rows: Vec<Row> = b
        .rows
        .iter()
        .map(|r| {
            if r.section {
                Row::new(vec![Cell::from(truncate_ellipsis(
                    &r.cells[0],
                    table_a.width.saturating_sub(2) as usize,
                ))])
                .style(header_style())
            } else {
                Row::new(project_row(&r.cells, &keep).into_iter().map(Cell::from))
            }
        })
        .collect();
    let row_count = b.rows.len();
    let title = format!(" {} ", t(b.view.name(), app.lang));
    let title = if title.contains('?') {
        format!(" {} ", b.view.name())
    } else {
        title
    };
    let title = truncate_ellipsis(&title, table_a.width.saturating_sub(2) as usize);
    render_click_table(
        f,
        table_a,
        table(
            headers,
            rows,
            layout::widths_for(b.view.name(), keep.len(), table_a.width),
            title,
        ),
        b.selected,
        row_count,
        hits,
        ListId::Quranify,
        b.rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| r.section.then_some(i))
            .collect(),
    );
}

fn draw_qari(f: &mut Frame, app: &App, area: Rect, hits: &mut Hits) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(3)])
        .split(area);
    let mut x = chunks[0].x.saturating_add(1);
    let mut spans = Vec::new();
    let sl = format!("[/ {}]", t("search", app.lang).trim_end_matches('…'));
    put_chip(
        hits,
        &mut spans,
        &mut x,
        chunks[0].y,
        sl,
        Style::default().fg(GOLD),
        Hit::Search,
    );
    if !app.qari.query.is_empty() {
        let q = format!("  {}", app.qari.query);
        spans.push(Span::styled(q.clone(), Style::default().fg(GOLD)));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), chunks[0]);
    let area = chunks[1];
    let list = app.qari_list();
    let cells: Vec<Vec<String>> = list
        .iter()
        .map(|r| {
            let mark = if app.qari.marked.contains(&r.id) {
                "●"
            } else {
                " "
            };
            let complete = if r.has_complete() { "✓" } else { "" };
            let riw = r
                .moshafs
                .iter()
                .map(|m| m.riwayah.clone())
                .collect::<Vec<_>>()
                .join(", ");
            vec![
                mark.to_string(),
                r.id.to_string(),
                r.name.clone(),
                r.moshafs.len().to_string(),
                complete.into(),
                riw,
            ]
        })
        .collect();
    let title = truncate_ellipsis(
        &format!(
            " MP3Quran — {} · {}: {} · {} {}{} ",
            if app.mp3.is_some() {
                format!("{} reciter", list.len())
            } else {
                app.mp3_status.clone()
            },
            t("search", app.lang).trim_end_matches('…'),
            if app.qari.query.is_empty() {
                "-"
            } else {
                &app.qari.query
            },
            app.qari.marked.len(),
            t("selected", app.lang),
            if app.qari.complete_only {
                format!(" · {}", t("complete_only", app.lang))
            } else {
                String::new()
            }
        ),
        area.width.saturating_sub(2) as usize,
    );
    let nrows = cells.len();
    let (headers, cells, cons) = slim_headers_rows(
        vec![
            "".into(),
            "ID".into(),
            t("name", app.lang).into(),
            "M".into(),
            "114".into(),
            t("riwayah", app.lang).into(),
        ],
        cells,
        "qari",
        area.width,
    );
    let rows: Vec<Row> = cells
        .into_iter()
        .map(|r| Row::new(r.into_iter().map(Cell::from)))
        .collect();
    render_click_table(
        f,
        area,
        table(headers, rows, cons, title),
        app.qari.selected,
        nrows,
        hits,
        ListId::Qari,
        vec![],
    );
}

fn draw_surah(f: &mut Frame, app: &App, area: Rect, hits: &mut Hits) {
    let cat = catalog();
    let moshaf = app.surah_moshaf();
    let cells: Vec<Vec<String>> = cat
        .surahs
        .iter()
        .map(|s| {
            let mark = if app.surah.marked.contains(&s.id) {
                "●"
            } else {
                " "
            };
            let avail = match moshaf {
                Some(m) if m.surah_list.contains(&s.id) => "✓",
                Some(_) => "·",
                None => "",
            };
            vec![
                mark.to_string(),
                format!("{:>3}", s.id),
                s.transliteration.clone(),
                rtl::shape_arabic(&s.name_arabic, app.rtl),
                surah_meaning(cat, s.id, app.lang),
                s.total_verses.to_string(),
                avail.into(),
            ]
        })
        .collect();
    let who = match (app.surah_reciter(), moshaf) {
        (Some(r), Some(m)) => format!("{} · {} ({} surah)", r.name, m.name, m.surah_count),
        _ => "Pilih qari di tab Qari (Enter)".into(),
    };
    let title = truncate_ellipsis(
        &format!(
            " {} · {} {} ",
            who,
            app.surah.marked.len(),
            t("selected", app.lang)
        ),
        area.width.saturating_sub(2) as usize,
    );
    let (headers, cells, cons) = slim_headers_rows(
        vec![
            "".into(),
            "#".into(),
            t("latin", app.lang).into(),
            t("arabic", app.lang).into(),
            t("meaning", app.lang).into(),
            t("ayahs", app.lang).into(),
            "".into(),
        ],
        cells,
        "surah_tab",
        area.width,
    );
    let rows: Vec<Row> = cells
        .into_iter()
        .map(|r| Row::new(r.into_iter().map(Cell::from)))
        .collect();
    render_click_table(
        f,
        area,
        table(headers, rows, cons, title),
        app.surah.selected,
        cat.surahs.len(),
        hits,
        ListId::Surah,
        vec![],
    );
}

/// Bungkus teks biasa (Latin) per kata.
pub fn wrap_plain(text: &str, width: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let w = UnicodeWidthStr::width(word);
        let cur = UnicodeWidthStr::width(line.as_str());
        if !line.is_empty() && cur + 1 + w > width {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

/// Baris ayat: Arab (RTL, rata kanan) + terjemahan.
pub fn ayah_lines(
    verses: &[Verse],
    width: usize,
    opts: RtlOptions,
    lang: Lang,
    both: bool,
) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let width = width.max(10);
    for v in verses {
        let f = AyahFormat {
            width,
            align: true,
            prepare: true,
            opts,
            surah: Some(v.surah),
        };
        for l in format_arabic_ayah(&v.arabic, v.ayah, f) {
            lines.push(Line::from(Span::styled(
                l,
                Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
            )));
        }
        let primary = match lang {
            Lang::Id => &v.id,
            Lang::En => &v.en,
        };
        for l in wrap_plain(&format!("{}. {}", v.ayah, primary), width) {
            lines.push(Line::from(Span::styled(l, Style::default().fg(ACCENT))));
        }
        if both {
            let secondary = match lang {
                Lang::Id => &v.en,
                Lang::En => &v.id,
            };
            if !secondary.is_empty() {
                for l in wrap_plain(secondary, width) {
                    lines.push(Line::from(Span::styled(l, Style::default().fg(DIM))));
                }
            }
        }
        lines.push(Line::from(""));
    }
    lines
}

fn draw_player(f: &mut Frame, app: &App, area: Rect, hits: &mut Hits) {
    let split = pane_split(area.width, area.height);
    let cols = match split {
        PaneSplit::Horizontal => Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(38), Constraint::Percentage(62)])
            .split(area),
        PaneSplit::Vertical => Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
            .split(area),
        PaneSplit::PrimaryOnly => Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(3)])
            .split(area),
    };
    let queue_area = if split == PaneSplit::PrimaryOnly {
        None
    } else {
        Some(cols[0])
    };
    let text_area = if split == PaneSplit::PrimaryOnly {
        cols[0]
    } else {
        cols[1]
    };
    let (tracks, index) = app
        .player
        .as_ref()
        .map(|c| (c.playlist.tracks.clone(), c.playlist.index))
        .unwrap_or_default();
    if let Some(qa) = queue_area {
        let cells: Vec<Vec<String>> = tracks
            .iter()
            .enumerate()
            .map(|(i, tr)| {
                let mark = if i == index { "♪" } else { " " };
                vec![
                    mark.to_string(),
                    format!("{:>3}", tr.surah),
                    tr.surah_name.clone(),
                    tr.reciter_name.clone(),
                ]
            })
            .collect();
        let (headers, cells, cons) = slim_headers_rows(
            vec![
                "".into(),
                "#".into(),
                "Surah".into(),
                t("reciter", app.lang).into(),
            ],
            cells,
            "playerq",
            qa.width,
        );
        let rows: Vec<Row> = cells
            .into_iter()
            .map(|r| Row::new(r.into_iter().map(Cell::from)))
            .collect();
        let title = truncate_ellipsis(
            &format!(" {} ({}) ", t("queue", app.lang), tracks.len()),
            qa.width.saturating_sub(2) as usize,
        );
        render_click_table(
            f,
            qa,
            table(headers, rows, cons, title),
            app.player_sel,
            tracks.len(),
            hits,
            ListId::PlayerQueue,
            vec![],
        );
    }
    let cur = tracks.get(index);
    let surah = cur.map(|t| t.surah).unwrap_or(0);
    let cat = catalog();
    let title = cur
        .map(|tr| {
            let s = cat.surah(tr.surah);
            format!(
                " {} {} {} · {} ",
                tr.surah,
                s.map(|s| s.transliteration.clone())
                    .unwrap_or_else(|| tr.surah_name.clone()),
                s.map(|s| rtl::shape_arabic(&s.name_arabic, app.rtl))
                    .unwrap_or_default(),
                tr.reciter_name
            )
        })
        .unwrap_or_else(|| format!(" {} ", t("tab_player", app.lang)));
    let title = truncate_ellipsis(&title, text_area.width.saturating_sub(2) as usize);
    let block = Block::default()
        .borders(Borders::ALL)
        .title(title)
        .border_style(Style::default().fg(DIM));
    let inner = block.inner(text_area);
    f.render_widget(block, text_area);
    let body: Vec<Line> = match &app.verses {
        Some((n, v)) if *n == surah => ayah_lines(v, inner.width as usize, app.rtl, app.lang, false),
        _ if surah == 0 => vec![Line::from(t("mini_idle", app.lang))],
        _ if app.text.loading => vec![Line::from(t("loading", app.lang))],
        _ => vec![Line::from(app.text.error.clone().unwrap_or_default())],
    };
    f.render_widget(Paragraph::new(body).scroll((app.text.scroll, 0)), inner);
    hits.push(inner, Hit::TextPane);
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

fn draw_catalog(f: &mut Frame, app: &App, area: Rect, hits: &mut Hits) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(3)])
        .split(area);
    let mut x = chunks[0].x.saturating_add(1);
    let mut spans = Vec::new();
    for (i, typ) in CATALOG_TYPES.iter().enumerate() {
        let label = if i == app.catalog_type {
            format!("[{typ}]")
        } else {
            format!(" {typ} ")
        };
        let style = if i == app.catalog_type {
            Style::default().fg(GOLD).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(ACCENT)
        };
        let tw = chip_width(&label);
        if x.saturating_add(tw) > chunks[0].x.saturating_add(chunks[0].width) {
            break;
        }
        put_chip(
            hits,
            &mut spans,
            &mut x,
            chunks[0].y,
            label,
            style,
            Hit::CatalogType(i),
        );
        spans.push(Span::raw(" "));
        x = x.saturating_add(1);
    }
    f.render_widget(Paragraph::new(Line::from(spans)), chunks[0]);
    let (headers, cells, cons) = slim_headers_rows(
        vec![
            "ID".into(),
            t("name", app.lang).into(),
            "".into(),
            "".into(),
            "".into(),
        ],
        catalog_rows(app),
        "catalog",
        chunks[1].width,
    );
    let n = cells.len();
    let rows: Vec<Row> = cells
        .into_iter()
        .map(|r| Row::new(r.into_iter().map(Cell::from)))
        .collect();
    let title = truncate_ellipsis(
        &format!(" {} — ([ ] ganti) ", t("tab_catalog", app.lang)),
        chunks[1].width.saturating_sub(2) as usize,
    );
    render_click_table(
        f,
        chunks[1],
        table(headers, rows, cons, title),
        app.catalog_sel,
        n,
        hits,
        ListId::Catalog,
        vec![],
    );
}

fn draw_text(f: &mut Frame, app: &App, area: Rect, hits: &mut Hits) {
    let cat = catalog();
    let n = app.text.surah;
    let s = cat.surah(n);
    let title = format!(
        " {} {} {} · {} · {} {}  ([ ] surah, ↑↓ gulir) ",
        n,
        s.map(|s| s.transliteration.clone()).unwrap_or_default(),
        s.map(|s| rtl::shape_arabic(&s.name_arabic, app.rtl))
            .unwrap_or_default(),
        surah_meaning(cat, n, app.lang),
        s.map(|s| s.total_verses).unwrap_or(0),
        t("ayahs", app.lang)
    );
    let title = truncate_ellipsis(&title, area.width.saturating_sub(2) as usize);
    let block = Block::default()
        .borders(Borders::ALL)
        .title(title)
        .border_style(Style::default().fg(DIM));
    let inner = block.inner(area);
    f.render_widget(block, area);
    let body = match &app.verses {
        Some((m, v)) if *m == n => ayah_lines(v, inner.width as usize, app.rtl, app.lang, true),
        _ if app.text.loading => vec![Line::from(t("loading", app.lang))],
        _ => vec![Line::from(
            app.text
                .error
                .clone()
                .unwrap_or_else(|| t("loading", app.lang).into()),
        )],
    };
    f.render_widget(Paragraph::new(body).scroll((app.text.scroll, 0)), inner);
    hits.push(inner, Hit::TextPane);
}

fn draw_queue(f: &mut Frame, app: &App, area: Rect, hits: &mut Hits) {
    let q = &app.queue;
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(3)])
        .split(area);
    let done = q
        .items
        .iter()
        .filter(|i| !matches!(i.status.as_str(), "antre" | "mengunduh"))
        .count();
    let ratio = if q.items.is_empty() {
        0.0
    } else {
        done as f64 / q.items.len() as f64
    };
    f.render_widget(
        Gauge::default()
            .gauge_style(Style::default().fg(ACCENT))
            .ratio(ratio)
            .label(truncate_ellipsis(
                &format!(
                    "{done}/{} berkas · {}{}",
                    q.items.len(),
                    fmt_bytes(q.items.iter().map(|i| i.bytes).sum()),
                    if q.running {
                        " · berjalan (x berhenti)"
                    } else {
                        ""
                    }
                ),
                chunks[0].width as usize,
            )),
        chunks[0],
    );
    let cells: Vec<Vec<String>> = q
        .items
        .iter()
        .map(|i| {
            let pct = match i.expected {
                Some(e) if e > 0 => format!("{:>3}%", (i.bytes * 100 / e).min(100)),
                _ => String::new(),
            };
            vec![i.name.clone(), i.status.clone(), fmt_bytes(i.bytes), pct]
        })
        .collect();
    let (headers, cells, cons) = slim_headers_rows(
        vec![
            "Berkas".into(),
            t("status", app.lang).into(),
            "Ukuran".into(),
            "%".into(),
        ],
        cells,
        "queue",
        chunks[1].width,
    );
    let rows: Vec<Row> = cells
        .into_iter()
        .map(|r| Row::new(r.into_iter().map(Cell::from)))
        .collect();
    let title = truncate_ellipsis(
        &format!(
            " {} — MP3Quran → {} ",
            t("tab_queue", app.lang),
            app.settings.out_path().join("audio").display()
        ),
        chunks[1].width.saturating_sub(2) as usize,
    );
    render_click_table(
        f,
        chunks[1],
        table(headers, rows, cons, title),
        q.selected,
        q.items.len(),
        hits,
        ListId::Queue,
        vec![],
    );
}

fn draw_settings(f: &mut Frame, app: &App, area: Rect, hits: &mut Hits) {
    let desc = |k: &str| -> &'static str {
        match k {
            "out_dir" => "Folder unduhan MP3Quran/Tanzil",
            "workers" => "Unduhan paralel (1–16)",
            "min_free_gb" => "Berhenti jika ruang bebas di bawah (GB)",
            "lang" => "Bahasa nama qari MP3Quran (eng/ar)",
            "rtl_shaping" => "Shaping + bidi Arab (matikan untuk terminal RTL asli)",
            "arabic_script" => "Naskah: simple / simple-clean / uthmani",
            "show_harakat" => "Tampilkan harakat",
            "ayah_marker" => "Penanda ayat: paren (١) atau ornament ﴿١﴾",
            "mouse" => {
                "Tetikus di TUI (mati: seleksi teks terminal; Shift+seret tetap memilih di banyak terminal)"
            }
            _ => "Bahasa antarmuka: id / en",
        }
    };
    let cells: Vec<Vec<String>> = SETTING_KEYS
        .iter()
        .enumerate()
        .map(|(i, k)| vec![k.to_string(), app.setting_value(i), desc(k).into()])
        .collect();
    let (headers, cells, cons) = slim_headers_rows(
        vec!["Kunci".into(), "Nilai".into(), "".into()],
        cells,
        "settings",
        area.width,
    );
    let rows: Vec<Row> = cells
        .into_iter()
        .map(|r| Row::new(r.into_iter().map(Cell::from)))
        .collect();
    let title = truncate_ellipsis(
        &format!(
            " {} (Enter ubah · disimpan otomatis) ",
            t("tab_settings", app.lang)
        ),
        area.width.saturating_sub(2) as usize,
    );
    render_click_table(
        f,
        area,
        table(headers, rows, cons, title),
        app.settings_sel,
        SETTING_KEYS.len(),
        hits,
        ListId::Settings,
        vec![],
    );
}

fn draw_mini(f: &mut Frame, app: &App, area: Rect, mode: MiniMode, hits: &mut Hits) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(ACCENT))
        .title(" ♪ ");
    let inner = block.inner(area);
    f.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }
    let cur = app.player.as_ref().and_then(|c| c.current().cloned());
    let st = app.status.clone();
    let (state, pos, dur, vol) = st
        .map(|s| (s.state, s.position, s.duration, s.volume))
        .unwrap_or((PlayState::Stopped, None, None, 70));
    let (repeat, cont, idx, total) = app
        .player
        .as_ref()
        .map(|c| {
            (
                c.playlist.repeat_surah,
                c.playlist.continuous,
                c.playlist.index + 1,
                c.playlist.tracks.len(),
            )
        })
        .unwrap_or((false, false, 0, 0));
    let playing = state == PlayState::Playing;
    let title = match &cur {
        None => t("mini_idle", app.lang).to_string(),
        Some(tr) => {
            let ar = catalog()
                .surah(tr.surah)
                .map(|s| rtl::shape_arabic(&s.name_arabic, app.rtl))
                .unwrap_or_default();
            let raw = format!("{} {}  {ar}", state.label(), tr.label());
            raw
        }
    };
    let time_s = format!(
        "{} / {}",
        crate::player::fmt_time(pos),
        crate::player::fmt_time(dur)
    );
    let flags = format!(
        "{}{}",
        if repeat { " R" } else { "" },
        if cont { " C" } else { "" }
    );
    let meta = format!(" vol {vol} [{idx}/{total}]{flags}");

    let play_l = if playing { BTN_PAUSE } else { BTN_PLAY };
    let active = Style::default()
        .fg(Color::Black)
        .bg(GOLD)
        .add_modifier(Modifier::BOLD);
    let idle = Style::default().fg(GOLD).add_modifier(Modifier::BOLD);
    let btns: &[(&str, Hit, bool)] = &[
        (BTN_PREV_L, Hit::MiniPrev, false),
        (play_l, Hit::MiniPlay, playing),
        (BTN_NEXT_L, Hit::MiniNext, false),
        (BTN_STOP, Hit::MiniStop, false),
        (BTN_REPEAT, Hit::MiniRepeat, repeat),
        (BTN_CONT, Hit::MiniContinuous, cont),
        (BTN_VOLDN, Hit::MiniVolDown, false),
        (BTN_VOLUP, Hit::MiniVolUp, false),
    ];
    let w = inner.width;
    let spaced = mini_buttons_width(true, playing) <= w;
    let single = mode == MiniMode::Single || inner.height == 1;

    let paint_buttons = |hits: &mut Hits, x: &mut u16, y: u16, spans: &mut Vec<Span<'static>>| {
        for (i, (label, hit, on)) in btns.iter().enumerate() {
            if i > 0 && spaced {
                if *x + 1 > inner.x.saturating_add(w) {
                    break;
                }
                let gap = if *hit == Hit::MiniVolDown { 2 } else { 1 };
                spans.push(Span::raw(" ".repeat(gap as usize)));
                *x = x.saturating_add(gap);
            }
            if *x >= inner.x.saturating_add(w) {
                break;
            }
            put_chip(
                hits,
                spans,
                x,
                y,
                (*label).to_string(),
                if *on { active } else { idle },
                hit.clone(),
            );
        }
    };

    let paint_progress = |hits: &mut Hits,
                          spans: &mut Vec<Span<'static>>,
                          x: &mut u16,
                          y: u16,
                          remain: u16,
                          show_time: bool,
                          show_meta: bool| {
        let time_part = if show_time {
            format!(" {time_s}")
        } else {
            String::new()
        };
        let meta_part = if show_meta { meta.clone() } else { String::new() };
        let extra = chip_width(&time_part) + chip_width(&meta_part);
        let bar_w = remain.saturating_sub(extra.saturating_add(1));
        if bar_w >= 4 {
            if *x + 1 < inner.x.saturating_add(w) {
                spans.push(Span::raw(" "));
                *x = x.saturating_add(1);
            }
            let bar = crate::player::progress_bar(pos, dur, bar_w as usize);
            hits.push(Rect::new(*x, y, bar_w, 1), Hit::Progress);
            spans.push(Span::styled(bar, Style::default().fg(ACCENT)));
            *x = x.saturating_add(bar_w);
        }
        if !time_part.is_empty() && *x < inner.x.saturating_add(w) {
            let tw = chip_width(&time_part).min(inner.x.saturating_add(w).saturating_sub(*x));
            let tcut = truncate_ellipsis(&time_part, tw as usize);
            spans.push(Span::raw(tcut));
            *x = x.saturating_add(tw);
        }
        if !meta_part.is_empty() && *x < inner.x.saturating_add(w) {
            let mw = chip_width(&meta_part).min(inner.x.saturating_add(w).saturating_sub(*x));
            spans.push(Span::raw(truncate_ellipsis(&meta_part, mw as usize)));
        }
    };

    if single {
        let mut spans = Vec::new();
        let mut x = inner.x;
        let y = inner.y;
        paint_buttons(hits, &mut x, y, &mut spans);
        let used = x.saturating_sub(inner.x);
        let remain = w.saturating_sub(used);
        // Judul muat di sisa sebelum progres/waktu.
        let show_time = remain >= 28;
        let show_meta = remain >= 48;
        let time_w = if show_time {
            chip_width(&format!(" {time_s}"))
        } else {
            0
        };
        let meta_w = if show_meta { chip_width(&meta) } else { 0 };
        let title_budget = remain.saturating_sub(time_w + meta_w + 6).min(40);
        if title_budget >= 6 {
            spans.push(Span::raw(" "));
            x = x.saturating_add(1);
            let tcut = truncate_ellipsis(&title, title_budget as usize);
            let tw = chip_width(&tcut);
            let style = if cur.is_some() {
                Style::default().add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(DIM)
            };
            spans.push(Span::styled(tcut, style));
            x = x.saturating_add(tw);
        }
        let remain2 = inner.x.saturating_add(w).saturating_sub(x);
        paint_progress(hits, &mut spans, &mut x, y, remain2, show_time, show_meta);
        f.render_widget(Paragraph::new(Line::from(spans)), inner);
        return;
    }

    // Dua baris: judul, lalu kontrol + progres.
    let title_style = if cur.is_some() {
        Style::default().add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(DIM)
    };
    let line0 = Line::from(Span::styled(truncate_ellipsis(&title, w as usize), title_style));
    let mut spans = Vec::new();
    let mut x = inner.x;
    let y = inner.y.saturating_add(1);
    paint_buttons(hits, &mut x, y, &mut spans);
    let remain = inner.x.saturating_add(w).saturating_sub(x);
    let show_time = remain >= 16;
    let show_meta = remain >= 36;
    paint_progress(hits, &mut spans, &mut x, y, remain, show_time, show_meta);
    f.render_widget(Paragraph::new(vec![line0, Line::from(spans)]), inner);
}

fn draw_footer(f: &mut Frame, app: &App, area: Rect, hits: &mut Hits) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let w = area.width as usize;
    let status = match &app.input {
        Some(inp) => {
            hits.push(Rect::new(area.x, area.y, area.width, 1), Hit::Search);
            let raw = format!(" {}: {}▏  (Enter · Esc)", inp.prompt, inp.buffer);
            truncate_ellipsis(&raw, w)
        }
        None => truncate_ellipsis(&format!(" {}", app.message), w),
    };
    let hints = footer_hints(app.tab, app.lang, w.saturating_sub(1));
    if area.height == 1 {
        let line = if app.input.is_some() || !app.message.is_empty() {
            status
        } else {
            truncate_ellipsis(&format!(" {hints}"), w)
        };
        f.render_widget(
            Paragraph::new(Span::styled(
                line,
                if app.input.is_some() || !app.message.is_empty() {
                    Style::default().fg(GOLD)
                } else {
                    Style::default().fg(DIM)
                },
            )),
            area,
        );
        return;
    }
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(area);
    f.render_widget(
        Paragraph::new(Span::styled(status, Style::default().fg(GOLD))),
        chunks[0],
    );
    f.render_widget(
        Paragraph::new(Span::styled(
            format!(" {hints}").chars().take(1000).collect::<String>(),
            Style::default().fg(DIM),
        )),
        chunks[1],
    );
    // Pastikan tidak melebihi lebar: footer_hints sudah dipotong; prefix spasi.
}
