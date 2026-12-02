//! Rendering ratatui.

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Gauge, Paragraph, Row, Table, TableState, Tabs, Wrap};
use ratatui::Frame;
use unicode_width::UnicodeWidthStr;

use super::app::{App, Tab, CATALOG_TYPES, SETTING_KEYS};
use super::qf::surah_meaning;
use crate::http::fmt_bytes;
use crate::labels::{t, Lang};
use crate::player::engine::PlayState;
use crate::player::{fmt_time, progress_bar};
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

pub fn draw(f: &mut Frame, app: &App) {
    let area = f.area();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(5),
            Constraint::Length(4),
            Constraint::Length(2),
        ])
        .split(area);
    draw_tabs(f, app, chunks[0]);
    match app.tab {
        Tab::Quranify => draw_quranify(f, app, chunks[1]),
        Tab::Qari => draw_qari(f, app, chunks[1]),
        Tab::Surah => draw_surah(f, app, chunks[1]),
        Tab::Player => draw_player(f, app, chunks[1]),
        Tab::Catalog => draw_catalog(f, app, chunks[1]),
        Tab::Text => draw_text(f, app, chunks[1]),
        Tab::Queue => draw_queue(f, app, chunks[1]),
        Tab::Settings => draw_settings(f, app, chunks[1]),
    }
    draw_mini(f, app, chunks[2]);
    draw_footer(f, app, chunks[3]);
}

fn draw_tabs(f: &mut Frame, app: &App, area: Rect) {
    let titles: Vec<Line> = Tab::ALL
        .iter()
        .enumerate()
        .map(|(i, tab)| Line::from(format!("F{} {}", i + 1, t(tab.key(), app.lang))))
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
    f.render_widget(
        Tabs::new(titles)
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

fn draw_quranify(f: &mut Frame, app: &App, area: Rect) {
    let b = &app.browse;
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(2), Constraint::Min(3)])
        .split(area);
    let mut crumb = vec![Span::styled(format!(" {}", b.crumb), Style::default().fg(ACCENT))];
    if !b.query.is_empty() {
        crumb.push(Span::styled(
            format!("   /{}", b.query),
            Style::default().fg(GOLD),
        ));
    }
    f.render_widget(Paragraph::new(Line::from(crumb)), chunks[0]);
    f.render_widget(
        Paragraph::new(format!(" {}", b.header))
            .style(Style::default().add_modifier(Modifier::BOLD))
            .wrap(Wrap { trim: true }),
        chunks[1],
    );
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
    let mut state = TableState::default().with_selected(Some(b.selected));
    let title = format!(" {} ", t(b.view.name(), app.lang));
    let title = if title.contains('?') {
        format!(" {} ", b.view.name())
    } else {
        title
    };
    f.render_stateful_widget(
        table(
            b.columns.clone(),
            rows,
            widths_for(b.view.name(), b.columns.len()),
            title,
        ),
        chunks[2],
        &mut state,
    );
}

fn draw_qari(f: &mut Frame, app: &App, area: Rect) {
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
    let mut state = TableState::default().with_selected(Some(app.qari.selected));
    f.render_stateful_widget(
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
        area,
        &mut state,
    );
}

fn draw_surah(f: &mut Frame, app: &App, area: Rect) {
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
    let mut state = TableState::default().with_selected(Some(app.surah.selected));
    f.render_stateful_widget(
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
        area,
        &mut state,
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

fn draw_player(f: &mut Frame, app: &App, area: Rect) {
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
    let mut state = TableState::default().with_selected(Some(app.player_sel));
    f.render_stateful_widget(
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
        cols[0],
        &mut state,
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

fn draw_catalog(f: &mut Frame, app: &App, area: Rect) {
    let rows: Vec<Row> = catalog_rows(app)
        .into_iter()
        .map(|r| Row::new(r.into_iter().map(Cell::from)))
        .collect();
    let types = CATALOG_TYPES
        .iter()
        .enumerate()
        .map(|(i, x)| {
            if i == app.catalog_type {
                format!("[{x}]")
            } else {
                x.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    let mut state = TableState::default().with_selected(Some(app.catalog_sel));
    f.render_stateful_widget(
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
            format!(" {} — {types}  ([ ] ganti) ", t("tab_catalog", app.lang)),
        ),
        area,
        &mut state,
    );
}

fn draw_text(f: &mut Frame, app: &App, area: Rect) {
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
}

fn draw_queue(f: &mut Frame, app: &App, area: Rect) {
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
    let mut state = TableState::default().with_selected(Some(q.selected));
    f.render_stateful_widget(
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
        chunks[1],
        &mut state,
    );
}

fn draw_settings(f: &mut Frame, app: &App, area: Rect) {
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
            _ => "Bahasa antarmuka: id / en",
        }
    };
    let rows: Vec<Row> = SETTING_KEYS
        .iter()
        .enumerate()
        .map(|(i, k)| Row::new(vec![k.to_string(), app.setting_value(i), desc(k).into()]))
        .collect();
    let mut state = TableState::default().with_selected(Some(app.settings_sel));
    f.render_stateful_widget(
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
        area,
        &mut state,
    );
}

fn draw_mini(f: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(ACCENT))
        .title(" ♪ ");
    let inner = block.inner(area);
    f.render_widget(block, area);
    let cur = app.player.as_ref().and_then(|c| c.current().cloned());
    let lines = match cur {
        None => vec![Line::from(Span::styled(
            t("mini_idle", app.lang),
            Style::default().fg(DIM),
        ))],
        Some(tr) => {
            let st = app.status.clone();
            let (state, pos, dur, vol) = st
                .map(|s| (s.state, s.position, s.duration, s.volume))
                .unwrap_or((PlayState::Stopped, None, None, 70));
            let pl = &app.player.as_ref().expect("player").playlist;
            let flags = format!(
                "{}{}",
                if pl.repeat_surah { " [ulang]" } else { "" },
                if pl.continuous { " [beruntun]" } else { "" }
            );
            let ar = catalog()
                .surah(tr.surah)
                .map(|s| rtl::shape_arabic(&s.name_arabic, app.rtl))
                .unwrap_or_default();
            vec![
                Line::from(vec![
                    Span::styled(
                        format!("{} ", state.label()),
                        Style::default().fg(GOLD).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(tr.label(), Style::default().add_modifier(Modifier::BOLD)),
                    Span::raw(format!("  {ar}")),
                ]),
                Line::from(vec![
                    Span::styled(progress_bar(pos, dur, 30), Style::default().fg(ACCENT)),
                    Span::raw(format!(
                        " {} / {}  vol {vol}  [{}/{}]{flags}",
                        fmt_time(pos),
                        fmt_time(dur),
                        pl.index + 1,
                        pl.tracks.len()
                    )),
                ]),
            ]
        }
    };
    f.render_widget(Paragraph::new(lines), inner);
}

fn draw_footer(f: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(area);
    let top = match &app.input {
        Some(inp) => Line::from(vec![
            Span::styled(format!(" {}: ", inp.prompt), Style::default().fg(GOLD)),
            Span::raw(format!("{}▏", inp.buffer)),
            Span::styled("  (Enter ok · Esc batal)", Style::default().fg(DIM)),
        ]),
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
                "  │ spasi jeda · n/b · ←/→ ±10s · +/- vol · s stop · r ulang · c beruntun · Tab · q keluar",
                Style::default().fg(DIM),
            ),
        ])),
        chunks[1],
    );
}
