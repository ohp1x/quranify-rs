//! Keys and mouse → app actions.

use std::time::{Duration, Instant};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};

use super::app::*;
use super::mouse::{Act, Ctrl, HitKind, ListId, DOUBLE_CLICK_MS, WHEEL_ROWS};
use super::palette::{self, PalKind};
use super::qf::{RowAction, View};
use crate::labels::{t, Lang};
use crate::names::parse_surah_spec;
use crate::player::engine::PlayState;
use crate::quranify::catalog;

fn key(c: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)
}

/// Card groups on Home: row index ranges between section headings.
pub fn home_groups(rows: &[super::qf::Row]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for (i, r) in rows.iter().enumerate() {
        if r.section {
            if let Some(s) = start.take() {
                out.push((s, i));
            }
        } else if start.is_none() {
            start = Some(i);
        }
    }
    if let Some(s) = start {
        out.push((s, rows.len()));
    }
    out
}

impl App {
    pub fn mouse_enabled(&self) -> bool {
        self.mouse
    }

    // ---------- keys ----------

    pub fn on_key(&mut self, k: KeyEvent) {
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && matches!(k.code, KeyCode::Char('c') | KeyCode::Char('q')) {
            self.quit = true;
            return;
        }
        if ctrl && matches!(k.code, KeyCode::Char('p') | KeyCode::Char('k')) {
            self.open_palette("");
            return;
        }
        // Ctrl+T: next theme (caught before a plain `t`), Ctrl+Shift+T previous.
        if ctrl && matches!(k.code, KeyCode::Char('t') | KeyCode::Char('T')) {
            let back = k.modifiers.contains(KeyModifiers::SHIFT) || k.code == KeyCode::Char('T');
            let step = if back { -1 } else { 1 };
            if self.overlay == Overlay::ThemePicker {
                self.picker_move(step);
            } else {
                self.cycle_theme(step);
            }
            return;
        }
        // Terminal media keys (kitty protocol: Ghostty, kitty, WezTerm, foot).
        if let KeyCode::Media(m) = k.code {
            if let Some(cmd) = crate::media::from_media_key(m) {
                self.media_cmd(cmd);
            }
            return;
        }
        if let Some(inp) = self.input.take() {
            self.input_key(inp, k);
            return;
        }
        match self.overlay {
            Overlay::Palette => return self.palette_key(k),
            Overlay::Ambient => return self.ambient_key(k.code),
            Overlay::ThemePicker => {
                match k.code {
                    KeyCode::Esc | KeyCode::Char('q') => self.picker_cancel(),
                    KeyCode::Enter => self.picker_confirm(),
                    KeyCode::Up | KeyCode::Char('k') | KeyCode::BackTab => self.picker_move(-1),
                    KeyCode::Down | KeyCode::Char('j') | KeyCode::Tab => self.picker_move(1),
                    KeyCode::Home => self.picker_select(0),
                    KeyCode::End => {
                        let n = self.themes.themes.len();
                        self.picker_select(n.saturating_sub(1))
                    }
                    _ => {}
                }
                return;
            }
            Overlay::Help => {
                match k.code {
                    KeyCode::Down | KeyCode::Char('j') => {
                        self.help_scroll = self.help_scroll.saturating_add(1)
                    }
                    KeyCode::Up | KeyCode::Char('k') => self.help_scroll = self.help_scroll.saturating_sub(1),
                    KeyCode::PageDown => self.help_scroll = self.help_scroll.saturating_add(10),
                    KeyCode::PageUp => self.help_scroll = self.help_scroll.saturating_sub(10),
                    _ => self.overlay = Overlay::None,
                }
                return;
            }
            Overlay::Drawer => {
                if self.drawer_key(k) {
                    return;
                }
            }
            Overlay::None => {}
        }
        // global
        match k.code {
            KeyCode::Char('Q') => {
                self.quit = true;
                return;
            }
            KeyCode::Char('?') => {
                self.overlay = Overlay::Help;
                self.help_scroll = 0;
                return;
            }
            KeyCode::Char('q') => {
                self.overlay = if self.overlay == Overlay::Drawer {
                    Overlay::None
                } else {
                    Overlay::Drawer
                };
                self.play_sel = self.player.as_ref().map(|c| c.playlist.index).unwrap_or(0);
                return;
            }
            KeyCode::Char('n') => {
                if self.tab == Tab::NowPlaying {
                    self.close_now_playing();
                } else {
                    self.set_tab(Tab::NowPlaying);
                }
                return;
            }
            KeyCode::Char('B') => {
                self.player_cmd(Ctrl::Ambient);
                return;
            }
            KeyCode::Char('L') => {
                self.toggle_lang();
                return;
            }
            KeyCode::Char(c @ '1'..='6') if self.input.is_none() => {
                self.overlay = Overlay::None;
                self.set_tab(Tab::SECTIONS[(c as u8 - b'1') as usize]);
                return;
            }
            KeyCode::F(n) if (1..=6).contains(&n) => {
                self.overlay = Overlay::None;
                self.set_tab(Tab::SECTIONS[n as usize - 1]);
                return;
            }
            KeyCode::Tab | KeyCode::BackTab => {
                if self.has_panes() {
                    let f = if self.cur_focus() == Focus::List {
                        Focus::Detail
                    } else {
                        Focus::List
                    };
                    self.set_focus(f);
                } else if !self.tab.is_reader() {
                    let i = self.tab.index();
                    let n = Tab::SECTIONS.len();
                    let j = if k.code == KeyCode::Tab {
                        (i + 1) % n
                    } else {
                        (i + n - 1) % n
                    };
                    self.set_tab(Tab::SECTIONS[j]);
                }
                return;
            }
            _ => {}
        }
        if self.tab_key(k) {
            self.sync_details();
            return;
        }
        self.player_key(k);
    }

    /// Sections with two panes (list + detail).
    pub fn has_panes(&self) -> bool {
        match self.tab {
            Tab::Reciter | Tab::Surah => true,
            Tab::Collections => matches!(self.coll_sub, COLL_COLLECTIONS | COLL_GROUPS | COLL_MP3),
            _ => false,
        }
    }

    pub fn open_palette(&mut self, q: &str) {
        self.overlay = Overlay::Palette;
        self.palette.query = q.into();
        self.palette.selected = 0;
    }

    fn input_key(&mut self, mut inp: Input, k: KeyEvent) {
        match k.code {
            KeyCode::Esc => {
                if let InputTarget::Filter(id) = inp.target {
                    self.b_mut(id).query.clear();
                    self.rebuild(id);
                    self.b_mut(id).select_first_actionable();
                    self.sync_details();
                }
                if inp.target == InputTarget::QariSearch {
                    self.qari.query.clear();
                }
            }
            KeyCode::Enter => self.submit_input(inp),
            KeyCode::Up | KeyCode::Down => {
                if let InputTarget::Filter(id) = inp.target {
                    self.b_mut(id)
                        .move_sel(if k.code == KeyCode::Up { -1 } else { 1 });
                    self.sync_details();
                } else if inp.target == InputTarget::QariSearch {
                    let len = self.qari_list().len();
                    list_nav(k.code, &mut self.qari.selected, len);
                }
                self.input = Some(inp);
            }
            KeyCode::Backspace => {
                inp.buffer.pop();
                self.input = Some(inp);
                self.input_changed();
            }
            KeyCode::Char(c) => {
                inp.buffer.push(c);
                self.input = Some(inp);
                self.input_changed();
            }
            _ => self.input = Some(inp),
        }
    }

    fn submit_input(&mut self, input: Input) {
        match input.target {
            InputTarget::Filter(_) | InputTarget::QariSearch => {}
            InputTarget::AmbientFile => self.ambient_file(&input.buffer),
            InputTarget::SurahSpec => match parse_surah_spec(&input.buffer) {
                Ok(v) => {
                    self.surah.marked = v.into_iter().collect();
                    self.flash(format!(
                        "{} surah {}",
                        self.surah.marked.len(),
                        t("selected", self.lang)
                    ));
                }
                Err(e) => self.flash(e),
            },
            InputTarget::Setting(i) => {
                match SETTING_KEYS[i] {
                    "out_dir" => {
                        if !input.buffer.trim().is_empty() {
                            self.settings.out_dir = input.buffer.trim().into();
                        }
                    }
                    _ => {
                        if let Ok(v) = input.buffer.trim().parse::<f64>() {
                            self.settings.min_free_gb = v.max(0.0);
                        }
                    }
                }
                self.apply_settings();
            }
        }
    }

    fn input_changed(&mut self) {
        let Some(inp) = self.input.as_ref() else { return };
        match inp.target.clone() {
            InputTarget::Filter(id) => {
                let q = inp.buffer.clone();
                self.b_mut(id).query = q;
                self.rebuild(id);
                self.b_mut(id).select_first_actionable();
                self.sync_details();
            }
            InputTarget::QariSearch => {
                self.qari.query = inp.buffer.clone();
                self.qari.selected = 0;
            }
            _ => {}
        }
    }

    fn start_filter(&mut self, id: BrowseId) {
        self.input = Some(Input {
            target: InputTarget::Filter(id),
            buffer: self.b(id).query.clone(),
            prompt: t("search", self.lang).into(),
        });
    }

    fn palette_key(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Esc => self.overlay = Overlay::None,
            KeyCode::Up => self.palette.selected = self.palette.selected.saturating_sub(1),
            KeyCode::Down | KeyCode::Tab => {
                let n = palette::items(self, &self.palette.query).len();
                self.palette.selected = (self.palette.selected + 1).min(n.saturating_sub(1));
            }
            KeyCode::PageDown => {
                let n = palette::items(self, &self.palette.query).len();
                self.palette.selected = (self.palette.selected + 8).min(n.saturating_sub(1));
            }
            KeyCode::PageUp => self.palette.selected = self.palette.selected.saturating_sub(8),
            KeyCode::Enter => {
                let i = self.palette.selected;
                self.run_palette(i);
            }
            KeyCode::Backspace => {
                self.palette.query.pop();
                self.palette.selected = 0;
            }
            KeyCode::Char(c) => {
                self.palette.query.push(c);
                self.palette.selected = 0;
            }
            _ => {}
        }
    }

    pub fn run_palette(&mut self, i: usize) {
        let items = palette::items(self, &self.palette.query);
        let Some(item) = items.get(i).cloned() else { return };
        self.overlay = Overlay::None;
        match item.kind {
            PalKind::Reciter(id) => self.show_reciter(id),
            PalKind::Surah(n) => self.show_surah(n),
            PalKind::Collection(s) => self.show_collection(&s),
            PalKind::Group(s) => self.show_group(&s),
            PalKind::Story(id) => {
                self.show_coll(COLL_STORIES);
                let pos = self
                    .b(BrowseId::Stories)
                    .rows
                    .iter()
                    .position(|r| r.action == RowAction::PlayStory(id));
                if let Some(p) = pos {
                    self.b_mut(BrowseId::Stories).selected = p;
                }
                self.play_story(id);
            }
            PalKind::Section(tab) => self.set_tab(tab),
            PalKind::Read(n, a) => self.open_reading(n, a),
            PalKind::Theme(id) => {
                self.choose_theme(&id);
            }
            PalKind::Cmd(c) => match c {
                "play" => self.player_cmd(Ctrl::Play),
                "next" => self.player_cmd(Ctrl::Next),
                "prev" => self.player_cmd(Ctrl::Prev),
                "stop" => self.player_cmd(Ctrl::Stop),
                "repeat" => self.cycle_repeat(),
                "shuffle" => self.shuffle_queue(),
                "mute" => self.player_cmd(Ctrl::Mute),
                "speed" => self.player_cmd(Ctrl::Speed),
                "sleep" => self.player_cmd(Ctrl::Sleep),
                "ambient" => self.player_cmd(Ctrl::Ambient),
                "drawer" => self.overlay = Overlay::Drawer,
                "nowplaying" => self.set_tab(Tab::NowPlaying),
                "continue" => self.continue_last(),
                "lang" => self.toggle_lang(),
                "help" => self.overlay = Overlay::Help,
                "theme" => self.open_theme_picker(),
                "theme_next" => self.cycle_theme(1),
                "theme_prev" => self.cycle_theme(-1),
                "theme_reload" => self.reload_themes(),
                "quit" => self.quit = true,
                _ => {}
            },
        }
    }

    /// Open the reading of surah `n` (ayah `a`) in "Now playing".
    pub fn open_reading(&mut self, n: u32, a: Option<u32>) {
        self.text.surah = n;
        self.text.scroll = 0;
        self.text.cursor = a.map(|a| a.saturating_sub(1) as usize);
        self.set_tab(Tab::Reading);
    }

    fn drawer_key(&mut self, k: KeyEvent) -> bool {
        let len = self.queue_len();
        if list_nav(k.code, &mut self.play_sel, len) {
            return true;
        }
        match k.code {
            KeyCode::Esc => self.overlay = Overlay::None,
            KeyCode::Enter => self.play_queue_index(self.play_sel),
            KeyCode::Char('x') | KeyCode::Delete => self.queue_remove(self.play_sel),
            KeyCode::Char('K') => self.queue_move(self.play_sel, -1),
            KeyCode::Char('J') => self.queue_move(self.play_sel, 1),
            KeyCode::Char('C') => self.queue_clear_upcoming(),
            _ => return false,
        }
        true
    }

    pub fn player_cmd(&mut self, c: Ctrl) {
        match c {
            Ctrl::Play => {
                let idle = self
                    .player
                    .as_mut()
                    .map(|c| matches!(c.engine.status().state, PlayState::Idle | PlayState::Stopped))
                    .unwrap_or(true);
                if idle && self.queue_len() > 0 {
                    let i = self.player.as_ref().map(|c| c.playlist.index).unwrap_or(0);
                    self.play_queue_index(i);
                } else if let Some(c) = self.player.as_mut() {
                    c.engine.toggle_pause();
                }
            }
            Ctrl::Next => {
                if let Some(c) = self.player.as_mut() {
                    if let Err(e) = c.next() {
                        self.flash(format!("{e:#}"));
                    }
                }
                self.after_track_change();
            }
            Ctrl::Prev => {
                if let Some(c) = self.player.as_mut() {
                    if let Err(e) = c.prev() {
                        self.flash(format!("{e:#}"));
                    }
                }
                self.after_track_change();
            }
            Ctrl::Stop => {
                if let Some(c) = self.player.as_mut() {
                    c.engine.stop();
                }
            }
            Ctrl::Shuffle => self.shuffle_queue(),
            Ctrl::Repeat => self.cycle_repeat(),
            Ctrl::VolDown => {
                if let Some(c) = self.player.as_mut() {
                    c.engine.adjust_volume(-5);
                }
            }
            Ctrl::VolUp => {
                if let Some(c) = self.player.as_mut() {
                    c.engine.adjust_volume(5);
                }
            }
            Ctrl::Queue => {
                self.overlay = if self.overlay == Overlay::Drawer {
                    Overlay::None
                } else {
                    Overlay::Drawer
                }
            }
            Ctrl::Open => {
                if self.tab == Tab::NowPlaying {
                    self.close_now_playing()
                } else {
                    self.set_tab(Tab::NowPlaying)
                }
            }
            Ctrl::Mute => self.toggle_mute(),
            Ctrl::Speed => self.cycle_speed(),
            Ctrl::Sleep => self.cycle_sleep(),
            Ctrl::Ambient => self.open_ambient(),
            Ctrl::AmbientPick(index) => self.pick_ambient(index),
            Ctrl::AmbientVolume(delta) => self.adjust_ambient_volume(delta),
            Ctrl::Retry => self.retry(),
        }
        self.last_status = Instant::now() - Duration::from_secs(1);
    }

    fn seek(&mut self, secs: f64) {
        if let Some(c) = self.player.as_mut() {
            c.engine.seek(secs);
        }
        self.last_status = Instant::now() - Duration::from_secs(1);
    }

    /// Global player keys. True if handled.
    pub fn player_key(&mut self, k: KeyEvent) -> bool {
        let shift = k.modifiers.contains(KeyModifiers::SHIFT);
        match k.code {
            KeyCode::Char(' ') => self.player_cmd(Ctrl::Play),
            KeyCode::Char('>') => self.player_cmd(Ctrl::Next),
            KeyCode::Char('<') => self.player_cmd(Ctrl::Prev),
            KeyCode::Left => self.seek(if shift { -30.0 } else { -10.0 }),
            KeyCode::Right => self.seek(if shift { 30.0 } else { 10.0 }),
            KeyCode::Char(',') => self.seek(-10.0),
            KeyCode::Char('.') => self.seek(10.0),
            KeyCode::Char('+') | KeyCode::Char('=') => self.player_cmd(Ctrl::VolUp),
            KeyCode::Char('-') => self.player_cmd(Ctrl::VolDown),
            KeyCode::Char('S') => self.player_cmd(Ctrl::Stop),
            KeyCode::Char('M') => self.player_cmd(Ctrl::Mute),
            KeyCode::Char('V') => self.player_cmd(Ctrl::Speed),
            KeyCode::Char('T') => self.player_cmd(Ctrl::Sleep),
            KeyCode::Char('r') => self.cycle_repeat(),
            KeyCode::Char('s') => self.shuffle_queue(),
            _ => return false,
        }
        true
    }

    /// Section-specific keys. True if handled.
    fn tab_key(&mut self, k: KeyEvent) -> bool {
        match self.tab {
            Tab::Home => self.home_key(k),
            Tab::Reciter | Tab::Surah => {
                let id = self.active_browse().expect("panel");
                if self.cur_focus() == Focus::List {
                    match k.code {
                        KeyCode::Enter => {
                            self.set_focus(Focus::Detail);
                            if self.tab == Tab::Surah {
                                let n = self.sur_selected();
                                self.request_verses(n);
                            }
                            return true;
                        }
                        KeyCode::Char('g') | KeyCode::Char('o') | KeyCode::Char('w')
                            if self.tab == Tab::Reciter =>
                        {
                            let i = match k.code {
                                KeyCode::Char('g') => 1,
                                KeyCode::Char('o') => 2,
                                _ => 3,
                            };
                            self.click_filter(i);
                            return true;
                        }
                        KeyCode::Char('t') if self.tab == Tab::Surah => {
                            let n = self.sur_selected();
                            self.open_reading(n, None);
                            return true;
                        }
                        KeyCode::Char('p') => {
                            self.activate_browse(id, true);
                            return true;
                        }
                        KeyCode::Char('P') => {
                            let d = if self.tab == Tab::Reciter {
                                BrowseId::RecDetail
                            } else {
                                BrowseId::SurDetail
                            };
                            self.play_all(d, false);
                            return true;
                        }
                        KeyCode::Char('m') if self.tab == Tab::Reciter => {
                            self.cycle_moshaf();
                            return true;
                        }
                        _ => {}
                    }
                } else {
                    match k.code {
                        KeyCode::Esc | KeyCode::Backspace => {
                            self.set_focus(Focus::List);
                            return true;
                        }
                        KeyCode::Char('m') if self.tab == Tab::Reciter => {
                            self.cycle_moshaf();
                            return true;
                        }
                        KeyCode::Char('t') if self.tab == Tab::Surah => {
                            let n = self.sur_selected();
                            self.open_reading(n, None);
                            return true;
                        }
                        _ => {}
                    }
                }
                self.browse_key(id, k)
            }
            Tab::Collections => {
                match k.code {
                    KeyCode::Char(']') => {
                        let s = (self.coll_sub + 1) % COLL_SUBTABS.len();
                        self.show_coll(s);
                        return true;
                    }
                    KeyCode::Char('[') => {
                        let s = (self.coll_sub + COLL_SUBTABS.len() - 1) % COLL_SUBTABS.len();
                        self.show_coll(s);
                        return true;
                    }
                    _ => {}
                }
                match self.coll_sub {
                    COLL_MP3 => self.mp3_key(k),
                    COLL_CATALOG => self.catalog_key(k),
                    _ => {
                        let id = self.active_browse().expect("panel");
                        if self.has_panes() {
                            if self.cur_focus() == Focus::List && k.code == KeyCode::Enter {
                                self.set_focus(Focus::Detail);
                                return true;
                            }
                            if self.cur_focus() == Focus::Detail
                                && matches!(k.code, KeyCode::Esc | KeyCode::Backspace)
                            {
                                self.set_focus(Focus::List);
                                return true;
                            }
                        }
                        self.browse_key(id, k)
                    }
                }
            }
            Tab::Library => {
                match k.code {
                    KeyCode::Char(']') => {
                        self.lib_sub = (self.lib_sub + 1) % LIB_SUBTABS.len();
                        return true;
                    }
                    KeyCode::Char('[') => {
                        self.lib_sub = (self.lib_sub + LIB_SUBTABS.len() - 1) % LIB_SUBTABS.len();
                        return true;
                    }
                    _ => {}
                }
                match self.lib_sub {
                    LIB_LIBRARY => self.browse_key(BrowseId::Library, k),
                    LIB_QUEUE => self.drawer_key(k) && k.code != KeyCode::Esc,
                    _ => {
                        let len = self.queue.items.len();
                        if list_nav(k.code, &mut self.queue.selected, len) {
                            return true;
                        }
                        if k.code == KeyCode::Char('x') {
                            self.stop_downloads();
                            return true;
                        }
                        false
                    }
                }
            }
            Tab::Settings => {
                if list_nav(k.code, &mut self.settings_sel, SETTING_KEYS.len()) {
                    return true;
                }
                if matches!(k.code, KeyCode::Enter) {
                    self.activate_setting();
                    return true;
                }
                false
            }
            Tab::Reading | Tab::NowPlaying => self.reading_key(k),
        }
    }

    /// Common keys for the browse panes (Quranify lists).
    fn browse_key(&mut self, id: BrowseId, k: KeyEvent) -> bool {
        match k.code {
            KeyCode::Up | KeyCode::Char('k') => self.b_mut(id).move_sel(-1),
            KeyCode::Down | KeyCode::Char('j') => self.b_mut(id).move_sel(1),
            KeyCode::PageUp => self.b_mut(id).move_sel(-10),
            KeyCode::PageDown => self.b_mut(id).move_sel(10),
            KeyCode::Home => {
                let b = self.b_mut(id);
                b.selected = 0;
                b.move_sel(0);
            }
            KeyCode::End => {
                let b = self.b_mut(id);
                b.selected = b.rows.len().saturating_sub(1);
                b.move_sel(0);
            }
            KeyCode::Enter => self.activate_browse(id, false),
            KeyCode::Char('p') => self.activate_browse(id, true),
            KeyCode::Char('P') => self.play_all(id, false),
            KeyCode::Char('x') => self.play_all(id, true),
            KeyCode::Char('a') => self.add_to_queue(id, false),
            KeyCode::Char('A') => self.add_to_queue(id, true),
            KeyCode::Char('f') => self.toggle_favorite_in(id),
            KeyCode::Char('/') => {
                if matches!(
                    self.b(id).view,
                    View::Reciters | View::Surahs | View::Collections | View::Surah(_)
                ) {
                    self.start_filter(id);
                } else {
                    self.open_palette("");
                }
            }
            KeyCode::Esc if !self.b(id).query.is_empty() => {
                self.b_mut(id).query.clear();
                self.rebuild(id);
            }
            _ => return false,
        }
        true
    }

    fn home_key(&mut self, k: KeyEvent) -> bool {
        let id = BrowseId::Home;
        let cols = self.home_cols.max(1);
        match k.code {
            KeyCode::Left | KeyCode::Char('h') => self.b_mut(id).move_sel(-1),
            KeyCode::Right | KeyCode::Char('l') => self.b_mut(id).move_sel(1),
            KeyCode::Up | KeyCode::Char('k') => self.home_vertical(-1, cols),
            KeyCode::Down | KeyCode::Char('j') => self.home_vertical(1, cols),
            KeyCode::Char('t') => self.click_action(Act::ReadSurah),
            KeyCode::Char('d') => self.click_action(Act::ListenSurah),
            KeyCode::Char('c') => self.continue_last(),
            KeyCode::Char('/') => self.open_palette(""),
            _ => return self.browse_key(id, k),
        }
        true
    }

    /// ↑↓ in a card grid: move between rows within a section, then to the neighboring section.
    pub fn home_vertical(&mut self, dir: i32, cols: usize) {
        let b = self.b(BrowseId::Home);
        let groups = home_groups(&b.rows);
        let sel = b.selected;
        let Some(gi) = groups.iter().position(|(s, e)| sel >= *s && sel < *e) else {
            return;
        };
        let (s, e) = groups[gi];
        let col = (sel - s) % cols;
        let target = if dir > 0 {
            if sel + cols < e {
                sel + cols
            } else if (sel - s) / cols < (e - s - 1) / cols {
                e - 1
            } else if let Some((ns, ne)) = groups.get(gi + 1) {
                (ns + col).min(ne - 1)
            } else {
                sel
            }
        } else if sel >= s + cols {
            sel - cols
        } else if gi > 0 {
            let (ps, pe) = groups[gi - 1];
            let last_row_start = ps + ((pe - ps - 1) / cols) * cols;
            (last_row_start + col).min(pe - 1)
        } else {
            sel
        };
        self.b_mut(BrowseId::Home).selected = target;
    }

    fn mp3_key(&mut self, k: KeyEvent) -> bool {
        if self.cur_focus() == Focus::List {
            let len = self.qari_list().len();
            if list_nav(k.code, &mut self.qari.selected, len) {
                return true;
            }
            let sel = self.qari_list().get(self.qari.selected).map(|r| r.id);
            match k.code {
                KeyCode::Char('/') => {
                    self.input = Some(Input {
                        target: InputTarget::QariSearch,
                        buffer: self.qari.query.clone(),
                        prompt: t("search", self.lang).into(),
                    })
                }
                KeyCode::Char('l') => {
                    self.qari.complete_only = !self.qari.complete_only;
                    self.qari.selected = 0;
                }
                KeyCode::Char(' ') | KeyCode::Char('m') => {
                    if let Some(id) = sel {
                        if !self.qari.marked.remove(&id) {
                            self.qari.marked.insert(id);
                        }
                    }
                }
                KeyCode::Enter => {
                    if let Some(id) = sel {
                        self.surah.reciter = Some(id);
                        self.surah.moshaf_idx = 0;
                        self.set_focus(Focus::Detail);
                    }
                }
                KeyCode::Char('d') => {
                    let mut ids: Vec<i64> = self.qari.marked.iter().copied().collect();
                    if ids.is_empty() {
                        ids.extend(sel);
                    }
                    let picks = ids.into_iter().map(|i| (i, None)).collect();
                    self.download_jobs(picks);
                }
                KeyCode::Esc => self.qari.marked.clear(),
                _ => return false,
            }
            return true;
        }
        if list_nav(k.code, &mut self.surah.selected, 114) {
            return true;
        }
        let n = self.surah.selected as u32 + 1;
        match k.code {
            KeyCode::Char(' ') => {
                if !self.surah.marked.remove(&n) {
                    self.surah.marked.insert(n);
                }
            }
            KeyCode::Char('e') => {
                self.input = Some(Input {
                    target: InputTarget::SurahSpec,
                    buffer: String::new(),
                    prompt: super::ui::tr(self.lang, "Surah (mis. 1,36,67-114)", "Surahs (e.g. 1,36,67-114)")
                        .into(),
                })
            }
            KeyCode::Char('m') => {
                let count = self.surah_reciter().map(|r| r.moshafs.len()).unwrap_or(1).max(1);
                self.surah.moshaf_idx = (self.surah.moshaf_idx + 1) % count;
            }
            KeyCode::Enter | KeyCode::Char('p') => {
                let mut list: Vec<u32> = if self.surah.marked.is_empty() {
                    (n..=114).collect()
                } else {
                    self.surah.marked.iter().copied().collect()
                };
                list.retain(|s| self.surah_moshaf().is_some_and(|m| m.surah_list.contains(s)));
                let start = list.iter().position(|s| *s == n).unwrap_or(0);
                self.play_mp3(list, start);
            }
            KeyCode::Char('t') => self.open_reading(n, None),
            KeyCode::Char('d') => {
                let Some(id) = self.surah.reciter else {
                    self.flash(super::ui::tr(
                        self.lang,
                        "Pilih qari MP3Quran dulu (Enter).",
                        "Pick an MP3Quran reciter first (Enter).",
                    ));
                    return true;
                };
                let list: Vec<u32> = if self.surah.marked.is_empty() {
                    vec![n]
                } else {
                    self.surah.marked.iter().copied().collect()
                };
                self.download_jobs(vec![(id, Some(list))]);
            }
            KeyCode::Esc | KeyCode::Backspace => {
                if self.surah.marked.is_empty() {
                    self.set_focus(Focus::List);
                } else {
                    self.surah.marked.clear();
                }
            }
            _ => return false,
        }
        true
    }

    fn catalog_key(&mut self, k: KeyEvent) -> bool {
        let len = super::ui::catalog_rows(self).len();
        if list_nav(k.code, &mut self.catalog_sel, len) {
            return true;
        }
        match k.code {
            KeyCode::Char('}') => {
                self.catalog_type = (self.catalog_type + 1) % CATALOG_TYPES.len();
                self.catalog_sel = 0;
            }
            KeyCode::Char('{') => {
                self.catalog_type = (self.catalog_type + CATALOG_TYPES.len() - 1) % CATALOG_TYPES.len();
                self.catalog_sel = 0;
            }
            KeyCode::Enter => self.open_catalog_row(),
            _ => return false,
        }
        true
    }

    fn open_catalog_row(&mut self) {
        let cat = catalog();
        let i = self.catalog_sel;
        match CATALOG_TYPES[self.catalog_type] {
            "reciters" => {
                if let Some(r) = cat.reciters.get(i) {
                    self.show_reciter(r.id)
                }
            }
            "collections" => {
                if let Some(c) = cat.surah_collections.get(i) {
                    self.show_collection(&c.slug.clone())
                }
            }
            "reciter-collections" => {
                if let Some(g) = cat.reciter_collections.get(i) {
                    self.show_group(&g.slug.clone())
                }
            }
            "stories" => self.show_coll(COLL_STORIES),
            "surahs" => {
                if let Some(s) = cat.surahs.get(i) {
                    self.show_surah(s.id)
                }
            }
            _ => {}
        }
    }

    fn reading_key(&mut self, k: KeyEvent) -> bool {
        let n_ayahs = self.verses_for(self.text.surah).map(|v| v.len()).unwrap_or(0);
        match k.code {
            KeyCode::Esc | KeyCode::Backspace => self.close_now_playing(),
            KeyCode::Down | KeyCode::Char('j') => self.scroll_reading(1),
            KeyCode::Up | KeyCode::Char('k') => self.scroll_reading(-1),
            KeyCode::PageDown => self.scroll_reading(12),
            KeyCode::PageUp => self.scroll_reading(-12),
            KeyCode::Home => {
                self.text.follow = false;
                self.text.cursor = None;
                self.text.scroll = 0;
            }
            KeyCode::Char(']') | KeyCode::Char('[') => {
                if n_ayahs == 0 {
                    return true;
                }
                let cur = self.text.cursor.or_else(|| self.active_ayah()).unwrap_or(0);
                let next = if k.code == KeyCode::Char(']') {
                    (cur + 1).min(n_ayahs - 1)
                } else {
                    cur.saturating_sub(1)
                };
                self.goto_ayah(next);
            }
            KeyCode::Char('}') | KeyCode::Char('{') => {
                let s = self.text.surah;
                let n = if k.code == KeyCode::Char('}') {
                    if s >= 114 {
                        1
                    } else {
                        s + 1
                    }
                } else if s <= 1 {
                    114
                } else {
                    s - 1
                };
                self.text.surah = n;
                self.text.scroll = 0;
                self.text.cursor = None;
                self.request_verses(n);
            }
            KeyCode::Char('t') => self.cycle_display(),
            KeyCode::Char('f') if self.tab == Tab::NowPlaying => {
                self.text.follow = !self.text.follow;
                if self.text.follow {
                    self.text.cursor = None;
                }
                let msg = match (self.lang, self.text.follow) {
                    (Lang::Id, true) => "Ikuti ayat: aktif",
                    (Lang::Id, false) => "Ikuti ayat: mati",
                    (_, true) => "Follow ayah: on",
                    (_, false) => "Follow ayah: off",
                };
                self.flash(msg);
            }
            _ => return false,
        }
        true
    }

    /// Manual reading scroll (turns off follow ayah).
    pub fn scroll_reading(&mut self, delta: i32) {
        let base = self.text.view_scroll.get() as i32;
        self.text.follow = false;
        self.text.cursor = None;
        self.text.scroll = (base + delta).max(0) as u16;
    }

    /// `t`: Arabic+ID → Arabic+ID+EN → Arabic only → ID only → …
    pub fn cycle_display(&mut self) {
        let s = (self.text.show_arabic, self.text.show_id, self.text.show_en);
        let next = match s {
            (true, true, false) => (true, true, true),
            (true, true, true) => (true, false, false),
            (true, false, false) => (false, true, false),
            _ => (true, true, false),
        };
        (self.text.show_arabic, self.text.show_id, self.text.show_en) = next;
    }

    /// Is the reading surah the same as the active track?
    pub fn reading_is_playing(&self) -> bool {
        self.tab != Tab::Reading && self.current_track().is_some_and(|t| t.surah == self.text.surah)
    }

    /// Estimated active ayah (0-based index) for the surah being read.
    pub fn active_ayah(&self) -> Option<usize> {
        if !self.reading_is_playing() {
            return None;
        }
        let st = self.status.as_ref()?;
        let v = self.verses_for(self.text.surah)?;
        estimate_ayah(v, self.text.surah, st.position?, st.duration?)
    }

    /// Select an ayah; if the surah is playing, jump to its estimated start.
    pub fn goto_ayah(&mut self, idx: usize) {
        self.text.cursor = Some(idx);
        if self.reading_is_playing() {
            let dur = self.status.as_ref().and_then(|s| s.duration);
            if let (Some(d), Some(v)) = (dur, self.verses_for(self.text.surah)) {
                let secs = ayah_start_secs(v, self.text.surah, idx, d);
                if let Some(c) = self.player.as_mut() {
                    c.engine.seek_absolute(secs);
                }
                self.text.follow = true;
                self.last_status = Instant::now() - Duration::from_secs(1);
            }
        } else {
            self.text.follow = false;
        }
    }

    // ---------- mouse ----------

    /// Mouse click / scroll / drag (ignored when the mouse is off or Shift is held).
    pub fn on_mouse(&mut self, ev: MouseEvent) {
        if !self.mouse
            || ev.modifiers.contains(KeyModifiers::SHIFT)
            || self
                .input
                .as_ref()
                .is_some_and(|input| input.target == InputTarget::AmbientFile)
        {
            return;
        }
        let (x, y) = (ev.column, ev.row);
        match ev.kind {
            MouseEventKind::Down(_) | MouseEventKind::Drag(_) | MouseEventKind::Moved => {
                self.hover = Some((x, y))
            }
            MouseEventKind::Up(_) => self.pressed = None,
            _ => {}
        }
        match ev.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.pressed = Some((x, y));
                self.mouse_down(x, y);
                self.sync_details();
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                if self.drag_progress {
                    self.seek_at(x);
                }
            }
            MouseEventKind::Moved if self.drag_progress => self.seek_at(x),
            MouseEventKind::Up(_) => self.drag_progress = false,
            MouseEventKind::ScrollDown | MouseEventKind::ScrollUp if self.overlay == Overlay::Ambient => {
                self.ambient_key(if ev.kind == MouseEventKind::ScrollDown {
                    KeyCode::Down
                } else {
                    KeyCode::Up
                });
            }
            MouseEventKind::ScrollDown => {
                self.mouse_scroll(x, y, true);
                self.sync_details();
            }
            MouseEventKind::ScrollUp => {
                self.mouse_scroll(x, y, false);
                self.sync_details();
            }
            _ => {}
        }
    }

    fn seek_at(&mut self, x: u16) {
        if let Some(ratio) = self.hits.progress_ratio_at(x) {
            if let Some(c) = self.player.as_mut() {
                if let Some(d) = c.engine.status().duration {
                    c.engine.seek_absolute(d * ratio);
                    self.last_status = Instant::now() - Duration::from_secs(1);
                }
            }
        }
    }

    fn mouse_down(&mut self, x: u16, y: u16) {
        let Some(kind) = self.hits.at(x, y) else {
            self.drag_progress = false;
            return;
        };
        if matches!(kind, HitKind::Progress { .. }) {
            self.drag_progress = true;
            self.seek_at(x);
            return;
        }
        self.drag_progress = false;
        match kind {
            HitKind::Brand => {
                self.overlay = Overlay::None;
                self.set_tab(Tab::Home);
            }
            HitKind::Section(i) => {
                if let Some(tab) = Tab::SECTIONS.get(i).copied() {
                    self.overlay = Overlay::None;
                    self.set_tab(tab);
                }
            }
            HitKind::NowPlaying => self.player_cmd(Ctrl::Open),
            HitKind::Palette => self.open_palette(""),
            HitKind::Lang => self.toggle_lang(),
            HitKind::SubTab(i) => match self.tab {
                Tab::Collections => self.show_coll(i),
                Tab::Library if i < LIB_SUBTABS.len() => self.lib_sub = i,
                _ => {}
            },
            HitKind::Filter(i) => {
                if self.tab == Tab::Collections && self.coll_sub == COLL_CATALOG {
                    if i < CATALOG_TYPES.len() {
                        self.catalog_type = i;
                        self.catalog_sel = 0;
                    }
                } else {
                    self.click_filter(i);
                }
            }
            HitKind::Riwayat(i) => self.set_moshaf(i),
            HitKind::Action(a) => self.click_action(a),
            HitKind::Row { list, index } => self.click_row(list, index),
            HitKind::Area(_) => {}
            HitKind::Ctrl(c) => self.player_cmd(c),
            HitKind::Volume { level, max } => {
                if let Some(c) = self.player.as_mut() {
                    let v = (level as i32 * 100) / max.max(1) as i32;
                    c.engine.set_volume(v);
                    self.last_status = Instant::now() - Duration::from_secs(1);
                }
            }
            HitKind::QueueRemove(i) => self.queue_remove(i),
            HitKind::QueueUp(i) => self.queue_move(i, -1),
            HitKind::QueueDown(i) => self.queue_move(i, 1),
            HitKind::Absorb if self.overlay == Overlay::ThemePicker => self.picker_cancel(),
            HitKind::Absorb => self.overlay = Overlay::None,
            HitKind::Progress { .. } => {}
        }
    }

    fn detail_for_tab(&self) -> Option<BrowseId> {
        match self.tab {
            Tab::Reciter => Some(BrowseId::RecDetail),
            Tab::Surah => Some(BrowseId::SurDetail),
            Tab::Collections if self.coll_sub == COLL_COLLECTIONS => Some(BrowseId::ColDetail),
            Tab::Collections if self.coll_sub == COLL_GROUPS => Some(BrowseId::GrpDetail),
            Tab::Collections if self.coll_sub == COLL_STORIES => Some(BrowseId::Stories),
            Tab::Home => Some(BrowseId::Home),
            Tab::Library => Some(BrowseId::Library),
            _ => None,
        }
    }

    fn click_action(&mut self, a: Act) {
        let d = self.detail_for_tab();
        if self.tab == Tab::Collections
            && self.coll_sub == COLL_MP3
            && matches!(a, Act::PlayAll | Act::Download)
        {
            // MP3Quran surah pane buttons: always act on the surah (not the whole reciter).
            self.set_focus(Focus::Detail);
            self.on_key(key(if a == Act::PlayAll { 'p' } else { 'd' }));
            return;
        }
        match a {
            Act::PlayAll => {
                if let Some(d) = d {
                    self.play_all(d, false)
                }
            }
            Act::Shuffle => {
                if let Some(d) = d {
                    self.play_all(d, true)
                }
            }
            Act::AddAll => {
                if let Some(d) = d {
                    self.add_to_queue(d, true)
                }
            }
            Act::Favorite => {
                if let Some(d) = d {
                    self.toggle_favorite_in(d)
                }
            }
            Act::ListenSurah => self.show_surah(self.sur_selected()),
            Act::ReadSurah => self.open_reading(self.sur_selected(), None),
            Act::PlaySelectedQari => self.activate_browse(BrowseId::SurDetail, true),
            Act::QueueSelectedQari => self.add_to_queue(BrowseId::SurDetail, false),
            Act::Back => {
                if self.tab.is_reader() {
                    self.close_now_playing();
                } else {
                    self.set_focus(Focus::List);
                }
            }
            Act::Continue => self.continue_last(),
            Act::Download => self.on_key(key('d')),
            Act::Follow => {
                self.reading_key(key('f'));
            }
            Act::CloseOverlay => self.overlay = Overlay::None,
            Act::ToggleArabic => self.text.show_arabic = !self.text.show_arabic,
            Act::ToggleId => self.text.show_id = !self.text.show_id,
            Act::ToggleEn => self.text.show_en = !self.text.show_en,
            Act::ModeContinuous => self.set_repeat_mode(RepeatMode::Continuous),
            Act::ModeRepeatOne => self.set_repeat_mode(RepeatMode::RepeatOne),
            Act::ModeOff => self.set_repeat_mode(RepeatMode::Off),
            Act::ClearQueue => self.queue_clear_upcoming(),
            Act::SeeAll(gi) => self.home_see_all(gi),
            Act::Search => {
                if let Some(id) = self.active_browse() {
                    if matches!(
                        self.b(id).view,
                        View::Reciters | View::Surahs | View::Collections | View::Surah(_)
                    ) {
                        self.start_filter(id);
                        return;
                    }
                }
                if self.tab == Tab::Collections && self.coll_sub == COLL_MP3 {
                    self.set_focus(Focus::List);
                    self.input = Some(Input {
                        target: InputTarget::QariSearch,
                        buffer: self.qari.query.clone(),
                        prompt: t("search", self.lang).into(),
                    });
                    return;
                }
                self.open_palette("");
            }
        }
    }

    /// "See all ›" for the `gi`-th Home section (section heading order).
    fn home_see_all(&mut self, gi: usize) {
        let titles: Vec<String> = self
            .b(BrowseId::Home)
            .rows
            .iter()
            .filter(|r| r.section)
            .map(|r| r.cells.first().cloned().unwrap_or_default())
            .collect();
        let title = titles.get(gi).cloned().unwrap_or_default();
        let has = |k: &str| title.contains(t(k, self.lang));
        if has("top") {
            self.open_view(View::Reciters)
        } else if has("groups") {
            self.show_coll(COLL_GROUPS)
        } else if has("collections") {
            self.show_coll(COLL_COLLECTIONS)
        } else if has("stories") {
            self.show_coll(COLL_STORIES)
        } else {
            self.set_tab(Tab::Library);
            self.lib_sub = LIB_LIBRARY;
        }
    }

    fn click_row(&mut self, list: ListId, index: usize) {
        let already = self.row_selected(list, index);
        let again = self
            .last_click
            .as_ref()
            .is_some_and(|(l, i, t)| *l == list && *i == index && t.elapsed().as_millis() <= DOUBLE_CLICK_MS);
        self.select_row(list, index);
        let instant = matches!(list, ListId::Settings | ListId::Palette | ListId::Reading);
        if already || again || instant {
            self.activate_row(list, index);
            self.last_click = None;
        } else {
            self.last_click = Some((list, index, Instant::now()));
        }
    }

    fn row_selected(&self, list: ListId, index: usize) -> bool {
        if let Some(id) = BrowseId::from_list(list) {
            return self.b(id).selected == index;
        }
        match list {
            ListId::Qari => self.qari.selected == index,
            ListId::QariSurah => self.surah.selected == index,
            ListId::PlayQueue | ListId::Drawer => self.play_sel == index,
            ListId::Catalog => self.catalog_sel == index,
            ListId::Downloads => self.queue.selected == index,
            ListId::Settings => self.settings_sel == index,
            ListId::Palette => self.palette.selected == index,
            ListId::Themes => self.theme_pick.as_ref().is_some_and(|p| p.sel == index),
            _ => false,
        }
    }

    fn select_row(&mut self, list: ListId, index: usize) {
        if let Some(id) = BrowseId::from_list(list) {
            let b = self.b_mut(id);
            if index < b.rows.len() && !b.rows[index].section {
                b.selected = index;
            }
            // focus follows the clicked pane
            let detail = matches!(
                id,
                BrowseId::RecDetail | BrowseId::SurDetail | BrowseId::ColDetail | BrowseId::GrpDetail
            );
            if matches!(self.tab, Tab::Reciter | Tab::Surah | Tab::Collections) {
                self.set_focus(if detail { Focus::Detail } else { Focus::List });
            }
            return;
        }
        match list {
            ListId::Qari if index < self.qari_list().len() => {
                self.qari.selected = index;
                self.set_focus(Focus::List);
            }
            ListId::QariSurah if index < 114 => {
                self.surah.selected = index;
                self.set_focus(Focus::Detail);
            }
            ListId::PlayQueue | ListId::Drawer if index < self.queue_len() => self.play_sel = index,
            ListId::Catalog if index < super::ui::catalog_rows(self).len() => self.catalog_sel = index,
            ListId::Downloads if index < self.queue.items.len() => self.queue.selected = index,
            ListId::Settings if index < SETTING_KEYS.len() => self.settings_sel = index,
            ListId::Palette => self.palette.selected = index,
            ListId::Themes => self.picker_select(index),
            _ => {}
        }
    }

    fn activate_row(&mut self, list: ListId, index: usize) {
        if let Some(id) = BrowseId::from_list(list) {
            // List rows open the detail (already synced); the detail plays/opens.
            match id {
                BrowseId::RecList | BrowseId::SurList | BrowseId::ColList | BrowseId::GrpList => {
                    self.sync_details();
                    self.set_focus(Focus::Detail);
                    if id == BrowseId::SurList {
                        let n = self.sur_selected();
                        self.request_verses(n);
                    }
                }
                _ => self.activate_browse(id, false),
            }
            return;
        }
        match list {
            ListId::Qari | ListId::QariSurah | ListId::Catalog => {
                self.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
            }
            ListId::PlayQueue | ListId::Drawer => self.play_queue_index(index),
            ListId::Settings => self.activate_setting(),
            ListId::Palette => self.run_palette(index),
            ListId::Themes => self.picker_confirm(),
            ListId::Reading => self.goto_ayah(index),
            _ => {}
        }
    }

    /// Mouse wheel: scrolls the **viewport** of the list under the pointer (not the
    /// focused pane), [`WHEEL_ROWS`] rows per notch. The selection does not change; the next
    /// arrow key brings the viewport back to the selection. Over the player
    /// bar, the top bar, or outside an overlay: no effect.
    fn mouse_scroll(&mut self, x: u16, y: u16, down: bool) {
        let Some(list) = self.hits.list_at(x, y) else {
            return;
        };
        self.scroll_list(list, down);
    }

    fn scroll_list(&mut self, list: ListId, down: bool) {
        let step = if down { WHEEL_ROWS } else { -WHEEL_ROWS };
        match list {
            // Theme picker: wheel = preview the next/previous theme.
            ListId::Themes => self.picker_move(if down { 1 } else { -1 }),
            ListId::Reading => self.scroll_reading(step as i32),
            _ => {
                self.hits.scroll_view(list, step);
            }
        }
    }
}

pub(super) fn list_nav(code: KeyCode, sel: &mut usize, len: usize) -> bool {
    let page = 10usize;
    match code {
        KeyCode::Up | KeyCode::Char('k') => *sel = sel.saturating_sub(1),
        KeyCode::Down | KeyCode::Char('j') => *sel = (*sel + 1).min(len.saturating_sub(1)),
        KeyCode::PageUp => *sel = sel.saturating_sub(page),
        KeyCode::PageDown => *sel = (*sel + page).min(len.saturating_sub(1)),
        KeyCode::Home => *sel = 0,
        KeyCode::End => *sel = len.saturating_sub(1),
        _ => return false,
    }
    true
}
