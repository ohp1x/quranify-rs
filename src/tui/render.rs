//! Draw the active screen, player controls, and overlays into one frame.

use ratatui::layout::Rect;
use ratatui::Frame;

use super::app::{App, InputTarget, Overlay, Tab};
use super::layout::{self, display_width};
use super::screens;
use super::theme::{self, Tok};
use super::widgets::primitives::{fill, put};
use super::widgets::{chrome, player_bar, queue};

pub use screens::catalog::catalog_rows;

pub fn draw(f: &mut Frame, app: &mut App) {
    let area = f.area();
    app.size = (area.width, area.height);
    let mut hits = app.hits.next_frame();
    let buf = f.buffer_mut();
    fill(buf, area, theme::on(Tok::Text, Tok::Bg0));
    if layout::too_small(area.width, area.height) {
        let msg = layout::resize_message(app.lang);
        let w = display_width(&msg) as u16;
        let x = area.x + area.width.saturating_sub(w) / 2;
        put(
            buf,
            x,
            area.y + area.height / 2,
            &msg,
            theme::bold(Tok::Warn),
            area.width,
        );
        app.hits = hits;
        return;
    }
    let mut ch = layout::chrome(area.width, area.height);
    if player_bar::bar_state(app) == player_bar::BarState::Idle {
        ch.player_h = 1;
    }
    let top = Rect::new(area.x, area.y, area.width, ch.top_h);
    let body_h = ch.body_h(area.height);
    let body = Rect::new(area.x, top.bottom(), area.width, body_h);
    let player = Rect::new(area.x, body.bottom(), area.width, ch.player_h);
    let nav = Rect::new(area.x, player.bottom(), area.width, ch.nav_h);
    let hint = Rect::new(area.x, nav.bottom(), area.width, ch.hint_h);

    chrome::draw_top(buf, app, top, &mut hits);
    let mut home_cols = app.home_cols;
    match app.tab {
        Tab::Home => home_cols = screens::home::draw_home(buf, app, body, &mut hits),
        Tab::Reciter if app.browsing_mp3() => screens::mp3quran::draw_mp3(buf, app, body, &mut hits),
        Tab::Reciter => screens::reciters::draw_reciter(buf, app, body, &mut hits),
        Tab::Surah => screens::surahs::draw_surah(buf, app, body, &mut hits),
        Tab::Collections => screens::collections::draw_collections(buf, app, body, &mut hits),
        Tab::Library => screens::library::draw_library(buf, app, body, &mut hits),
        Tab::Settings => screens::settings::draw_settings(buf, app, body, &mut hits),
        Tab::NowPlaying | Tab::Reading => screens::reading::draw_reader(buf, app, body, &mut hits),
    }
    player_bar::draw(buf, app, player, &mut hits);
    if nav.height > 0 {
        chrome::draw_nav(buf, app, nav, &mut hits);
    }
    if hint.height > 0 {
        chrome::draw_hint(buf, app, hint, &mut hits);
    }
    match app.overlay {
        Overlay::Drawer => queue::draw_drawer_overlay(buf, app, area, body, &mut hits),
        Overlay::Palette => screens::overlays::draw_palette(buf, app, area, &mut hits),
        Overlay::Ambient => screens::ambient::draw_ambient(buf, app, area, &mut hits),
        Overlay::Help => screens::overlays::draw_help(buf, app, area, &mut hits),
        Overlay::ThemePicker => screens::theme_picker::draw_theme_picker(buf, app, area, &mut hits),
        Overlay::None => {}
    }
    if let Some(inp) = &app.input {
        // input line above the hints (or the last content row)
        let y = if hint.height > 0 {
            hint.y
        } else {
            body.bottom().saturating_sub(1)
        };
        let r = Rect::new(area.x, y, area.width, 1);
        fill(buf, r, theme::on(Tok::Text, Tok::Bg3));
        let label = match inp.target {
            InputTarget::Filter(_) | InputTarget::QariSearch => format!(" / {}", inp.buffer),
            _ => format!(" {}: {}", inp.prompt, inp.buffer),
        };
        let w = put(
            buf,
            r.x,
            y,
            &label,
            theme::bold(Tok::Gold),
            r.width.saturating_sub(2),
        );
        put(buf, r.x + w, y, "▏", theme::fg(Tok::Acc), 1);
    }
    app.home_cols = home_cols;
    app.hits = hits;
}
