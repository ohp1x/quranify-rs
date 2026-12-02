//! Backend cadangan berbasis proses (ffplay, mpg123, vlc). Jeda lewat
//! SIGSTOP/SIGCONT (Unix); seek/volume dengan menjalankan ulang proses.

use std::process::{Child, Command, Stdio};
use std::time::Instant;

use anyhow::{anyhow, Result};

use super::backends::{build_ffplay_command, build_mpg123_command, build_vlc_command};

pub struct FallbackSession {
    kind: String,
    binary: String,
    child: Option<Child>,
    media: Option<String>,
    started: Option<Instant>,
    offset: f64,
    paused_at: Option<Instant>,
    paused_total: f64,
    pub volume: u8,
}

impl FallbackSession {
    pub fn new(kind: &str, binary: &str, volume: u8) -> Self {
        Self {
            kind: kind.into(),
            binary: binary.into(),
            child: None,
            media: None,
            started: None,
            offset: 0.0,
            paused_at: None,
            paused_total: 0.0,
            volume: volume.min(100),
        }
    }

    fn command(&self, media: &str, start: Option<f64>) -> Vec<String> {
        match self.kind.as_str() {
            "ffplay" => build_ffplay_command(&self.binary, media, self.volume, start),
            "mpg123" => build_mpg123_command(&self.binary, media, self.volume, start),
            _ => build_vlc_command(&self.binary, media, self.volume, start),
        }
    }

    pub fn load(&mut self, media: &str, start: Option<f64>) -> Result<()> {
        self.kill();
        let cmd = self.command(media, start);
        let child = Command::new(&cmd[0])
            .args(&cmd[1..])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| anyhow!("gagal menjalankan {}: {e}", self.kind))?;
        self.child = Some(child);
        self.media = Some(media.into());
        self.started = Some(Instant::now());
        self.offset = start.unwrap_or(0.0).max(0.0);
        self.paused_at = None;
        self.paused_total = 0.0;
        Ok(())
    }

    pub fn alive(&mut self) -> bool {
        self.child
            .as_mut()
            .map(|c| matches!(c.try_wait(), Ok(None)))
            .unwrap_or(false)
    }

    pub fn position(&self) -> Option<f64> {
        let st = self.started?;
        let mut el = st.elapsed().as_secs_f64() - self.paused_total;
        if let Some(p) = self.paused_at {
            el -= p.elapsed().as_secs_f64();
        }
        Some(self.offset + el.max(0.0))
    }

    pub fn paused(&self) -> bool {
        self.paused_at.is_some()
    }

    pub fn toggle_pause(&mut self) -> Result<()> {
        #[cfg(unix)]
        {
            let Some(child) = self.child.as_ref() else {
                return Ok(());
            };
            let pid = child.id().to_string();
            let sig = if self.paused_at.is_some() {
                "-CONT"
            } else {
                "-STOP"
            };
            let _ = Command::new("kill").args([sig, &pid]).status();
            if let Some(p) = self.paused_at.take() {
                self.paused_total += p.elapsed().as_secs_f64();
            } else {
                self.paused_at = Some(Instant::now());
            }
            Ok(())
        }
        #[cfg(not(unix))]
        {
            Err(anyhow!(
                "jeda tidak didukung oleh {} di sistem ini; pakai mpv",
                self.kind
            ))
        }
    }

    pub fn seek_relative(&mut self, s: f64) -> Result<()> {
        let pos = self.position().unwrap_or(0.0);
        if let Some(m) = self.media.clone() {
            self.load(&m, Some((pos + s).max(0.0)))?;
        }
        Ok(())
    }

    pub fn set_volume(&mut self, v: u8) -> Result<()> {
        self.volume = v.min(100);
        let pos = self.position();
        if let Some(m) = self.media.clone() {
            if self.alive() {
                self.load(&m, pos)?;
            }
        }
        Ok(())
    }

    pub fn eof(&mut self) -> bool {
        self.child.is_some() && !self.alive()
    }

    pub fn kill(&mut self) {
        if let Some(mut c) = self.child.take() {
            #[cfg(unix)]
            if self.paused_at.is_some() {
                let _ = Command::new("kill").args(["-CONT", &c.id().to_string()]).status();
            }
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl Drop for FallbackSession {
    fn drop(&mut self) {
        self.kill();
    }
}
