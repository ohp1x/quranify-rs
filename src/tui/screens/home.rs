use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;

use super::reciters::initials;
use crate::text::labels::t as translate;
use crate::tui::app::{App, BrowseId};
use crate::tui::input::home_groups;
use crate::tui::layout::display_width;
use crate::tui::mouse::{Act, Hit, Hits, ListId, Span};
use crate::tui::qf::{Row, RowAction};
use crate::tui::theme::{self, icon, Icon, Tok};
use crate::tui::widgets::primitives::{fill, put};

struct HomeEl {
    y: u16,
    h: u16,
    kind: HomeKind,
}

enum HomeKind {
    Hero,
    Resume,
    Title(usize, String, bool),
    Card(usize, u16, u16),
}

pub(in crate::tui) fn draw_home(buf: &mut Buffer, app: &App, area: Rect, hits: &mut Hits) -> usize {
    let b = app.b(BrowseId::Home);
    let pad = if area.width >= 80 { 2 } else { 1 };
    let inner = Rect::new(
        area.x + pad,
        area.y,
        area.width.saturating_sub(pad * 2),
        area.height,
    );
    let gap = 2u16;
    let min_card = 24u16;
    let compact = inner.width < 52 || area.height < 14;
    let cols = if compact {
        1
    } else {
        (((inner.width + gap) / (min_card + gap)).max(1) as usize).min(6)
    };
    let cw = if compact {
        inner.width
    } else {
        (inner.width - gap * (cols as u16 - 1)) / cols as u16
    };
    let card_h: u16 = if compact { 1 } else { 3 };
    let row_gap: u16 = u16::from(!compact);
    let hero_h = if area.height >= 14 { 4 } else { 2 };
    let mut els = vec![HomeEl {
        y: 0,
        h: hero_h,
        kind: HomeKind::Hero,
    }];
    let mut y = hero_h + 1;
    if !app.library.recent.is_empty() {
        els.push(HomeEl {
            y,
            h: 1,
            kind: HomeKind::Resume,
        });
        y += 2;
    }
    let groups = home_groups(&b.rows);
    let headings = b.rows.iter().filter(|r| r.section);
    for (gi, ((s, e), heading)) in groups.iter().zip(headings).enumerate() {
        let title = heading.cells[0].trim_matches(|c| c == '─' || c == ' ');
        let see_all = matches!(heading.action, RowAction::Goto(_));
        els.push(HomeEl {
            y,
            h: 1,
            kind: HomeKind::Title(gi, title.into(), see_all),
        });
        y += 1 + u16::from(!compact);
        for (k, idx) in (*s..*e).enumerate() {
            let col = (k % cols) as u16;
            let row = (k / cols) as u16;
            els.push(HomeEl {
                y: y + row * (card_h + row_gap),
                h: card_h,
                kind: HomeKind::Card(idx, inner.x + col * (cw + gap), cw),
            });
        }
        let nrows = (e - s).div_ceil(cols) as u16;
        y += nrows * (card_h + row_gap) + 1;
    }
    // The Home page viewport: stored per list (the wheel scrolls it, the selection
    // stays); only shifted as needed when the selection/size changes.
    let total = y as usize;
    let sel = b.selected;
    let span = els
        .iter()
        .find(|e| matches!(e.kind, HomeKind::Card(i, _, _) if i == sel))
        .map(|se| Span {
            top: se.y as usize,
            bottom: ((se.y + se.h + 1) as usize).min(total),
            head: els
                .iter()
                .filter(|e| matches!(e.kind, HomeKind::Title(..)) && e.y <= se.y)
                .map(|e| e.y as usize)
                .max()
                // first section: include the hero at the top of the page when it fits
                .map(|t| {
                    if els
                        .iter()
                        .any(|e| matches!(e.kind, HomeKind::Title(..)) && (e.y as usize) < t)
                    {
                        t
                    } else {
                        0
                    }
                }),
        });
    let offset = hits.view_offset_span(ListId::Home, sel, span, total, area.height as usize) as u16;
    hits.push(area, Hit::Area(ListId::Home));
    // Draw the whole page into a scratch buffer, then copy the visible window,
    // so cards at the edges are clipped cleanly (not dropped) when scrolling by row.
    let page = Rect::new(area.x, 0, area.width, (total as u16).max(area.height));
    let mut pbuf = Buffer::empty(page);
    fill(&mut pbuf, page, theme::on(Tok::Text, Tok::Bg0));
    let mut phits = Hits::new();
    for el in &els {
        let vy = el.y;
        match &el.kind {
            HomeKind::Hero => draw_hero(
                &mut pbuf,
                app,
                Rect::new(inner.x, vy, inner.width, el.h),
                &mut phits,
            ),
            HomeKind::Resume => {
                if let Some(recent) = app.library.recent.first() {
                    let name = format!(
                        "{}  c   {}",
                        translate("library.continue", app.lang),
                        recent.title
                    );
                    let w = put(&mut pbuf, inner.x, vy, &name, theme::fg(Tok::Acc), inner.width);
                    phits.push(Rect::new(inner.x, vy, w, 1), Hit::Action(Act::Continue));
                }
            }
            HomeKind::Title(gi, title, see_all) => {
                put(&mut pbuf, inner.x, vy, title, theme::bold(Tok::Text), inner.width);
                if *see_all {
                    let label = format!("{} {}", translate("nav.see_all", app.lang), icon(Icon::More));
                    let w = display_width(&label) as u16;
                    let x = inner.right().saturating_sub(w);
                    put(&mut pbuf, x, vy, &label, theme::fg(Tok::Acc), w);
                    phits.push(Rect::new(x, vy, w, 1), Hit::Action(Act::SeeAll(*gi)));
                }
            }
            HomeKind::Card(idx, x, w) => {
                let rect = Rect::new(*x, vy, *w, el.h);
                draw_card(&mut pbuf, app, &b.rows[*idx], *idx, *idx == sel, rect, compact);
                phits.push(
                    rect,
                    Hit::Row {
                        list: ListId::Home,
                        index: *idx,
                    },
                );
            }
        }
    }
    for dy in 0..area.height {
        let py = offset + dy;
        if py >= page.height {
            break;
        }
        for x in area.x..area.right() {
            buf[(x, area.y + dy)] = pbuf[(x, py)].clone();
        }
    }
    // click regions: shift onto the screen and clip to the visible window
    for r in phits.regions {
        let top = r.rect.y.max(offset);
        let bottom = r.rect.bottom().min(offset + area.height);
        if top < bottom {
            let rect = Rect::new(r.rect.x, area.y + (top - offset), r.rect.width, bottom - top);
            hits.push(rect, r.hit);
        }
    }
    cols
}

fn card_icon(app: &App, a: &RowAction, idx: usize) -> (String, Tok) {
    let cat = app.catalog();
    match a {
        RowAction::OpenReciter(id) | RowAction::PlayReciterSurah(id, _) => match cat.reciter(*id) {
            Some(r) => (initials(&r.name), theme::hue(*id as u64)),
            None => (icon(Icon::Dot).into(), Tok::Acc),
        },
        RowAction::OpenMp3Reciter(id) => app
            .mp3
            .as_ref()
            .and_then(|catalog| catalog.reciters.iter().find(|reciter| reciter.id == *id))
            .map(|reciter| (initials(&reciter.name), theme::hue(*id as u64)))
            .unwrap_or_else(|| (icon(Icon::Dot).into(), Tok::Acc)),
        RowAction::OpenSurah(number) => (number.to_string(), Tok::Gold),
        RowAction::OpenCollection(_) | RowAction::PlayCollection(..) => {
            (icon(Icon::Note).into(), theme::hue(idx as u64 + 1))
        }
        RowAction::OpenGroup(_) => (icon(Icon::Star).into(), Tok::Gold),
        RowAction::PlayStory(_) => (icon(Icon::Moon).into(), Tok::Prem),
        RowAction::Goto(_) => (icon(Icon::More).into(), Tok::Acc),
        _ => (icon(Icon::Dot).into(), Tok::Dim),
    }
}

fn draw_card(buf: &mut Buffer, app: &App, row: &Row, idx: usize, sel: bool, r: Rect, compact: bool) {
    let bg = if sel { Tok::Sel } else { Tok::Bg2 };
    let base = if sel {
        theme::selected()
    } else {
        theme::on(Tok::Text, Tok::Bg2)
    };
    fill(buf, r, base);
    if sel {
        for y in r.top()..r.bottom() {
            put(buf, r.x, y, icon(Icon::Bar), theme::on(Tok::Acc, bg), 1);
        }
    }
    let (ic, hue) = card_icon(app, &row.action, idx);
    let name = row.cells.first().cloned().unwrap_or_default();
    let sub = row.cells.get(1).cloned().unwrap_or_default();
    let meta = row.cells.get(2).cloned().unwrap_or_default();
    let playing = match (&row.action, app.current_track()) {
        (RowAction::OpenReciter(id) | RowAction::OpenMp3Reciter(id), Some(track)) => track.reciter_id == *id,
        _ => false,
    };
    let name_st = theme::on(Tok::Text, bg).add_modifier(Modifier::BOLD);
    let icw = display_width(&ic).max(1) as u16;
    if compact {
        put(
            buf,
            r.x + 2,
            r.y,
            &ic,
            theme::on(hue, bg).add_modifier(Modifier::BOLD),
            icw,
        );
        let nx = r.x + 3 + icw;
        let nw = put(buf, nx, r.y, &name, name_st, r.width.saturating_sub(icw + 4));
        let rest = r.right().saturating_sub(nx + nw + 2);
        if rest > 6 {
            put(buf, nx + nw + 2, r.y, &sub, theme::on(Tok::Dim, bg), rest);
        }
        return;
    }
    put(
        buf,
        r.x + 2,
        r.y,
        &ic,
        theme::on(hue, bg).add_modifier(Modifier::BOLD),
        icw,
    );
    let tx = r.x + 3 + icw;
    let tw = r.right().saturating_sub(tx + 1);
    put(buf, tx, r.y, &name, name_st, tw);
    if playing {
        put(
            buf,
            r.right().saturating_sub(2),
            r.y,
            icon(Icon::Note),
            theme::on(Tok::Gold, bg),
            1,
        );
    }
    let sub_tok = if sub.contains("premium") || sub.contains("login") {
        Tok::Prem
    } else {
        Tok::Text2
    };
    put(buf, tx, r.y + 1, &sub, theme::on(sub_tok, bg), tw);
    put(buf, tx, r.y + 2, &meta, theme::on(Tok::Dim, bg), tw);
}

fn draw_hero(buf: &mut Buffer, app: &App, r: Rect, hits: &mut Hits) {
    let lang = app.lang;
    let Some(surah) = app.catalog().surah(app.sur_selected()) else {
        return;
    };
    let width = (r.width - 1) / 2;
    let reading = Rect::new(r.x, r.y, width, r.height);
    let listening = Rect::new(reading.right() + 1, r.y, r.width - width - 1, r.height);
    for (rect, title, subtitle, shortcut, accent, bg, action) in [
        (
            reading,
            translate("nav.read", lang),
            surah.transliteration.as_str(),
            "t",
            Tok::Gold,
            Tok::GoldSoft,
            Act::ReadSurah,
        ),
        (
            listening,
            translate("reading.listen", lang),
            translate("reading.choose_reciter", lang),
            "d",
            Tok::Acc,
            Tok::AccSoft,
            Act::ListenSurah,
        ),
    ] {
        fill(buf, rect, theme::bg(bg));
        let inset = if rect.width >= 24 { 2 } else { 1 };
        let x = rect.x + inset;
        let w = rect.width - 2 * inset;
        let y = rect.y + u16::from(rect.height >= 4);
        put(
            buf,
            x,
            y,
            title,
            theme::on(accent, bg).add_modifier(Modifier::BOLD),
            w - 4,
        );
        put(
            buf,
            rect.right() - inset - 3,
            y,
            &format!("[{shortcut}]"),
            theme::on(accent, bg),
            3,
        );
        put(buf, x, y + 1, subtitle, theme::on(Tok::Text, bg), w);
        hits.push(rect, Hit::Action(action));
    }
}
