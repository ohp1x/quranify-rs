//! Mesin pemutar terpadu (mpv atau cadangan).

use anyhow::{anyhow, Result};

use super::backends::{detect_backend, install_hints, BackendInfo};
use super::fallback::FallbackSession;
use super::mpv::MpvSession;
use super::sources::{assert_playable, is_quranify_media_url};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayState {
    Idle,
    Playing,
    Paused,
    Stopped,
    Error,
}

impl PlayState {
    pub fn label(self) -> &'static str {
        match self {
            PlayState::Idle => "siap",
            PlayState::Playing => "memutar",
            PlayState::Paused => "jeda",
            PlayState::Stopped => "berhenti",
            PlayState::Error => "galat",
        }
    }
}

#[derive(Debug, Clone)]
pub struct PlaybackStatus {
    pub state: PlayState,
    pub position: Option<f64>,
    pub duration: Option<f64>,
    pub volume: u8,
    pub backend: Option<String>,
    pub error: Option<String>,
}

enum Session {
    Mpv(Box<MpvSession>),
    Fallback(FallbackSession),
}

/// Header HTTP seperti pemutar web Quranify (hanya untuk aliran mereka).
pub fn quranify_headers() -> Vec<String> {
    vec![
        "Referer: https://quranify.pro/en".into(),
        "Origin: https://quranify.pro".into(),
    ]
}

pub struct Engine {
    pub ao: Option<String>,
    pub volume: u8,
    pub backend: Option<BackendInfo>,
    session: Option<Session>,
    source: Option<String>,
    error: Option<String>,
    stopped: bool,
}

impl Engine {
    pub fn new(preferred: Option<&str>, ao: Option<String>, volume: u8) -> Self {
        Self {
            ao,
            volume: volume.min(100),
            backend: detect_backend(preferred),
            session: None,
            source: None,
            error: None,
            stopped: true,
        }
    }

    pub fn available(&self) -> bool {
        self.backend.is_some()
    }

    fn ensure(&mut self, need_mpv: bool) -> Result<&mut Session> {
        if need_mpv && self.backend.as_ref().map(|b| b.kind != "mpv").unwrap_or(true) {
            self.backend = Some(detect_backend(Some("mpv")).ok_or_else(|| {
                anyhow!(
                    "Aliran Quranify membutuhkan mpv (cache di memori, tanpa simpan ke disk).\n{}",
                    install_hints()
                )
            })?);
            self.session = None;
        }
        let alive = match self.session.as_mut() {
            Some(Session::Mpv(m)) => m.alive(),
            Some(Session::Fallback(_)) => true,
            None => false,
        };
        if !alive {
            self.session = None;
            let b = self.backend.clone().ok_or_else(|| anyhow!(install_hints()))?;
            let path = b.path.to_string_lossy().into_owned();
            self.session = Some(if b.kind == "mpv" {
                Session::Mpv(Box::new(MpvSession::start(
                    &path,
                    self.ao.as_deref(),
                    self.volume,
                )?))
            } else {
                Session::Fallback(FallbackSession::new(&b.kind, &path, self.volume))
            });
        }
        Ok(self.session.as_mut().expect("sesi"))
    }

    /// Putar media. URL Quranify hanya boleh dengan `allow_quranify_stream`
    /// dan selalu lewat mpv (cache memori, tanpa rekam ke disk).
    pub fn play(&mut self, media: &str, start: Option<f64>, allow_quranify_stream: bool) -> Result<()> {
        assert_playable(media, allow_quranify_stream)?;
        let is_qf = is_quranify_media_url(media);
        let headers = if is_qf { quranify_headers() } else { Vec::new() };
        let r = match self.ensure(is_qf)? {
            Session::Mpv(m) => m.load(media, &headers, start),
            Session::Fallback(f) => {
                if is_qf {
                    Err(anyhow!("Aliran Quranify hanya didukung lewat mpv."))
                } else {
                    f.load(media, start)
                }
            }
        };
        match r {
            Ok(()) => {
                self.source = Some(media.into());
                self.error = None;
                self.stopped = false;
                Ok(())
            }
            Err(e) => {
                self.error = Some(e.to_string());
                Err(e)
            }
        }
    }

    pub fn toggle_pause(&mut self) {
        if self.stopped {
            return;
        }
        let r = match self.session.as_mut() {
            Some(Session::Mpv(m)) => m.toggle_pause(),
            Some(Session::Fallback(f)) => f.toggle_pause(),
            None => Ok(()),
        };
        if let Err(e) = r {
            self.error = Some(e.to_string());
        }
    }

    pub fn set_pause(&mut self, p: bool) {
        if let Some(Session::Mpv(m)) = self.session.as_mut() {
            let _ = m.set_pause(p);
        }
    }

    pub fn seek(&mut self, secs: f64) {
        if self.stopped {
            return;
        }
        let _ = match self.session.as_mut() {
            Some(Session::Mpv(m)) => m.seek_relative(secs),
            Some(Session::Fallback(f)) => f.seek_relative(secs),
            None => Ok(()),
        };
    }

    pub fn seek_absolute(&mut self, secs: f64) {
        if let Some(Session::Mpv(m)) = self.session.as_mut() {
            let _ = m.seek_absolute(secs);
        }
    }

    pub fn set_volume(&mut self, v: i32) {
        self.volume = v.clamp(0, 100) as u8;
        let vol = self.volume;
        let _ = match self.session.as_mut() {
            Some(Session::Mpv(m)) => m.set_volume(vol),
            Some(Session::Fallback(f)) => f.set_volume(vol),
            None => Ok(()),
        };
    }

    pub fn adjust_volume(&mut self, d: i32) {
        self.set_volume(self.volume as i32 + d);
    }

    pub fn stop(&mut self) {
        self.stopped = true;
        match self.session.as_mut() {
            Some(Session::Mpv(m)) => {
                let _ = m.stop();
            }
            Some(Session::Fallback(f)) => f.kill(),
            None => {}
        }
    }

    pub fn is_eof(&mut self) -> bool {
        if self.stopped {
            return false;
        }
        match self.session.as_mut() {
            Some(Session::Mpv(m)) => m.eof(),
            Some(Session::Fallback(f)) => f.eof(),
            None => false,
        }
    }

    pub fn source(&self) -> Option<&str> {
        self.source.as_deref()
    }

    /// Nilai `cache-on-disk` mpv yang aktif (None jika bukan mpv).
    pub fn mpv_cache_on_disk(&mut self) -> Option<bool> {
        match self.session.as_mut() {
            Some(Session::Mpv(m)) => m.cache_on_disk(),
            _ => None,
        }
    }

    pub fn status(&mut self) -> PlaybackStatus {
        let backend = self.backend.as_ref().map(|b| b.kind.clone());
        let volume = self.volume;
        if self.backend.is_none() {
            return PlaybackStatus {
                state: PlayState::Error,
                position: None,
                duration: None,
                volume,
                backend,
                error: Some(install_hints()),
            };
        }
        if let Some(e) = &self.error {
            return PlaybackStatus {
                state: PlayState::Error,
                position: None,
                duration: None,
                volume,
                backend,
                error: Some(e.clone()),
            };
        }
        if self.stopped || self.session.is_none() {
            return PlaybackStatus {
                state: if self.source.is_some() {
                    PlayState::Stopped
                } else {
                    PlayState::Idle
                },
                position: None,
                duration: None,
                volume,
                backend,
                error: None,
            };
        }
        let (paused, pos, dur, eof) = match self.session.as_mut().unwrap() {
            Session::Mpv(m) => (m.paused(), m.position(), m.duration(), false),
            Session::Fallback(f) => (f.paused(), f.position(), None, f.eof()),
        };
        let state = if eof {
            PlayState::Stopped
        } else if paused {
            PlayState::Paused
        } else {
            PlayState::Playing
        };
        PlaybackStatus {
            state,
            position: pos,
            duration: dur,
            volume,
            backend,
            error: None,
        }
    }

    pub fn close(&mut self) {
        self.session = None;
        self.stopped = true;
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.close();
    }
}
