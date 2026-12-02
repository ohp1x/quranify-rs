//! Rendering ratatui.

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Gauge, Paragraph, Row, Table, TableState, Tabs, Wrap};
use ratatui::Frame;
use unicode_width::UnicodeWidthStr;

use super::app::{App, Tab, CATALOG_TYPES, SETTING_KEYS};
use super::mouse::{
    Hit, Hits, ListId, BTN_CONT, BTN_NEXT_L, BTN_PAUSE, BTN_PLAY, BTN_PREV_L, BTN_REPEAT, BTN_STOP,
    BTN_VOLDN, BTN_VOLUP,
};
use super::qf::surah_meaning;
use crate::http::fmt_bytes;
use crate::labels::{t, Lang};
use crate::player::engine::PlayState;
use crate::player::progress_bar;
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
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(5),
            Constraint::Length(5),
            Constraint::Length(2),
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
    draw_mini(f, app, chunks[2], &mut hits);
    draw_footer(f, app, chunks[3], &mut hits);
    app.hits = hits;
}

fn draw_tabs(f: &mut Frame, app: &App, area: Rect, hits: &mut Hits) {
    let titles: Vec<String> = Tab::ALL
        .iter()
        .enumerate()
        .map(|(i, tab)| format!("F{} {}", i + 1, t(tab.key(), app.lang)))
        .collect();
    let split = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(10), Constraint::Min(10)])
        .split(area);
    f.render_widget(
        Paragraph::new(Span::styled(
            " quranify ",
            Style::default()
                .fg(Color::Black)
                .bg(ACCENT)
                .add_modifier(Modifier::BOLD),
        )),
        split[0],
    );
    hits.push(split[0], Hit::Logo);
    f.render_widget(
        Tabs::new(titles.iter().map(|s| s.as_str()).collect::<Vec<_>>())
            .select(app.tab.index())
            .style(Style::default().fg(DIM))
            .highlight_style(
                Style::default()
                    .fg(ACCENT)
                    .add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
            )
            .divider("│"),
        split[1],
    );
    // Padding kiri/kanan 1 sel + pembagi "│" (lebar 1), sesuai bawaan ratatui Tabs.
    let mut x = split[1].x;
    let y = split[1].y;
    let right = split[1].x.saturating_add(split[1].width);
    for (i, title) in titles.iter().enumerate() {
        let w = 1 + chip_width(title) + 1;
        if x >= right {
            break;
        }
        let vis = w.min(right.saturating_sub(x));
        hits.push(Rect::new(x, y, vis, 1), Hit::Tab(i));
        x = x.saturating_add(w);
        if i + 1 < titles.len() {
            x = x.saturating_add(1); // divider
        }
    }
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

fn widths_for(view: &str, n: usize) -> Vec<Constraint> {
    match (view, n) {
        ("reciter", 6) | ("surahs", 6) => vec![
            Constraint::Length(4),
            Constraint::Length(18),
            Constraint::Length(14),
            Constraint::Min(16),
            Constraint::Length(5),
            Constraint::Length(10),
        ],
        ("reciters", 5) => vec![
            Constraint::Length(5),
            Constraint::Min(22),
            Constraint::Length(16),
            Constraint::Length(22),
            Constraint::Min(16),
        ],
        ("surah", 4) | ("group", 4) => vec![
            Constraint::Length(5),
            Constraint::Min(24),
            Constraint::Length(18),
            Constraint::Min(18),
        ],
        ("collection", 4) | ("reciter", 4) => vec![
            Constraint::Length(4),
            Constraint::Min(28),
            Constraint::Length(20),
            Constraint::Min(18),
        ],
        (_, 3) => vec![Constraint::Min(30), Constraint::Length(30), Constraint::Min(10)],
        (_, 2) => vec![Constraint::Min(30), Constraint::Length(16)],
        _ => vec![Constraint::Min(10); n.max(1)],
    }
}

fn draw_quranify(f: &mut Frame, app: &App, area: Rect, hits: &mut Hits) {
    let b = &app.browse;
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(3),
        ])
        .split(area);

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
    f.render_widget(Paragraph::new(Line::from(spans)), chunks[0]);

    f.render_widget(
        Paragraph::new(format!(" {}", b.header))
            .style(Style::default().add_modifier(Modifier::BOLD))
            .wrap(Wrap { trim: true }),
        chunks[1],
    );

    // Filter
    let fy = chunks[2].y;
    let mut fx = chunks[2].x.saturating_add(1);
    let mut fspans = Vec::new();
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
        put_chip(
            hits,
            &mut fspans,
            &mut fx,
            fy,
            text,
            Style::default().fg(ACCENT),
            hit,
        );
        fspans.push(Span::raw(" "));
        fx = fx.saturating_add(1);
    }
    f.render_widget(Paragraph::new(Line::from(fspans)), chunks[2]);

    let rows: Vec<Row> = b
        .rows
        .iter()
        .map(|r| {
            if r.section {
                Row::new(vec![Cell::from(r.cells[0].clone())]).style(header_style())
            } else {
                Row::new(r.cells.iter().map(|c| Cell::from(c.clone())))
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
    render_click_table(
        f,
        chunks[3],
        table(
            b.columns.clone(),
            rows,
            widths_for(b.view.name(), b.columns.len()),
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
    let rows: Vec<Row> = list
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
            Row::new(vec![
                mark.to_string(),
                r.id.to_string(),
                r.name.clone(),
                r.moshafs.len().to_string(),
                complete.into(),
                riw,
            ])
        })
        .collect();
    let title = format!(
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
    );
    let nrows = rows.len();
    render_click_table(
        f,
        area,
        table(
            vec![
                "".into(),
                "ID".into(),
                t("name", app.lang).into(),
                "M".into(),
                "114".into(),
                t("riwayah", app.lang).into(),
            ],
            rows,
            vec![
                Constraint::Length(1),
                Constraint::Length(5),
                Constraint::Min(26),
                Constraint::Length(2),
                Constraint::Length(3),
                Constraint::Min(20),
            ],
            title,
        ),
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
    let rows: Vec<Row> = cat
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
            Row::new(vec![
                mark.to_string(),
                format!("{:>3}", s.id),
                s.transliteration.clone(),
                rtl::shape_arabic(&s.name_arabic, app.rtl),
                surah_meaning(cat, s.id, app.lang),
                s.total_verses.to_string(),
                avail.into(),
            ])
        })
        .collect();
    let who = match (app.surah_reciter(), moshaf) {
        (Some(r), Some(m)) => format!("{} · {} ({} surah)", r.name, m.name, m.surah_count),
        _ => "Pilih qari di tab Qari (Enter)".into(),
    };
    let title = format!(
        " {} · {} {} ",
        who,
        app.surah.marked.len(),
        t("selected", app.lang)
    );
    render_click_table(
        f,
        area,
        table(
            vec![
                "".into(),
                "#".into(),
                t("latin", app.lang).into(),
                t("arabic", app.lang).into(),
                t("meaning", app.lang).into(),
                t("ayahs", app.lang).into(),
                "".into(),
            ],
            rows,
            vec![
                Constraint::Length(1),
                Constraint::Length(4),
                Constraint::Length(18),
                Constraint::Length(14),
                Constraint::Min(20),
                Constraint::Length(5),
                Constraint::Length(2),
            ],
            title,
        ),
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
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(38), Constraint::Percentage(62)])
        .split(area);
    let (tracks, index) = app
        .player
        .as_ref()
        .map(|c| (c.playlist.tracks.clone(), c.playlist.index))
        .unwrap_or_default();
    let rows: Vec<Row> = tracks
        .iter()
        .enumerate()
        .map(|(i, tr)| {
            let mark = if i == index { "♪" } else { " " };
            Row::new(vec![
                mark.to_string(),
                format!("{:>3}", tr.surah),
                tr.surah_name.clone(),
                tr.reciter_name.clone(),
            ])
        })
        .collect();
    render_click_table(
        f,
        cols[0],
        table(
            vec![
                "".into(),
                "#".into(),
                "Surah".into(),
                t("reciter", app.lang).into(),
            ],
            rows,
            vec![
                Constraint::Length(1),
                Constraint::Length(4),
                Constraint::Min(12),
                Constraint::Min(12),
            ],
            format!(" {} ({}) ", t("queue", app.lang), tracks.len()),
        ),
        app.player_sel,
        tracks.len(),
        hits,
        ListId::PlayerQueue,
        vec![],
    );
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
    let block = Block::default()
        .borders(Borders::ALL)
        .title(title)
        .border_style(Style::default().fg(DIM));
    let inner = block.inner(cols[1]);
    f.render_widget(block, cols[1]);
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
    let rows_data = catalog_rows(app);
    let rows: Vec<Row> = rows_data
        .iter()
        .map(|r| Row::new(r.iter().cloned().map(Cell::from)))
        .collect();
    let n = rows.len();
    render_click_table(
        f,
        chunks[1],
        table(
            vec![
                "ID".into(),
                t("name", app.lang).into(),
                "".into(),
                "".into(),
                "".into(),
            ],
            rows,
            vec![
                Constraint::Length(14),
                Constraint::Min(24),
                Constraint::Length(14),
                Constraint::Length(8),
                Constraint::Min(20),
            ],
            format!(" {} — ([ ] ganti) ", t("tab_catalog", app.lang)),
        ),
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
            .label(format!(
                "{done}/{} berkas · {}{}",
                q.items.len(),
                fmt_bytes(q.items.iter().map(|i| i.bytes).sum()),
                if q.running {
                    " · berjalan (x berhenti)"
                } else {
                    ""
                }
            )),
        chunks[0],
    );
    let rows: Vec<Row> = q
        .items
        .iter()
        .map(|i| {
            let pct = match i.expected {
                Some(e) if e > 0 => format!("{:>3}%", (i.bytes * 100 / e).min(100)),
                _ => String::new(),
            };
            Row::new(vec![i.name.clone(), i.status.clone(), fmt_bytes(i.bytes), pct])
        })
        .collect();
    render_click_table(
        f,
        chunks[1],
        table(
            vec![
                "Berkas".into(),
                t("status", app.lang).into(),
                "Ukuran".into(),
                "%".into(),
            ],
            rows,
            vec![
                Constraint::Min(30),
                Constraint::Length(24),
                Constraint::Length(10),
                Constraint::Length(5),
            ],
            format!(
                " {} — MP3Quran → {} ",
                t("tab_queue", app.lang),
                app.settings.out_path().join("audio").display()
            ),
        ),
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
    let rows: Vec<Row> = SETTING_KEYS
        .iter()
        .enumerate()
        .map(|(i, k)| Row::new(vec![k.to_string(), app.setting_value(i), desc(k).into()]))
        .collect();
    render_click_table(
        f,
        area,
        table(
            vec!["Kunci".into(), "Nilai".into(), "".into()],
            rows,
            vec![
                Constraint::Length(14),
                Constraint::Length(24),
                Constraint::Min(20),
            ],
            format!(
                " {} (Enter ubah · disimpan otomatis) ",
                t("tab_settings", app.lang)
            ),
        ),
        app.settings_sel,
        SETTING_KEYS.len(),
        hits,
        ListId::Settings,
        vec![],
    );
}

fn draw_mini(f: &mut Frame, app: &App, area: Rect, hits: &mut Hits) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(ACCENT))
        .title(" ♪ ");
    let inner = block.inner(area);
    f.render_widget(block, area);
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
    let line0 = match &cur {
        None => Line::from(Span::styled(t("mini_idle", app.lang), Style::default().fg(DIM))),
        Some(tr) => {
            let ar = catalog()
                .surah(tr.surah)
                .map(|s| rtl::shape_arabic(&s.name_arabic, app.rtl))
                .unwrap_or_default();
            Line::from(vec![
                Span::styled(
                    format!("{} ", state.label()),
                    Style::default().fg(GOLD).add_modifier(Modifier::BOLD),
                ),
                Span::styled(tr.label(), Style::default().add_modifier(Modifier::BOLD)),
                Span::raw(format!("  {ar}")),
            ])
        }
    };
    let bar = progress_bar(pos, dur, 30);
    let flags = format!(
        "{}{}",
        if repeat { " [ulang]" } else { "" },
        if cont { " [beruntun]" } else { "" }
    );
    let rest = format!(
        " {} / {}  vol {vol}  [{idx}/{total}]{flags}",
        crate::player::fmt_time(pos),
        crate::player::fmt_time(dur),
    );
    let line1 = Line::from(vec![
        Span::styled(bar.clone(), Style::default().fg(ACCENT)),
        Span::raw(rest),
    ]);
    // Tombol di baris ketiga (ASCII, selalu terbaca).
    let playing = state == PlayState::Playing;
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
    let mut bspans = Vec::new();
    if inner.height >= 3 {
        let mut bx = inner.x;
        let by = inner.y.saturating_add(2);
        for (i, (label, hit, on)) in btns.iter().enumerate() {
            if i > 0 {
                bspans.push(Span::raw(" "));
                bx = bx.saturating_add(1);
            }
            // jarak kecil sebelum volume
            if *hit == Hit::MiniVolDown {
                bspans.push(Span::raw("  "));
                bx = bx.saturating_add(2);
            }
            put_chip(
                hits,
                &mut bspans,
                &mut bx,
                by,
                (*label).to_string(),
                if *on { active } else { idle },
                hit.clone(),
            );
        }
    }
    if inner.width > 0 && inner.height > 0 {
        // Bilah progres: 30 glif di kiri baris 2.
        let bw = chip_width(&bar).min(inner.width);
        if bw > 0 && inner.height >= 2 {
            hits.push(
                Rect::new(inner.x, inner.y.saturating_add(1), bw, 1),
                Hit::Progress,
            );
        }
        let mut lines = vec![line0];
        if inner.height >= 2 {
            lines.push(line1);
        }
        if inner.height >= 3 {
            lines.push(Line::from(bspans));
        }
        f.render_widget(Paragraph::new(lines), inner);
    }
}

fn draw_footer(f: &mut Frame, app: &App, area: Rect, hits: &mut Hits) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(area);
    let top = match &app.input {
        Some(inp) => {
            hits.push(chunks[0], Hit::Search);
            Line::from(vec![
                Span::styled(format!(" {}: ", inp.prompt), Style::default().fg(GOLD)),
                Span::raw(format!("{}▏", inp.buffer)),
                Span::styled("  (Enter ok · Esc batal)", Style::default().fg(DIM)),
            ])
        }
        None => Line::from(Span::styled(
            format!(" {}", app.message),
            Style::default().fg(GOLD),
        )),
    };
    f.render_widget(Paragraph::new(top), chunks[0]);
    let hints = match app.tab {
        Tab::Quranify => "Enter buka/putar · p putar · a semua · x acak · f favorit · m moshaf · / cari · Esc kembali · H R S C G T F · g/o/w filter · L bahasa",
        Tab::Qari => "↑↓ pilih · Enter → Surah · spasi tandai · d unduh · l lengkap saja · / cari",
        Tab::Surah => "Enter/p putar · spasi tandai · e rentang · m moshaf · d unduh · t teks",
        Tab::Player => "Enter putar track · ↑↓ antrean",
        Tab::Catalog => "[ ] tipe · Enter buka di Quranify",
        Tab::Text => "[ ] surah · ↑↓ PgUp/PgDn gulir",
        Tab::Queue => "x hentikan unduhan (lanjut otomatis lain kali)",
        Tab::Settings => "Enter ubah",
    };
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(format!(" {hints}"), Style::default().fg(DIM)),
            Span::styled(
                "  │ spasi jeda · n/b · ←/→ ±10s · +/- vol · s stop · r ulang · c beruntun · Tab · q keluar · klik/gulir tetikus (Shift+seret pilih teks)",
                Style::default().fg(DIM),
            ),
        ])),
        chunks[1],
    );
}
