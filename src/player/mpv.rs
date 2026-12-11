//! mpv session over JSON IPC (UNIX socket / Windows named pipe): pause, seek,
//! volume, position. Synchronous requests: write one JSON line, read the reply
//! with the same `request_id` (other events are ignored).

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};

use super::backends::build_mpv_command;

#[cfg(unix)]
type Stream = std::os::unix::net::UnixStream;
#[cfg(windows)]
type Stream = std::fs::File;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn ipc_path() -> String {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    #[cfg(windows)]
    {
        format!(r"\\.\pipe\quranify-mpv-{pid}-{n}")
    }
    #[cfg(not(windows))]
    {
        std::env::temp_dir()
            .join(format!("quranify-mpv-{pid}-{n}.sock"))
            .to_string_lossy()
            .into_owned()
    }
}

pub struct MpvSession {
    child: Child,
    path: String,
    writer: Stream,
    reader: BufReader<Stream>,
    req: u64,
    pub volume: u8,
    pub muted: bool,
    pub speed: f64,
}

impl MpvSession {
    pub fn start(binary: &str, ao: Option<&str>, volume: u8) -> Result<Self> {
        Self::start_with_options(binary, ao, volume, &[])
    }

    pub(super) fn start_ambient(binary: &str, ao: Option<&str>, volume: u8) -> Result<Self> {
        Self::start_with_options(
            binary,
            ao,
            volume,
            &[
                "--no-config",
                "--loop-file=inf",
                "--access-references=no",
                "--autoload-files=no",
            ],
        )
    }

    fn start_with_options(binary: &str, ao: Option<&str>, volume: u8, options: &[&str]) -> Result<Self> {
        let path = ipc_path();
        #[cfg(unix)]
        let _ = std::fs::remove_file(&path);
        let cmd = build_mpv_command(binary, &path, ao, volume);
        let mut child = Command::new(&cmd[0])
            .args(&cmd[1..])
            .args(options)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| anyhow!("failed to start mpv: {e}"))?;
        let deadline = Instant::now() + Duration::from_secs(8);
        let stream = loop {
            if let Ok(Some(st)) = child.try_wait() {
                bail!("mpv exited too quickly (code {st})");
            }
            match connect(&path) {
                Ok(s) => break s,
                Err(e) if Instant::now() > deadline => {
                    let _ = child.kill();
                    let _ = child.wait();
                    #[cfg(unix)]
                    let _ = std::fs::remove_file(&path);
                    bail!("mpv IPC socket not ready: {e}");
                }
                Err(_) => std::thread::sleep(Duration::from_millis(50)),
            }
        };
        #[cfg(unix)]
        {
            stream.set_read_timeout(Some(Duration::from_millis(2000)))?;
        }
        let reader = BufReader::new(stream.try_clone()?);
        #[allow(unused_mut)]
        let mut session = Self {
            child,
            path,
            writer: stream,
            reader,
            req: 0,
            volume: volume.min(100),
            muted: false,
            speed: 1.0,
        };
        // mpv ≥ 0.38 on Windows has its own SMTC; turn it off so it does not double up with
        // Quranify's media controls. Unknown option on older mpv → ignore the error
        // (cannot be passed as an argument, since an unknown option makes mpv fail to start).
        #[cfg(windows)]
        let _ = session.send(json!(["set_property", "media-controls", "no"]));
        Ok(session)
    }

    pub fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Send a command and wait for the reply with the same `request_id`.
    pub fn send(&mut self, command: Value) -> Result<Value> {
        self.req += 1;
        let id = self.req;
        let mut line = serde_json::to_string(&json!({"command": command, "request_id": id}))?;
        line.push('\n');
        self.writer.write_all(line.as_bytes())?;
        self.writer.flush()?;
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut buf = String::new();
        loop {
            buf.clear();
            let n = self.reader.read_line(&mut buf)?;
            if n == 0 {
                bail!("mpv IPC connection closed");
            }
            if let Ok(v) = serde_json::from_str::<Value>(&buf) {
                if v.get("request_id").and_then(Value::as_u64) == Some(id) {
                    return Ok(v);
                }
            }
            if Instant::now() > deadline {
                bail!("mpv did not respond (timeout)");
            }
        }
    }

    fn ok(&mut self, command: Value) -> Result<()> {
        let r = self.send(command)?;
        match r.get("error").and_then(Value::as_str) {
            None | Some("success") => Ok(()),
            Some(e) => Err(anyhow!("mpv: {e}")),
        }
    }

    pub fn get(&mut self, name: &str) -> Option<Value> {
        let r = self.send(json!(["get_property", name])).ok()?;
        if r.get("error").and_then(Value::as_str) == Some("success") {
            r.get("data").cloned()
        } else {
            None
        }
    }

    /// Load media (replacing what is playing). HTTP headers only for
    /// Quranify streams (Referer/Origin like the web player).
    pub fn load(&mut self, media: &str, headers: &[String], start: Option<f64>) -> Result<()> {
        self.load_with_pause(media, headers, start, false)
    }

    pub(super) fn load_with_pause(
        &mut self,
        media: &str,
        headers: &[String],
        start: Option<f64>,
        paused: bool,
    ) -> Result<()> {
        if paused {
            self.set_pause(true)?;
        }
        self.ok(json!(["set_property", "http-header-fields", headers]))?;
        self.ok(json!(["loadfile", media, "replace"]))?;
        if !paused {
            self.set_pause(false)?;
        }
        if let Some(s) = start.filter(|s| *s > 0.0) {
            std::thread::sleep(Duration::from_millis(150));
            let _ = self.ok(json!(["seek", s, "absolute"]));
        }
        let v = self.volume;
        self.ok(json!(["set_property", "volume", v]))?;
        let (m, sp) = (self.muted, self.speed);
        let _ = self.ok(json!(["set_property", "mute", m]));
        let _ = self.ok(json!(["set_property", "speed", sp]));
        Ok(())
    }

    pub fn toggle_pause(&mut self) -> Result<()> {
        self.ok(json!(["cycle", "pause"]))
    }
    pub fn set_pause(&mut self, p: bool) -> Result<()> {
        self.ok(json!(["set_property", "pause", p]))
    }
    pub fn seek_relative(&mut self, s: f64) -> Result<()> {
        self.ok(json!(["seek", s, "relative"]))
    }
    pub fn seek_absolute(&mut self, s: f64) -> Result<()> {
        self.ok(json!(["seek", s, "absolute"]))
    }
    pub fn set_volume(&mut self, v: u8) -> Result<()> {
        self.volume = v.min(100);
        let v = self.volume;
        self.ok(json!(["set_property", "volume", v]))
    }
    pub fn set_mute(&mut self, m: bool) -> Result<()> {
        self.muted = m;
        self.ok(json!(["set_property", "mute", m]))
    }
    /// Playback speed (mpv `speed` property; mpv preserves the pitch).
    pub fn set_speed(&mut self, s: f64) -> Result<()> {
        self.speed = s;
        self.ok(json!(["set_property", "speed", s]))
    }
    pub fn stop(&mut self) -> Result<()> {
        self.ok(json!(["stop"]))
    }
    /// Waiting for cache/network (the stream is not buffered enough yet).
    pub fn buffering(&mut self) -> bool {
        self.get("paused-for-cache")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }

    pub fn position(&mut self) -> Option<f64> {
        self.get("time-pos").and_then(|v| v.as_f64())
    }
    pub fn duration(&mut self) -> Option<f64> {
        self.get("duration").and_then(|v| v.as_f64())
    }
    pub fn paused(&mut self) -> bool {
        self.get("pause").and_then(|v| v.as_bool()).unwrap_or(false)
    }

    /// Finished: process died, `eof-reached`, or idle with no file.
    pub fn eof(&mut self) -> bool {
        if !self.alive() {
            return true;
        }
        if self.get("eof-reached").and_then(|v| v.as_bool()) == Some(true) {
            return true;
        }
        let idle = self.get("idle-active").and_then(|v| v.as_bool()) == Some(true);
        let path = self.get("path");
        idle && path
            .map(|p| p.is_null() || p.as_str() == Some(""))
            .unwrap_or(true)
    }

    /// Active cache option (for verification: nothing is written to disk).
    pub fn cache_on_disk(&mut self) -> Option<bool> {
        self.get("cache-on-disk").and_then(|v| v.as_bool())
    }
}

impl Drop for MpvSession {
    fn drop(&mut self) {
        if self.alive() {
            let _ = self.writer.write_all(b"{\"command\":[\"quit\"]}\n");
            let deadline = Instant::now() + Duration::from_millis(800);
            while Instant::now() < deadline {
                if !self.alive() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
        #[cfg(unix)]
        let _ = std::fs::remove_file(&self.path);
        let _ = &self.path;
    }
}

#[cfg(unix)]
fn connect(path: &str) -> std::io::Result<Stream> {
    std::os::unix::net::UnixStream::connect(path)
}

#[cfg(windows)]
fn connect(path: &str) -> std::io::Result<Stream> {
    std::fs::OpenOptions::new().read(true).write(true).open(path)
}
