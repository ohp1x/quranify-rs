//! Unified player engine (mpv or a fallback).

use anyhow::{anyhow, Result};

use super::ambient::{Ambient, Source as AmbientSource};
use super::backends::{detect_backend, install_hints, BackendInfo};
use super::fallback::FallbackSession;
use super::mpv::MpvSession;
use super::sources::{assert_playable, host_of};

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
            PlayState::Idle => "ready",
            PlayState::Playing => "playing",
            PlayState::Paused => "paused",
            PlayState::Stopped => "stopped",
            PlayState::Error => "error",
        }
    }
}

#[derive(Debug, Clone)]
pub struct PlaybackStatus {
    pub state: PlayState,
    pub position: Option<f64>,
    pub duration: Option<f64>,
    pub volume: u8,
    /// Muted (the volume is kept, the sound is off).
    pub muted: bool,
    /// Playback speed (1.0 = normal).
    pub speed: f64,
    /// The stream is filling its cache (mpv `paused-for-cache`).
    pub buffering: bool,
    pub backend: Option<String>,
    pub error: Option<String>,
}

impl PlaybackStatus {
    /// Empty status (no session yet), also used by tests/screenshots.
    pub fn idle(volume: u8) -> Self {
        PlaybackStatus {
            state: PlayState::Idle,
            position: None,
            duration: None,
            volume,
            muted: false,
            speed: 1.0,
            buffering: false,
            backend: None,
            error: None,
        }
    }
}

enum Session {
    Mpv(Box<MpvSession>),
    Fallback(FallbackSession),
}

/// HTTP headers like the Quranify web player (only for their streams).
pub fn quranify_headers() -> Vec<String> {
    vec![
        "Referer: https://quranify.pro/en".into(),
        "Origin: https://quranify.pro".into(),
    ]
}

pub struct Engine {
    pub ao: Option<String>,
    pub volume: u8,
    pub muted: bool,
    pub speed: f64,
    pub backend: Option<BackendInfo>,
    session: Option<Session>,
    ambient: Ambient,
    source: Option<String>,
    error: Option<String>,
    stopped: bool,
}

impl Engine {
    pub fn new(preferred: Option<&str>, ao: Option<String>, volume: u8) -> Self {
        Self {
            ao,
            volume: volume.min(100),
            muted: false,
            speed: 1.0,
            backend: detect_backend(preferred),
            session: None,
            ambient: Ambient::new(),
            source: None,
            error: None,
            stopped: true,
        }
    }

    pub fn available(&self) -> bool {
        self.backend.is_some()
    }

    pub fn ambient_source(&self) -> Option<&AmbientSource> {
        self.ambient.source.as_ref()
    }

    pub fn ambient_volume(&self) -> u8 {
        self.ambient.volume
    }

    pub fn set_ambient_volume(&mut self, volume: i32) {
        self.ambient.set_volume(volume.clamp(0, 100) as u8);
    }

    pub fn set_ambient(&mut self, source: Option<AmbientSource>) -> Result<()> {
        if source.is_some() && !self.supports_speed() {
            return Err(anyhow!("Background sounds need the mpv backend."));
        }
        self.ambient.set_source(source);
        if !self.stopped
            && self.error.is_none()
            && self.ambient.source.is_some()
            && !self.ambient.is_running()
        {
            if let Some(Session::Mpv(session)) = self.session.as_mut() {
                let paused = session.paused();
                self.start_ambient(paused);
            }
        }
        Ok(())
    }

    pub fn take_ambient_error(&mut self) -> Option<String> {
        self.ambient.take_error()
    }

    fn start_ambient(&mut self, paused: bool) {
        if let Some(backend) = self.backend.as_ref().filter(|b| b.kind == "mpv") {
            self.ambient.start(
                &backend.path.to_string_lossy(),
                self.ao.as_deref(),
                paused,
                self.muted,
            );
        }
    }

    fn ensure(&mut self, need_mpv: bool) -> Result<&mut Session> {
        if need_mpv && self.backend.as_ref().map(|b| b.kind != "mpv").unwrap_or(true) {
            self.backend = Some(detect_backend(Some("mpv")).ok_or_else(|| {
                anyhow!(
                    "Quranify streams need mpv (in-memory cache, never saved to disk).\n{}",
                    install_hints()
                )
            })?);
            self.session = None;
        }
        let alive = match self.session.as_mut() {
            Some(Session::Mpv(m)) => m.alive(),
            Some(Session::Fallback(_)) => !need_mpv,
            None => false,
        };
        if !alive {
            self.session = None;
            let b = self.backend.clone().ok_or_else(|| anyhow!(install_hints()))?;
            let path = b.path.to_string_lossy().into_owned();
            self.session = Some(if b.kind == "mpv" {
                let mut m = MpvSession::start(&path, self.ao.as_deref(), self.volume)?;
                m.muted = self.muted;
                m.speed = self.speed;
                Session::Mpv(Box::new(m))
            } else {
                Session::Fallback(FallbackSession::new(&b.kind, &path, self.effective_volume()))
            });
        }
        Ok(self.session.as_mut().expect("sesi"))
    }

    /// Use mpv's memory-only cache for playback authorized as a Quranify stream.
    pub fn play(&mut self, media: &str, start: Option<f64>, allow_quranify_stream: bool) -> Result<()> {
        assert_playable(media, allow_quranify_stream)?;
        let provider_host = host_of(media).is_some_and(|host| {
            matches!(host.as_str(), "quranify.pro" | "quranify.com")
                || host.ends_with(".quranify.pro")
                || host.ends_with(".quranify.com")
        });
        let headers = if provider_host {
            quranify_headers()
        } else {
            Vec::new()
        };
        let r = self
            .ensure(allow_quranify_stream)
            .and_then(|session| match session {
                Session::Mpv(m) => m.load(media, &headers, start),
                Session::Fallback(f) => f.load(media, start),
            });
        match r {
            Ok(()) => {
                self.source = Some(media.into());
                self.error = None;
                self.stopped = false;
                if self.ambient.is_running() {
                    self.ambient.set_pause(false);
                } else {
                    self.start_ambient(false);
                }
                Ok(())
            }
            Err(e) => {
                self.ambient.stop();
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
            Some(Session::Mpv(m)) => {
                if self.ambient.is_running() {
                    let paused = !m.paused();
                    let result = m.set_pause(paused);
                    if result.is_ok() {
                        self.ambient.set_pause(paused);
                    }
                    result
                } else {
                    m.toggle_pause()
                }
            }
            Some(Session::Fallback(f)) => f.toggle_pause(),
            None => Ok(()),
        };
        if let Err(e) = r {
            self.error = Some(e.to_string());
        }
    }

    pub fn set_pause(&mut self, p: bool) {
        if let Some(Session::Mpv(m)) = self.session.as_mut() {
            if m.set_pause(p).is_ok() {
                self.ambient.set_pause(p);
            }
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

    /// The volume the fallback backend actually uses (0 while muted).
    fn effective_volume(&self) -> u8 {
        if self.muted {
            0
        } else {
            self.volume
        }
    }

    pub fn set_volume(&mut self, v: i32) {
        self.volume = v.clamp(0, 100) as u8;
        let vol = self.volume;
        let eff = self.effective_volume();
        let _ = match self.session.as_mut() {
            Some(Session::Mpv(m)) => m.set_volume(vol),
            Some(Session::Fallback(f)) => f.set_volume(eff),
            None => Ok(()),
        };
    }

    /// Mute/unmute. mpv: the `mute` property; fallback: volume 0.
    pub fn set_mute(&mut self, m: bool) {
        self.muted = m;
        let eff = self.effective_volume();
        let _ = match self.session.as_mut() {
            Some(Session::Mpv(s)) => s.set_mute(m),
            Some(Session::Fallback(f)) => f.set_volume(eff),
            None => Ok(()),
        };
        self.ambient.set_mute(m);
    }

    pub fn toggle_mute(&mut self) {
        self.set_mute(!self.muted);
    }

    /// Speed is only supported by mpv.
    pub fn supports_speed(&self) -> bool {
        self.backend.as_ref().is_some_and(|b| b.kind == "mpv")
    }

    pub fn set_speed(&mut self, s: f64) {
        if !self.supports_speed() {
            return;
        }
        self.speed = s.clamp(0.5, 2.0);
        let sp = self.speed;
        if let Some(Session::Mpv(m)) = self.session.as_mut() {
            let _ = m.set_speed(sp);
        }
    }

    /// Pause (not a toggle); used by the sleep timer.
    pub fn pause(&mut self) {
        if self.stopped {
            return;
        }
        if let Some(Session::Fallback(f)) = self.session.as_mut() {
            if !f.paused() {
                let _ = f.toggle_pause();
            }
        } else {
            self.set_pause(true);
        }
    }

    /// Clear the error and re-detect the backend (the "retry" button).
    pub fn reset_error(&mut self) {
        self.error = None;
        if self.backend.is_none() {
            self.backend = detect_backend(None);
        }
    }

    pub fn adjust_volume(&mut self, d: i32) {
        self.set_volume(self.volume as i32 + d);
    }

    pub fn stop(&mut self) {
        self.stopped = true;
        self.ambient.stop();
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

    /// The active mpv `cache-on-disk` value (None if not mpv).
    pub fn mpv_cache_on_disk(&mut self) -> Option<bool> {
        match self.session.as_mut() {
            Some(Session::Mpv(m)) => m.cache_on_disk(),
            _ => None,
        }
    }

    pub fn status(&mut self) -> PlaybackStatus {
        let mut st = PlaybackStatus::idle(self.volume);
        st.backend = self.backend.as_ref().map(|b| b.kind.clone());
        st.muted = self.muted;
        st.speed = self.speed;
        if self.backend.is_none() {
            st.state = PlayState::Error;
            st.error = Some(install_hints());
            return st;
        }
        if let Some(e) = &self.error {
            self.ambient.stop();
            st.state = PlayState::Error;
            st.error = Some(e.clone());
            return st;
        }
        if self.stopped || self.session.is_none() {
            if self.source.is_some() {
                st.state = PlayState::Stopped;
            }
            return st;
        }
        self.ambient.poll();
        let (paused, pos, dur, eof, buffering) = match self.session.as_mut().unwrap() {
            Session::Mpv(m) => {
                let paused = m.paused();
                let pos = m.position();
                let dur = m.duration();
                let buf = !paused && m.buffering();
                (paused, pos, dur, false, buf)
            }
            Session::Fallback(f) => (f.paused(), f.position(), None, f.eof(), false),
        };
        st.state = if eof {
            PlayState::Stopped
        } else if paused {
            PlayState::Paused
        } else {
            PlayState::Playing
        };
        st.position = pos;
        st.duration = dur;
        st.buffering = buffering;
        st
    }

    pub fn close(&mut self) {
        self.ambient.stop();
        self.session = None;
        self.stopped = true;
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.close();
    }
}
