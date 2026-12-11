//! Audio player: mpv (JSON IPC) with ffplay/mpg123/vlc fallbacks.

pub mod ambient;
pub mod backends;
pub mod engine;
pub mod fallback;
pub(crate) mod local_audio;
pub mod media;
pub mod mpv;
pub mod playlist;
pub mod sources;

/// `mm:ss` (or `h:mm:ss`).
pub fn fmt_time(secs: Option<f64>) -> String {
    let Some(s) = secs.filter(|s| s.is_finite() && *s >= 0.0) else {
        return "--:--".into();
    };
    let s = s as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

/// Text progress bar.
pub fn progress_bar(pos: Option<f64>, dur: Option<f64>, width: usize) -> String {
    let frac = match (pos, dur) {
        (Some(p), Some(d)) if d > 0.0 => (p / d).clamp(0.0, 1.0),
        _ => 0.0,
    };
    let filled = (frac * width as f64).round() as usize;
    format!(
        "{}{}",
        "█".repeat(filled),
        "░".repeat(width.saturating_sub(filled))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_and_bar() {
        assert_eq!(fmt_time(Some(65.4)), "01:05");
        assert_eq!(fmt_time(Some(3725.0)), "1:02:05");
        assert_eq!(fmt_time(None), "--:--");
        assert_eq!(progress_bar(Some(5.0), Some(10.0), 10), "█████░░░░░");
        assert_eq!(progress_bar(None, None, 4), "░░░░");
    }
}
