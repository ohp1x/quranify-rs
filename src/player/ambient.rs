//! Pilihan suara latar dan sesi mpv yang mengulang satu berkas audio.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{anyhow, ensure, Context, Result};
use tempfile::NamedTempFile;

use super::mpv::MpvSession;

pub const DEFAULT_VOLUME: u8 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Preset {
    Rain,
    River,
    Campfire,
}

impl Preset {
    pub const ALL: [Self; 3] = [Self::Rain, Self::River, Self::Campfire];

    pub fn label(self, indonesian: bool) -> &'static str {
        match (self, indonesian) {
            (Self::Rain, true) => "Hujan",
            (Self::Rain, false) => "Rain",
            (Self::River, true) => "Sungai",
            (Self::River, false) => "River",
            (Self::Campfire, true) => "Api unggun",
            (Self::Campfire, false) => "Campfire",
        }
    }

    fn audio(self) -> &'static [u8] {
        match self {
            Self::Rain => include_bytes!("../../data/ambient/rain.opus"),
            Self::River => include_bytes!("../../data/ambient/river.opus"),
            Self::Campfire => include_bytes!("../../data/ambient/campfire.opus"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Preset(Preset),
    File(PathBuf),
}

impl Source {
    pub fn local(path: &Path) -> Result<Self> {
        let path = path
            .canonicalize()
            .with_context(|| format!("Berkas tidak dapat dibuka: {}", path.display()))?;
        ensure!(path.is_file(), "Pilih berkas audio: {}", path.display());
        // mpv accepts a UTF-8 path in its JSON IPC messages.
        ensure!(path.to_str().is_some(), "Jalur berkas harus memakai UTF-8.");
        Ok(Self::File(path))
    }

    pub fn label(&self, indonesian: bool) -> String {
        match self {
            Self::Preset(preset) => preset.label(indonesian).into(),
            Self::File(path) => path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned(),
        }
    }
}

struct Playback {
    session: MpvSession,
    // Keep the bundled audio available until mpv has shut down.
    _file: Option<NamedTempFile>,
    next_check: Instant,
}

impl Playback {
    fn start(
        source: &Source,
        binary: &str,
        ao: Option<&str>,
        volume: u8,
        paused: bool,
        muted: bool,
    ) -> Result<Self> {
        let mut file = None;
        let path = match source {
            Source::Preset(preset) => {
                let mut audio = tempfile::Builder::new().suffix(".opus").tempfile()?;
                audio.write_all(preset.audio())?;
                file.insert(audio).path()
            }
            Source::File(path) => path,
        };
        let path = path
            .to_str()
            .ok_or_else(|| anyhow!("Jalur berkas harus memakai UTF-8."))?;
        let mut session = MpvSession::start_ambient(binary, ao, volume)?;
        session.set_mute(muted)?;
        session.load_with_pause(path, &[], None, paused)?;
        Ok(Self {
            session,
            _file: file,
            next_check: Instant::now() + Duration::from_millis(750),
        })
    }
}

pub(super) struct Ambient {
    pub source: Option<Source>,
    pub volume: u8,
    error: Option<String>,
    playback: Option<Playback>,
}

impl Ambient {
    pub fn new() -> Self {
        Self {
            source: None,
            volume: DEFAULT_VOLUME,
            error: None,
            playback: None,
        }
    }

    pub fn set_source(&mut self, source: Option<Source>) {
        if self.source != source {
            self.playback = None;
            self.source = source;
        }
        self.error = None;
    }

    pub fn start(&mut self, binary: &str, ao: Option<&str>, paused: bool, muted: bool) {
        if let Some(source) = self.source.as_ref().filter(|_| self.playback.is_none()) {
            match Playback::start(source, binary, ao, self.volume, paused, muted) {
                Ok(playback) => self.playback = Some(playback),
                Err(error) => self.fail(format!("{error:#}")),
            }
        }
    }

    pub fn is_running(&self) -> bool {
        self.playback.is_some()
    }

    pub fn set_volume(&mut self, volume: u8) {
        self.volume = volume;
        self.control(|session| session.set_volume(volume));
    }

    pub fn set_pause(&mut self, paused: bool) {
        self.control(|session| session.set_pause(paused));
    }

    pub fn set_mute(&mut self, muted: bool) {
        self.control(|session| session.set_mute(muted));
    }

    fn control(&mut self, cmd: impl FnOnce(&mut MpvSession) -> Result<()>) {
        if let Some(playback) = self.playback.as_mut() {
            if let Err(error) = cmd(&mut playback.session) {
                self.fail(format!("{error:#}"));
            }
        }
    }

    pub fn poll(&mut self) {
        if let Some(playback) = self.playback.as_mut().filter(|p| Instant::now() >= p.next_check) {
            playback.next_check = Instant::now() + Duration::from_secs(1);
            if !playback.session.alive() || playback.session.get("audio-params").is_none() {
                self.fail("mpv tidak dapat memutar audio latar.".into());
            }
        }
    }

    fn fail(&mut self, error: String) {
        self.playback = None;
        self.source = None;
        self.error = Some(error);
    }

    pub fn take_error(&mut self) -> Option<String> {
        self.error.take()
    }

    pub fn stop(&mut self) {
        self.playback = None;
    }
}
