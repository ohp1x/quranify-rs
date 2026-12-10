//! Glue between App and the theme system: Ctrl+T, the Settings › Theme picker (live
//! preview), palette commands, and saving to `settings.json`.

use super::app::{App, Overlay};
use super::theme::{self, Theme};
use super::theme_file::{Catalog, Resolved, Source};
use crate::labels::Lang;

/// State of the open theme picker.
#[derive(Debug, Clone)]
pub struct ThemePick {
    pub sel: usize,
    /// Theme before the picker opened (Esc restores it).
    pub original: Theme,
}

impl App {
    fn id_lang(&self) -> bool {
        self.lang == Lang::Id
    }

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
                if self.id_lang() {
                    format!("{w} (+{more} peringatan · quranify themes)")
                } else {
                    format!("{w} (+{more} warnings · quranify themes)")
                }
            } else {
                w.clone()
            });
        }
    }

    /// Save the theme choice to `settings.json` (without reloading the screen).
    fn persist_theme(&mut self, id: &str) {
        self.settings.theme = id.to_string();
        // A manual choice wins: turn off "follow terminal" so startup does not override it.
        let auto_off = std::mem::replace(&mut self.settings.theme_auto, false);
        let path = self.library_path.with_file_name("settings.json");
        let id_lang = self.id_lang();
        if let Err(e) = self.settings.save_to(&path) {
            self.flash(if id_lang {
                format!("Gagal menyimpan tema: {e}")
            } else {
                format!("Failed to save the theme: {e}")
            });
            return;
        }
        let t = theme::current();
        let mut msg = format!(
            "{} {} {} · Ctrl+T {}",
            if id_lang { "Tema:" } else { "Theme:" },
            t.name,
            t.kind.icon(),
            if id_lang { "berikutnya" } else { "next" }
        );
        match self.theme_source {
            Source::Flag => msg.push_str(if id_lang {
                " · (--theme tetap menimpa saat start)"
            } else {
                " · (--theme still overrides at start)"
            }),
            Source::Env => msg.push_str(if id_lang {
                " · (QURANIFY_THEME tetap menimpa saat start)"
            } else {
                " · (QURANIFY_THEME still overrides at start)"
            }),
            _ => {}
        }
        if auto_off {
            msg.push_str(if id_lang {
                " · ikuti terang/gelap terminal dimatikan"
            } else {
                " · follow terminal light/dark turned off"
            });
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
            self.flash(if self.id_lang() {
                format!("Tema \"{id}\" tidak ditemukan")
            } else {
                format!("Theme \"{id}\" not found")
            });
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
        self.flash(if self.id_lang() {
            format!("Tema dimuat ulang: {n} kustom, {w} peringatan")
        } else {
            format!("Themes reloaded: {n} custom, {w} warnings")
        });
    }

    /// Custom theme folder (next to `settings.json`).
    pub fn themes_dir(&self) -> std::path::PathBuf {
        self.library_path.with_file_name("themes")
    }
}
