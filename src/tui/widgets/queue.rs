use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::text::labels::t as translate;
use crate::tui::app::{App, Overlay, RepeatMode};
use crate::tui::layout::display_width;
use crate::tui::mouse::{Act, Ctrl, Hit, Hits, ListId};
use crate::tui::theme::{self, icon, Icon, Tok};

use super::primitives::{chip, fill, put, tint};

/// Queue panel (drawer / docked / Library › Queue).
pub(in crate::tui) fn draw_queue_panel(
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
    let title = format!("{}  {n}", translate("player.queue", lang));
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
            translate("player.repeat_continuous", lang),
            RepeatMode::Continuous,
            Act::ModeContinuous,
        ),
        (
            translate("player.repeat_one", lang),
            RepeatMode::RepeatOne,
            Act::ModeRepeatOne,
        ),
        (translate("common.off_title", lang), RepeatMode::Off, Act::ModeOff),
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
        &format!("{} {}", icon(Icon::Shuffle), translate("player.shuffle", lang)),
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
            translate("player.clear_upcoming", lang),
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
            translate("player.queue_empty", lang),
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

pub(in crate::tui) fn draw_drawer_overlay(
    buf: &mut Buffer,
    app: &App,
    full: Rect,
    body: Rect,
    hits: &mut Hits,
) {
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
