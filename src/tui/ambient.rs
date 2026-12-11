//! Background sound state and controls.

use std::path::Path;

use ratatui::crossterm::event::KeyCode;

use super::app::{App, Input, InputTarget, Overlay};
use crate::player::ambient::{Preset, Source, DEFAULT_VOLUME};
use crate::text::labels::t;

pub(super) const FILE_INDEX: usize = Preset::ALL.len() + 1;

impl App {
    pub(super) fn ambient_title(&self) -> &'static str {
        t("ambient.title", self.lang)
    }

    pub(super) fn ambient_source(&self) -> Option<&Source> {
        self.player.as_ref().and_then(|c| c.engine.ambient_source())
    }

    pub(super) fn ambient_volume(&self) -> u8 {
        self.player
            .as_ref()
            .map_or(DEFAULT_VOLUME, |c| c.engine.ambient_volume())
    }

    pub(super) fn active_ambient_index(&self) -> usize {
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
                    prompt: t("ambient.file_path", self.lang).into(),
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
