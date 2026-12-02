//! Daftar putar: ulang surah, putar beruntun, berikut/sebelumnya.

use anyhow::Result;

use super::engine::Engine;
use super::sources::Track;

#[derive(Debug, Clone, Default)]
pub struct Playlist {
    pub tracks: Vec<Track>,
    pub index: usize,
    pub repeat_surah: bool,
    pub continuous: bool,
}

impl Playlist {
    pub fn new(tracks: Vec<Track>, start: usize, repeat_surah: bool, continuous: bool) -> Self {
        let index = start.min(tracks.len().saturating_sub(1));
        Self {
            tracks,
            index,
            repeat_surah,
            continuous,
        }
    }

    pub fn current(&self) -> Option<&Track> {
        self.tracks.get(self.index)
    }

    /// Indeks setelah EOF (None = berhenti).
    pub fn next_index(&self) -> Option<usize> {
        if self.tracks.is_empty() {
            return None;
        }
        if self.repeat_surah {
            return Some(self.index);
        }
        if !self.continuous {
            return None;
        }
        (self.index + 1 < self.tracks.len()).then_some(self.index + 1)
    }

    pub fn prev_index(&self) -> Option<usize> {
        if self.tracks.is_empty() {
            None
        } else {
            Some(self.index.saturating_sub(1))
        }
    }
}

/// Menggerakkan `Engine` sesuai daftar putar.
pub struct Controller {
    pub engine: Engine,
    pub playlist: Playlist,
    pub last_error: Option<String>,
}

impl Controller {
    pub fn new(engine: Engine) -> Self {
        Self {
            engine,
            playlist: Playlist::default(),
            last_error: None,
        }
    }

    pub fn load(&mut self, tracks: Vec<Track>, start: usize, repeat_surah: bool, continuous: bool) {
        self.playlist = Playlist::new(tracks, start, repeat_surah, continuous);
    }

    pub fn current(&self) -> Option<&Track> {
        self.playlist.current()
    }

    pub fn play_index(&mut self, index: usize) -> Result<Option<Track>> {
        if self.playlist.tracks.is_empty() {
            return Ok(None);
        }
        self.playlist.index = index.min(self.playlist.tracks.len() - 1);
        let track = self.playlist.tracks[self.playlist.index].clone();
        match self.engine.play(&track.source, None, track.is_quranify()) {
            Ok(()) => {
                self.last_error = None;
                Ok(Some(track))
            }
            Err(e) => {
                self.last_error = Some(e.to_string());
                Err(e)
            }
        }
    }

    pub fn play_current(&mut self) -> Result<Option<Track>> {
        self.play_index(self.playlist.index)
    }

    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Result<Option<Track>> {
        if self.playlist.index + 1 >= self.playlist.tracks.len() {
            return Ok(None);
        }
        self.play_index(self.playlist.index + 1)
    }

    pub fn prev(&mut self) -> Result<Option<Track>> {
        match self.playlist.prev_index() {
            Some(i) => self.play_index(i),
            None => Ok(None),
        }
    }

    /// Panggil saat mesin menandai EOF: ulang atau maju sesuai mode.
    pub fn on_eof(&mut self) -> Result<Option<Track>> {
        match self.playlist.next_index() {
            Some(i) => self.play_index(i),
            None => {
                self.engine.stop();
                Ok(None)
            }
        }
    }

    pub fn toggle_repeat(&mut self) -> bool {
        self.playlist.repeat_surah = !self.playlist.repeat_surah;
        self.playlist.repeat_surah
    }

    pub fn toggle_continuous(&mut self) -> bool {
        self.playlist.continuous = !self.playlist.continuous;
        self.playlist.continuous
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::sources::Origin;

    fn t(n: u32) -> Track {
        Track {
            reciter_id: 1,
            reciter_name: "x".into(),
            moshaf_id: 1,
            moshaf_name: String::new(),
            surah: n,
            surah_name: String::new(),
            surah_name_ar: String::new(),
            source: format!("https://server8.mp3quran.net/afs/{n:03}.mp3"),
            origin: Origin::Stream,
            riwayah: String::new(),
            style: String::new(),
        }
    }

    #[test]
    fn next_index_modes() {
        let mut p = Playlist::new(vec![t(1), t(2)], 0, false, true);
        assert_eq!(p.next_index(), Some(1));
        p.index = 1;
        assert_eq!(p.next_index(), None);
        p.repeat_surah = true;
        assert_eq!(p.next_index(), Some(1));
        p.repeat_surah = false;
        p.continuous = false;
        p.index = 0;
        assert_eq!(p.next_index(), None);
        assert_eq!(p.prev_index(), Some(0));
        assert_eq!(Playlist::new(vec![t(1)], 9, false, true).index, 0);
    }
}
