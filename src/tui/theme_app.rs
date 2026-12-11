//! Glue between App and the theme system: Ctrl+T, the Settings › Theme picker (live
//! preview), palette commands, and saving to `settings.toml`.

use super::app::{App, Overlay};
use super::theme::{self, Theme};
use super::theme_file::{Catalog, Resolved, Source};

/// State of the open theme picker.
#[derive(Debug, Clone)]
pub struct ThemePick {
    pub sel: usize,
    /// Theme before the picker opened (Esc restores it).
    pub original: Theme,
}

impl App {
    /// Install the active theme (without saving).
    pub fn use_theme(&mut self, t: Theme) {
        self.theme_id = t.id.clone();
        theme::set_current(t);
    }

    /// Install the startup resolution result; show the first warning.
    pub fn apply_resolved(&mut self, r: Resolved) {
        self.theme_source = r.source;
        self.use_theme(r.theme);
        if let Some(w) = r.warnings.first() {
            let more = r.warnings.len() - 1;
            self.flash(if more > 0 {
                self.format_message(
                    "theme.more_warnings",
                    &[("warning", w), ("more", &more.to_string())],
                )
            } else {
                w.clone()
            });
        }
    }

    /// Save the theme choice to `settings.toml` (without reloading the screen).
    fn persist_theme(&mut self, id: &str) {
        self.settings.theme = id.to_string();
        // A manual choice wins: turn off "follow terminal" so startup does not override it.
        let auto_off = std::mem::replace(&mut self.settings.theme_auto, false);
        if let Err(e) = self.save_settings(&["theme", "theme_auto"]) {
            self.flash(self.format_message("theme.save_error", &[("error", &e.to_string())]));
            return;
        }
        let t = theme::current();
        let mut msg = self.format_message("theme.saved", &[("theme", &t.name), ("icon", t.kind.icon())]);
        match self.theme_source {
            Source::Flag => msg.push_str(self.translate("theme.flag_override")),
            Source::Env => msg.push_str(self.translate("theme.env_override")),
            _ => {}
        }
        if auto_off {
            msg.push_str(self.translate("theme.auto_disabled"));
        }
        self.flash(msg);
    }

    /// Ctrl+T: next (`step` = 1) or previous (−1) theme, saved immediately.
    pub fn cycle_theme(&mut self, step: i32) {
        let next = self.themes.step(&self.theme_id, step).clone();
        let id = next.id.clone();
        self.use_theme(next);
        self.persist_theme(&id);
    }

    /// Apply + save a theme by id (palette, double-click in the picker).
    pub fn choose_theme(&mut self, id: &str) -> bool {
        let Some(t) = self.themes.find(id).cloned() else {
            self.flash(self.format_message("theme.not_found", &[("id", id)]));
            return false;
        };
        let id = t.id.clone();
        self.use_theme(t);
        self.persist_theme(&id);
        true
    }

    pub fn open_theme_picker(&mut self) {
        let sel = self.themes.position(&self.theme_id).unwrap_or(0);
        self.theme_pick = Some(ThemePick {
            sel,
            original: theme::current().as_ref().clone(),
        });
        self.overlay = Overlay::ThemePicker;
    }

    /// Moving the picker selection = live preview (not saved yet).
    pub fn picker_move(&mut self, d: i32) {
        let n = self.themes.themes.len() as i32;
        let Some(p) = self.theme_pick.as_mut() else { return };
        p.sel = (p.sel as i32 + d).rem_euclid(n.max(1)) as usize;
        self.picker_preview();
    }

    pub fn picker_select(&mut self, i: usize) {
        if i >= self.themes.themes.len() {
            return;
        }
        if let Some(p) = self.theme_pick.as_mut() {
            p.sel = i;
        }
        self.picker_preview();
    }

    fn picker_preview(&mut self) {
        let Some(p) = &self.theme_pick else { return };
        if let Some(t) = self.themes.themes.get(p.sel).cloned() {
            self.use_theme(t);
        }
    }

    /// Enter: save the previewed theme.
    pub fn picker_confirm(&mut self) {
        let Some(p) = self.theme_pick.take() else { return };
        self.overlay = Overlay::None;
        if let Some(t) = self.themes.themes.get(p.sel).cloned() {
            let id = t.id.clone();
            self.use_theme(t);
            self.persist_theme(&id);
        }
    }

    /// Esc / click outside: restore the original theme.
    pub fn picker_cancel(&mut self) {
        let Some(p) = self.theme_pick.take() else {
            self.overlay = Overlay::None;
            return;
        };
        self.overlay = Overlay::None;
        self.use_theme(p.original);
    }

    /// Reload `themes/*.toml`.
    pub fn reload_themes(&mut self) {
        self.themes = Catalog::load(&self.themes_dir());
        let n = self.themes.themes.iter().filter(|t| t.is_custom()).count();
        if let Some(t) = self.themes.find(&self.theme_id).cloned() {
            self.use_theme(t);
        }
        let w = self.themes.warnings.len();
        self.flash(self.format_message(
            "theme.reloaded",
            &[("custom", &n.to_string()), ("warnings", &w.to_string())],
        ));
    }

    /// Custom theme folder (next to `settings.toml`).
    pub fn themes_dir(&self) -> std::path::PathBuf {
        self.library_path.with_file_name("themes")
    }
}
