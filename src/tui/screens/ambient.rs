//! Draw the background sound chooser.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;

use crate::player::ambient::{Preset, Source};
use crate::text::labels::{t, Lang};
use crate::tui::ambient::FILE_INDEX;
use crate::tui::app::App;
use crate::tui::mouse::{Ctrl, Hit, Hits};
use crate::tui::theme::{self, Tok};
use crate::tui::widgets::primitives::{fill, overlay_box, put};

pub(in crate::tui) fn draw_ambient(buf: &mut Buffer, app: &App, full: Rect, hits: &mut Hits) {
    let r = overlay_box(buf, full, 46, 11, full.height.saturating_sub(11) / 2, hits);
    if r.height < 4 || r.width < 8 {
        return;
    }
    let x = r.x + 2;
    let width = r.width - 4;
    let title = theme::on(Tok::Gold, Tok::Bg2).add_modifier(Modifier::BOLD);
    let dim = theme::on(Tok::Dim, Tok::Bg2);
    put(buf, x, r.y + 1, app.ambient_title(), title, width);
    let active = app.active_ambient_index();
    let rows = usize::from(r.height - 4).min(FILE_INDEX + 1);
    let offset = app.ambient_sel.saturating_sub(rows.saturating_sub(1));
    for (row, index) in (offset..=FILE_INDEX).take(rows).enumerate() {
        let y = r.y + 2 + row as u16;
        let label = match index {
            0 => t("common.off_title", app.lang).into(),
            FILE_INDEX => match app.ambient_source() {
                Some(source @ Source::File(_)) => source.label(app.lang == Lang::Id),
                _ => t("ambient.choose_file", app.lang).into(),
            },
            _ => Preset::ALL[index - 1].label(app.lang == Lang::Id).into(),
        };
        let line = Rect::new(x, y, width, 1);
        let style = if app.ambient_sel == index {
            theme::selected()
        } else {
            theme::on(Tok::Text, Tok::Bg2)
        };
        let marker = if active == index { "*" } else { " " };
        fill(buf, line, style);
        put(buf, x, y, &format!("{marker}  {label}"), style, width);
        hits.push(line, Hit::Ctrl(Ctrl::AmbientPick(index)));
    }

    let volume = format!("{} {}%", t("ambient.volume", app.lang), app.ambient_volume());
    let y = r.bottom() - 2;
    if width >= 7 {
        put(buf, x, y, "[-]", theme::chip(), 3);
        put(buf, x + 4, y, &volume, dim, width - 7);
        put(buf, r.right() - 5, y, "[+]", theme::chip(), 3);
        hits.push(Rect::new(x, y, 3, 1), Hit::Ctrl(Ctrl::AmbientVolume(-5)));
        hits.push(
            Rect::new(r.right() - 5, y, 3, 1),
            Hit::Ctrl(Ctrl::AmbientVolume(5)),
        );
    }
    put(buf, x, r.bottom() - 1, t("ambient.footer", app.lang), dim, width);
}
