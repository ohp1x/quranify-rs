//! Glue between App and media controls (OS and terminal media keys).

use std::time::{Duration, Instant};

use super::app::App;
use super::mouse::Ctrl;
use crate::media::{MediaCmd, NowPlaying, PlayKind};
use crate::player::engine::PlayState;
use crate::player::sources::Origin;
use crate::quranify::catalog;

impl App {
    /// Run a command from the media controls.
    pub fn media_cmd(&mut self, cmd: MediaCmd) {
        let state = self.player.as_mut().map(|c| c.engine.status().state);
        match cmd {
            MediaCmd::Toggle => self.player_cmd(Ctrl::Play),
            MediaCmd::Play => match state {
                Some(PlayState::Paused) => {
                    if let Some(c) = self.player.as_mut() {
                        c.engine.set_pause(false);
                    }
                }
                Some(PlayState::Playing) => {}
                _ => self.player_cmd(Ctrl::Play),
            },
            MediaCmd::Pause => {
                if state == Some(PlayState::Playing) {
                    if let Some(c) = self.player.as_mut() {
                        c.engine.pause();
                    }
                }
            }
            MediaCmd::Next => self.player_cmd(Ctrl::Next),
            MediaCmd::Prev => self.player_cmd(Ctrl::Prev),
            MediaCmd::Stop => self.player_cmd(Ctrl::Stop),
            MediaCmd::SeekBy(s) => {
                if let Some(c) = self.player.as_mut() {
                    c.engine.seek(s);
                }
            }
            MediaCmd::SetPosition(p) => {
                if let Some(c) = self.player.as_mut() {
                    c.engine.seek_absolute(p.max(0.0));
                }
            }
            MediaCmd::SetVolume(v) => {
                if let Some(c) = self.player.as_mut() {
                    c.engine.set_volume(v as i32);
                }
            }
            MediaCmd::VolumeBy(d) => {
                if let Some(c) = self.player.as_mut() {
                    c.engine.adjust_volume(d);
                }
            }
            MediaCmd::ToggleMute => self.toggle_mute(),
        }
        // refresh the status on the next tick
        self.last_status = Instant::now() - Duration::from_secs(1);
    }

    /// Metadata for the OS: title = "number · Latin · Arabic", artist = reciter,
    /// album = riwayah/mushaf (or the stream origin). Never a media URL.
    pub fn now_playing(&self) -> NowPlaying {
        let Some(tk) = self.current_track() else {
            return NowPlaying::idle();
        };
        let qs = catalog().surah(tk.surah);
        let latin = if !tk.surah_name.is_empty() {
            tk.surah_name.clone()
        } else {
            qs.map(|s| s.transliteration.clone()).unwrap_or_default()
        };
        let arabic = if !tk.surah_name_ar.is_empty() {
            tk.surah_name_ar.clone()
        } else {
            qs.map(|s| s.name_arabic.clone()).unwrap_or_default()
        };
        let mut title = format!("{}", tk.surah);
        for part in [latin, arabic] {
            if !part.trim().is_empty() {
                title.push_str(" · ");
                title.push_str(part.trim());
            }
        }
        let album = if !tk.riwayah.is_empty() {
            tk.riwayah.clone()
        } else if !tk.moshaf_name.is_empty() {
            tk.moshaf_name.clone()
        } else {
            match tk.origin {
                Origin::Quranify => "Quranify".into(),
                Origin::Stream => "MP3Quran".into(),
                Origin::Local => "Quranify".into(),
            }
        };
        let st = self.status.as_ref();
        let state = match st.map(|s| s.state) {
            Some(PlayState::Playing) => PlayKind::Playing,
            Some(PlayState::Paused) => PlayKind::Paused,
            Some(PlayState::Idle | PlayState::Stopped | PlayState::Error) | None => PlayKind::Stopped,
        };
        NowPlaying {
            title,
            artist: tk.reciter_name.clone(),
            album,
            duration: st.and_then(|s| s.duration),
            position: st.and_then(|s| s.position),
            state,
            volume: st.map(|s| if s.muted { 0 } else { s.volume }),
        }
    }
}
