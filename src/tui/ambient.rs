use std::path::Path;

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::Modifier;

use super::app::{App, Input, InputTarget, Overlay};
use super::mouse::{Ctrl, Hit, Hits};
use super::theme::{self, Tok};
use super::ui::{fill, put, tr};
use crate::labels::Lang;
use crate::player::ambient::{Preset, Source, DEFAULT_VOLUME};

const FILE_INDEX: usize = Preset::ALL.len() + 1;

impl App {
    pub(super) fn ambient_title(&self) -> &'static str {
        tr(self.lang, "Suara latar", "Background sounds")
    }

    pub(super) fn ambient_source(&self) -> Option<&Source> {
        self.player.as_ref().and_then(|c| c.engine.ambient_source())
    }

    pub(super) fn ambient_volume(&self) -> u8 {
        self.player
            .as_ref()
            .map_or(DEFAULT_VOLUME, |c| c.engine.ambient_volume())
    }

    fn active_ambient_index(&self) -> usize {
        match self.ambient_source() {
            None => 0,
            Some(Source::Preset(preset)) => {
                Preset::ALL.iter().position(|p| p == preset).unwrap_or_default() + 1
            }
            Some(Source::File(_)) => FILE_INDEX,
        }
    }

    pub(super) fn open_ambient(&mut self) {
        self.ambient_sel = self.active_ambient_index();
        self.overlay = Overlay::Ambient;
    }

    pub(super) fn ambient_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc | KeyCode::Char('B') => self.overlay = Overlay::None,
            KeyCode::Up | KeyCode::Char('k') => self.ambient_sel = self.ambient_sel.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => self.ambient_sel = (self.ambient_sel + 1).min(FILE_INDEX),
            KeyCode::Home => self.ambient_sel = 0,
            KeyCode::End => self.ambient_sel = FILE_INDEX,
            KeyCode::Enter => self.pick_ambient(self.ambient_sel),
            KeyCode::Left | KeyCode::Char('-') => self.adjust_ambient_volume(-5),
            KeyCode::Right | KeyCode::Char('+' | '=') => self.adjust_ambient_volume(5),
            _ => {}
        }
    }

    pub(super) fn adjust_ambient_volume(&mut self, delta: i32) {
        let volume = i32::from(self.ambient_volume()) + delta;
        let engine = &mut self.controller().engine;
        engine.set_ambient_volume(volume);
        if let Some(error) = engine.take_ambient_error() {
            self.flash(format!("{} — {error}", self.ambient_title()));
        }
    }

    pub(super) fn pick_ambient(&mut self, index: usize) {
        self.ambient_sel = index;
        match index {
            0 => self.apply_ambient(None),
            FILE_INDEX => {
                let buffer = match self.ambient_source() {
                    Some(Source::File(path)) => path.to_string_lossy().into_owned(),
                    _ => String::new(),
                };
                self.input = Some(Input {
                    target: InputTarget::AmbientFile,
                    buffer,
                    prompt: tr(self.lang, "Jalur berkas audio", "Audio file path").into(),
                });
            }
            _ => {
                if let Some(preset) = Preset::ALL.get(index - 1) {
                    self.apply_ambient(Some(Source::Preset(*preset)));
                }
            }
        }
    }

    pub(super) fn ambient_file(&mut self, path: &str) {
        let path = path.trim();
        if path.is_empty() {
            return;
        }
        match Source::local(Path::new(path)) {
            Ok(source) => self.apply_ambient(Some(source)),
            Err(error) => self.flash(format!("{error:#}")),
        }
    }

    fn apply_ambient(&mut self, source: Option<Source>) {
        let engine = &mut self.controller().engine;
        let error = engine
            .set_ambient(source)
            .err()
            .map(|error| format!("{error:#}"))
            .or_else(|| engine.take_ambient_error());
        if let Some(error) = error {
            self.overlay = Overlay::None;
            self.flash(format!("{} — {error}", self.ambient_title()));
        }
    }
}

pub(super) fn draw(buf: &mut Buffer, app: &App, full: Rect, hits: &mut Hits) {
    let r = super::ui2::overlay_box(buf, full, 46, 11, full.height.saturating_sub(11) / 2, hits);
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
            0 => tr(app.lang, "Mati", "Off").into(),
            FILE_INDEX => match app.ambient_source() {
                Some(source @ Source::File(_)) => source.label(app.lang == Lang::Id),
                _ => tr(app.lang, "Pilih berkas lokal…", "Choose local file…").into(),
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

    let volume = format!(
        "{} {}%",
        tr(app.lang, "Volume latar", "Background volume"),
        app.ambient_volume()
    );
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
    put(
        buf,
        x,
        r.bottom() - 1,
        tr(
            app.lang,
            "↑↓ Pilih   Enter Terapkan   Esc Tutup",
            "↑↓ Select   Enter Apply   Esc Close",
        ),
        dim,
        width,
    );
}
