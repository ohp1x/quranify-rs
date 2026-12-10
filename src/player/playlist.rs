//! Playlist: repeat surah, continuous play, next/previous.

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

    /// Index after EOF (None = stop).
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

    /// Append tracks to the end of the queue; returns how many were added.
    pub fn append(&mut self, tracks: Vec<Track>) -> usize {
        let n = tracks.len();
        self.tracks.extend(tracks);
        n
    }

    /// Remove track `i`; the active index shifts with it. `true` if the removed track was active.
    pub fn remove(&mut self, i: usize) -> bool {
        if i >= self.tracks.len() {
            return false;
        }
        self.tracks.remove(i);
        let was_current = i == self.index;
        if i < self.index {
            self.index -= 1;
        }
        self.index = self.index.min(self.tracks.len().saturating_sub(1));
        was_current
    }

    /// Move track `i` by `delta` (−1 up, +1 down). Returns the new index.
    pub fn move_item(&mut self, i: usize, delta: i32) -> Option<usize> {
        let len = self.tracks.len();
        if i >= len {
            return None;
        }
        let j = (i as i64 + delta as i64).clamp(0, len as i64 - 1) as usize;
        if j == i {
            return Some(i);
        }
        let t = self.tracks.remove(i);
        self.tracks.insert(j, t);
        if self.index == i {
            self.index = j;
        } else if i < self.index && j >= self.index {
            self.index -= 1;
        } else if i > self.index && j <= self.index {
            self.index += 1;
        }
        Some(j)
    }

    /// Shuffle the tracks after the active one (deterministic from `seed`).
    pub fn shuffle_upcoming(&mut self, seed: u64) {
        let start = (self.index + 1).min(self.tracks.len());
        let rest = &mut self.tracks[start..];
        let mut x = seed | 1;
        for i in (1..rest.len()).rev() {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            rest.swap(i, (x % (i as u64 + 1)) as usize);
        }
    }

    pub fn prev_index(&self) -> Option<usize> {
        if self.tracks.is_empty() {
            None
        } else {
            Some(self.index.saturating_sub(1))
        }
    }
}

/// Drives the `Engine` according to the playlist.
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

    /// Call when the engine reports EOF: repeat or advance depending on the mode.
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

    #[test]
    fn queue_edit_keeps_current() {
        let mut p = Playlist::new(vec![t(1), t(2), t(3), t(4)], 1, false, true);
        assert_eq!(p.append(vec![t(5)]), 1);
        assert_eq!(p.tracks.len(), 5);
        assert_eq!(p.move_item(3, -1), Some(2));
        assert_eq!(p.current().unwrap().surah, 2);
        assert_eq!(p.move_item(0, 1), Some(1));
        assert_eq!(p.index, 0);
        assert_eq!(p.current().unwrap().surah, 2);
        assert!(!p.remove(4));
        assert!(p.remove(0));
        assert_eq!(p.tracks.len(), 3);
        p.index = 0;
        p.shuffle_upcoming(42);
        assert_eq!(p.tracks.len(), 3);
        assert_eq!(p.current().unwrap().surah, 1);
    }
}
