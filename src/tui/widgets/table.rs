//! Borderless tables with column sizing, selection, and mouse hit regions.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use crate::tui::layout::{fit_columns, pad_left, pad_to, truncate_ellipsis, Col};
use crate::tui::mouse::{Hit, Hits, ListId};
use crate::tui::qf::Browse;
use crate::tui::theme::{self, icon, Icon, Tok};

use super::primitives::{put, tint};

/// One table cell.
pub(in crate::tui) struct TCell {
    pub text: String,
    pub style: Style,
}

pub(in crate::tui) fn tc(text: impl Into<String>, style: Style) -> TCell {
    TCell {
        text: text.into(),
        style,
    }
}

pub(in crate::tui) struct TRow {
    pub cells: Vec<TCell>,
    pub section: bool,
    /// Marker in the left column (e.g. ♪ now playing).
    pub mark: Option<(String, Style)>,
}

/// Borderless table: columns fit to width, the selected row is highlighted, hits are recorded.
#[allow(clippy::too_many_arguments)]
pub(in crate::tui) fn draw_table(
    buf: &mut Buffer,
    area: Rect,
    header: Option<Vec<String>>,
    cols: &[Col],
    rows: &[TRow],
    selected: usize,
    focused: bool,
    list: ListId,
    hits: &mut Hits,
) {
    if area.height == 0 || area.width < 4 {
        return;
    }
    let inner_x = area.x + 1;
    let inner_w = area.width.saturating_sub(2);
    let widths = fit_columns(cols, inner_w, 2);
    let mut y = area.y;
    let header_rows = u16::from(header.is_some());
    if let Some(h) = header {
        let mut x = inner_x;
        for (i, w) in widths.iter().enumerate() {
            if *w == 0 {
                continue;
            }
            let label = h.get(i).cloned().unwrap_or_default();
            let text = if cols[i].right {
                pad_left(&label, *w as usize)
            } else {
                pad_to(&label, *w as usize)
            };
            put(buf, x, y, &text, theme::fg(Tok::Dim), *w);
            x += w + 2;
        }
        y += 1;
    }
    let visible = area.bottom().saturating_sub(y) as usize;
    let offset = hits.view_offset(list, selected, rows.len(), visible);
    let skip: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.section)
        .map(|(i, _)| i)
        .collect();
    hits.push(
        area,
        Hit::Table {
            list,
            offset,
            header_rows,
            border: false,
            row_h: 1,
            rows: rows.len(),
            skip,
        },
    );
    for (i, row) in rows.iter().enumerate().skip(offset).take(visible) {
        let line = Rect::new(area.x, y, area.width, 1);
        if row.section {
            let title = row.cells.first().map(|c| c.text.as_str()).unwrap_or("");
            let title = title.trim_matches(|c| c == '─' || c == ' ');
            put(buf, inner_x, y, title, theme::bold(Tok::Gold), inner_w);
            y += 1;
            continue;
        }
        let sel = i == selected;
        if sel {
            tint(
                buf,
                line,
                if focused {
                    theme::selected()
                } else {
                    theme::bg(Tok::Bg3)
                },
            );
            let mark = if focused { Tok::BorderFocus } else { Tok::Acc };
            put(buf, area.x, y, icon(Icon::Bar), theme::fg(mark), 1);
        }
        if let Some((m, st)) = &row.mark {
            put(buf, area.x, y, m, *st, 1);
        }
        let mut x = inner_x;
        for (ci, w) in widths.iter().enumerate() {
            if *w == 0 {
                continue;
            }
            if let Some(c) = row.cells.get(ci) {
                let text = if cols[ci].right {
                    pad_left(&c.text, *w as usize)
                } else {
                    truncate_ellipsis(&c.text, *w as usize)
                };
                let mut st = c.style;
                if sel {
                    st = st.add_modifier(Modifier::BOLD);
                }
                put(buf, x, y, &text, st, *w);
            }
            x += w + 2;
        }
        y += 1;
    }
    if rows.is_empty() && area.height > header_rows {
        put(buf, inner_x, y, "—", theme::fg(Tok::Dim), inner_w);
    }
}

/// Browse row → TRow (columns in `order`).
pub(in crate::tui) fn browse_rows(b: &Browse, order: &[usize], styles: &[Tok]) -> Vec<TRow> {
    b.rows
        .iter()
        .map(|r| TRow {
            cells: order
                .iter()
                .enumerate()
                .map(|(k, &i)| {
                    tc(
                        r.cells.get(i).cloned().unwrap_or_default(),
                        theme::fg(*styles.get(k).unwrap_or(&Tok::Text)),
                    )
                })
                .collect(),
            section: r.section,
            mark: None,
        })
        .collect()
}
