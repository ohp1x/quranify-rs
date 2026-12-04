//! Perekat App ↔ sistem tema: Ctrl+T, pemilih Setelan › Tema (pratinjau
//! langsung), perintah palet, dan penyimpanan ke `settings.json`.

use super::app::{App, Overlay};
use super::theme::{self, Theme};
use super::theme_file::{Catalog, Resolved, Source};
use crate::labels::Lang;

/// Keadaan pemilih tema yang sedang terbuka.
#[derive(Debug, Clone)]
pub struct ThemePick {
    pub sel: usize,
    /// Tema sebelum pemilih dibuka (Esc mengembalikannya).
    pub original: Theme,
}

impl App {
    fn id_lang(&self) -> bool {
        self.lang == Lang::Id
    }

    /// Pasang tema aktif (tanpa menyimpan).
    pub fn use_theme(&mut self, t: Theme) {
        self.theme_id = t.id.clone();
        theme::set_current(t);
    }

    /// Pasang hasil resolusi saat start; tampilkan peringatan pertama.
    pub fn apply_resolved(&mut self, r: Resolved) {
        self.theme_source = r.source;
        self.use_theme(r.theme);
        if let Some(w) = r.warnings.first() {
            let more = r.warnings.len() - 1;
            self.flash(if more > 0 {
                format!("{w} (+{more} peringatan · quranify themes)")
            } else {
                w.clone()
            });
        }
    }

    /// Simpan pilihan tema ke `settings.json` (tanpa memuat ulang layar).
    fn persist_theme(&mut self, id: &str) {
        self.settings.theme = id.to_string();
        // Pilihan manual menang: matikan "ikuti terminal" agar tidak ditimpa saat start.
        let auto_off = std::mem::replace(&mut self.settings.theme_auto, false);
        let path = self.library_path.with_file_name("settings.json");
        let id_lang = self.id_lang();
        if let Err(e) = self.settings.save_to(&path) {
            self.flash(format!("Gagal menyimpan tema: {e}"));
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

    /// Ctrl+T: tema berikutnya (`step` = 1) atau sebelumnya (−1), langsung disimpan.
    pub fn cycle_theme(&mut self, step: i32) {
        let next = self.themes.step(&self.theme_id, step).clone();
        let id = next.id.clone();
        self.use_theme(next);
        self.persist_theme(&id);
    }

    /// Pakai + simpan tema menurut id (palet, klik dua kali di pemilih).
    pub fn choose_theme(&mut self, id: &str) -> bool {
        let Some(t) = self.themes.find(id).cloned() else {
            self.flash(format!("Tema \"{id}\" tidak ditemukan"));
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

    /// Pindah pilihan di pemilih = pratinjau langsung (belum disimpan).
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

    /// Enter: simpan tema yang dipratinjau.
    pub fn picker_confirm(&mut self) {
        let Some(p) = self.theme_pick.take() else { return };
        self.overlay = Overlay::None;
        if let Some(t) = self.themes.themes.get(p.sel).cloned() {
            let id = t.id.clone();
            self.use_theme(t);
            self.persist_theme(&id);
        }
    }

    /// Esc / klik di luar: kembalikan tema semula.
    pub fn picker_cancel(&mut self) {
        let Some(p) = self.theme_pick.take() else {
            self.overlay = Overlay::None;
            return;
        };
        self.overlay = Overlay::None;
        self.use_theme(p.original);
    }

    /// Baca ulang `themes/*.toml`.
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

    /// Folder tema kustom (bersebelahan dengan `settings.json`).
    pub fn themes_dir(&self) -> std::path::PathBuf {
        self.library_path.with_file_name("themes")
    }
}
