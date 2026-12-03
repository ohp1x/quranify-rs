//! Deteksi backend pemutar dan penyusunan perintah.

use std::path::PathBuf;

pub const PREFERRED_ORDER: &[&str] = &["mpv", "ffplay", "mpg123", "vlc"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendInfo {
    pub kind: String,
    pub binary: String,
    pub path: PathBuf,
}

fn binaries(kind: &str) -> &'static [&'static str] {
    match kind {
        "mpv" => &["mpv"],
        "ffplay" => &["ffplay"],
        "mpg123" => &["mpg123"],
        "vlc" => &["vlc", "cvlc"],
        _ => &[],
    }
}

/// `which` sederhana: cari di PATH (Windows: + .exe/.com/.bat).
pub fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".EXE;.COM;.BAT;.CMD".into())
            .split(';')
            .map(|s| s.to_lowercase())
            .chain(std::iter::once(String::new()))
            .collect()
    } else {
        vec![String::new()]
    };
    for dir in std::env::split_paths(&path) {
        for ext in &exts {
            let cand = dir.join(format!("{name}{ext}"));
            if cand.is_file() {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    if let Ok(m) = cand.metadata() {
                        if m.permissions().mode() & 0o111 == 0 {
                            continue;
                        }
                    }
                }
                return Some(cand);
            }
        }
    }
    None
}

pub fn detect_all() -> Vec<BackendInfo> {
    let mut out = Vec::new();
    for kind in PREFERRED_ORDER {
        for bin in binaries(kind) {
            if let Some(p) = which(bin) {
                out.push(BackendInfo {
                    kind: kind.to_string(),
                    binary: bin.to_string(),
                    path: p,
                });
                break;
            }
        }
    }
    out
}

/// Backend terbaik, atau yang diminta jika tersedia.
pub fn detect_backend(preferred: Option<&str>) -> Option<BackendInfo> {
    let found = detect_all();
    match preferred {
        Some(p) => {
            let want = p.trim().to_lowercase();
            found.into_iter().find(|b| b.kind == want || b.binary == want)
        }
        None => found.into_iter().next(),
    }
}

pub fn os_name() -> &'static str {
    if let Ok(fake) = std::env::var("QURANIFY_FAKE_OS") {
        return match fake.as_str() {
            "Darwin" => "Darwin",
            "Windows" => "Windows",
            _ => "Linux",
        };
    }
    if cfg!(target_os = "macos") {
        "Darwin"
    } else if cfg!(windows) {
        "Windows"
    } else {
        "Linux"
    }
}

pub fn install_hint(kind: &str, os: &str) -> &'static str {
    match (kind, os) {
        ("mpv", "Darwin") => "brew install mpv",
        ("mpv", "Windows") => "choco install mpv     # atau: scoop install mpv / winget install mpv",
        ("mpv", _) => "sudo apt install mpv    # atau: sudo dnf install mpv / pacman -S mpv",
        ("ffplay", "Darwin") => "brew install ffmpeg",
        ("ffplay", "Windows") => "choco install ffmpeg  # atau: scoop install ffmpeg",
        ("ffplay", _) => "sudo apt install ffmpeg",
        ("mpg123", "Darwin") => "brew install mpg123",
        ("mpg123", "Windows") => "choco install mpg123  # atau: scoop install mpg123",
        ("mpg123", _) => "sudo apt install mpg123",
        ("vlc", "Darwin") => "brew install --cask vlc",
        ("vlc", "Windows") => "choco install vlc     # atau: scoop install vlc",
        ("vlc", _) => "sudo apt install vlc",
        _ => "",
    }
}

/// Petunjuk pemasangan per OS jika tidak ada backend.
pub fn install_hints() -> String {
    let os = os_name();
    let mut lines = vec![
        "Tidak ada pemutar yang terdeteksi (mpv, ffplay, mpg123, atau vlc).".to_string(),
        "Pasang salah satu backend berikut, lalu jalankan perintah lagi.".to_string(),
        String::new(),
    ];
    for (kind, title) in [
        (
            "mpv",
            "mpv (disarankan, kontrol jeda/seek/volume penuh lewat JSON IPC; wajib untuk aliran Quranify):",
        ),
        ("ffplay", "ffplay (bagian dari ffmpeg; jeda terbatas):"),
        ("mpg123", "mpg123:"),
        ("vlc", "vlc:"),
    ] {
        lines.push(title.to_string());
        lines.push(format!("  macOS:   {}", install_hint(kind, "Darwin")));
        lines.push(format!("  Ubuntu:  {}", install_hint(kind, "Linux")));
        lines.push(format!("  Windows: {}", install_hint(kind, "Windows")));
        lines.push(String::new());
    }
    let label = match os {
        "Darwin" => "macOS",
        "Windows" => "Windows",
        _ => "Ubuntu/Linux",
    };
    lines.push(format!(
        "Sistem terdeteksi: {label}. Perintah yang disarankan: {}",
        install_hint("mpv", os)
    ));
    lines.join("\n")
}

/// Argumen mpv (mode idle + JSON IPC). Cache hanya di memori; tanpa
/// `--stream-record`; tidak menulis watch-later.
pub fn build_mpv_command(binary: &str, ipc_path: &str, ao: Option<&str>, volume: u8) -> Vec<String> {
    let mut cmd = vec![
        binary.to_string(),
        "--no-video".into(),
        "--really-quiet".into(),
        "--no-terminal".into(),
        "--no-input-default-bindings".into(),
        // tombol media/Now Playing ditangani Quranify sendiri (macOS/Windows)
        "--input-media-keys=no".into(),
        "--keep-open=no".into(),
        "--idle=yes".into(),
        format!("--input-ipc-server={ipc_path}"),
        format!("--volume={}", volume.min(100)),
        // aliran saja: cache memori, jangan tulis ke disk
        "--cache=yes".into(),
        "--cache-on-disk=no".into(),
        "--demuxer-max-bytes=32MiB".into(),
        "--demuxer-max-back-bytes=8MiB".into(),
        "--stream-record=".into(),
        "--save-position-on-quit=no".into(),
        "--resume-playback=no".into(),
    ];
    if let Some(ao) = ao {
        cmd.push(format!("--ao={ao}"));
    }
    cmd
}

pub fn build_ffplay_command(binary: &str, media: &str, volume: u8, start: Option<f64>) -> Vec<String> {
    let mut cmd = vec![
        binary.to_string(),
        "-nodisp".into(),
        "-autoexit".into(),
        "-loglevel".into(),
        "quiet".into(),
        "-nostats".into(),
        "-volume".into(),
        volume.min(100).to_string(),
    ];
    if let Some(s) = start.filter(|s| *s > 0.0) {
        cmd.extend(["-ss".into(), format!("{s:.1}")]);
    }
    cmd.push(media.into());
    cmd
}

pub fn build_mpg123_command(binary: &str, media: &str, volume: u8, start: Option<f64>) -> Vec<String> {
    let scale = (32768.0 * (volume.min(100) as f64 / 100.0)) as u32;
    let mut cmd = vec![binary.to_string(), "-q".into(), "-f".into(), scale.to_string()];
    if let Some(s) = start.filter(|s| *s > 0.0) {
        cmd.extend(["-k".into(), ((s * 38.28) as u64).to_string()]);
    }
    cmd.push(media.into());
    cmd
}

pub fn build_vlc_command(binary: &str, media: &str, volume: u8, start: Option<f64>) -> Vec<String> {
    let vol = (256.0 * (volume.min(100) as f64 / 100.0)) as u32;
    let mut cmd = vec![
        binary.to_string(),
        "--intf".into(),
        "dummy".into(),
        "--play-and-exit".into(),
        "--no-video".into(),
        "--quiet".into(),
        format!("--volume={vol}"),
    ];
    if let Some(s) = start.filter(|s| *s > 0.0) {
        cmd.push(format!("--start-time={}", s as u64));
    }
    cmd.push(media.into());
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mpv_command_is_memory_only() {
        let c = build_mpv_command("mpv", "/tmp/s.sock", Some("null"), 150);
        assert!(c.contains(&"--cache-on-disk=no".to_string()));
        assert!(c.contains(&"--input-media-keys=no".to_string()));
        assert!(c.contains(&"--stream-record=".to_string()));
        assert!(c.contains(&"--volume=100".to_string()));
        assert!(c.contains(&"--ao=null".to_string()));
        assert!(c.contains(&"--input-ipc-server=/tmp/s.sock".to_string()));
        assert!(!c
            .iter()
            .any(|a| a.starts_with("--stream-record=") && a.len() > 16));
    }

    #[test]
    fn fallback_commands() {
        let f = build_ffplay_command("ffplay", "a.mp3", 70, Some(12.0));
        assert_eq!(&f[f.len() - 3..], ["-ss", "12.0", "a.mp3"]);
        let m = build_mpg123_command("mpg123", "a.mp3", 50, None);
        assert_eq!(m[3], "16384");
        let v = build_vlc_command("vlc", "a.mp3", 100, Some(3.0));
        assert!(v.contains(&"--volume=256".to_string()));
        assert!(v.contains(&"--start-time=3".to_string()));
    }

    #[test]
    fn hints_cover_all_os() {
        let h = install_hints();
        assert!(h.contains("brew install mpv"));
        assert!(h.contains("sudo apt install mpv"));
        assert!(h.contains("choco install mpv"));
    }
}
