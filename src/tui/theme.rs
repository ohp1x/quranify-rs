//! Tema "Malam Madinah" (hijau–emas) dengan cadangan 256/16 warna dan NO_COLOR.
//!
//! Profil dipilih sekali saat TUI mulai ([`init_from_env`]); bawaan (tes,
//! tangkapan layar) adalah truecolor. Ikon BMP satu sel, dengan cadangan ASCII
//! (`QURANIFY_ICONS=ascii`).

use std::sync::atomic::{AtomicU8, Ordering};

use ratatui::style::{Color, Modifier, Style};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    TrueColor,
    Ansi256,
    Ansi16,
    Mono,
}

impl Profile {
    pub fn label(self) -> &'static str {
        match self {
            Profile::TrueColor => "truecolor",
            Profile::Ansi256 => "256 warna",
            Profile::Ansi16 => "16 warna",
            Profile::Mono => "NO_COLOR",
        }
    }
}

static PROFILE: AtomicU8 = AtomicU8::new(0);
static ASCII: AtomicU8 = AtomicU8::new(0);

pub fn set_profile(p: Profile) {
    PROFILE.store(
        match p {
            Profile::TrueColor => 0,
            Profile::Ansi256 => 1,
            Profile::Ansi16 => 2,
            Profile::Mono => 3,
        },
        Ordering::Relaxed,
    );
}

pub fn profile() -> Profile {
    match PROFILE.load(Ordering::Relaxed) {
        1 => Profile::Ansi256,
        2 => Profile::Ansi16,
        3 => Profile::Mono,
        _ => Profile::TrueColor,
    }
}

pub fn set_ascii(on: bool) {
    ASCII.store(u8::from(on), Ordering::Relaxed);
}

pub fn ascii() -> bool {
    ASCII.load(Ordering::Relaxed) == 1
}

/// Deteksi profil dari variabel lingkungan (murni → mudah dites).
pub fn detect(env: &dyn Fn(&str) -> Option<String>) -> Profile {
    if env("NO_COLOR").is_some_and(|v| !v.is_empty()) {
        return Profile::Mono;
    }
    if let Some(v) = env("QURANIFY_COLORS") {
        match v.trim().to_lowercase().as_str() {
            "truecolor" | "24bit" | "true" => return Profile::TrueColor,
            "256" => return Profile::Ansi256,
            "16" | "8" | "ansi" => return Profile::Ansi16,
            "none" | "0" | "mono" | "off" => return Profile::Mono,
            _ => {}
        }
    }
    let ct = env("COLORTERM").unwrap_or_default().to_lowercase();
    if ct.contains("truecolor") || ct.contains("24bit") {
        return Profile::TrueColor;
    }
    let prog = env("TERM_PROGRAM").unwrap_or_default().to_lowercase();
    if [
        "ghostty",
        "iterm.app",
        "wezterm",
        "vscode",
        "tabby",
        "hyper",
        "rio",
    ]
    .iter()
    .any(|p| prog.contains(p))
    {
        return Profile::TrueColor;
    }
    if env("WT_SESSION").is_some() {
        return Profile::TrueColor;
    }
    let term = env("TERM").unwrap_or_default().to_lowercase();
    if term.contains("ghostty") || term.contains("kitty") || term.contains("direct") {
        return Profile::TrueColor;
    }
    if term.contains("256") {
        return Profile::Ansi256;
    }
    Profile::Ansi16
}

/// Pasang profil + ikon dari lingkungan proses (dipanggil oleh `tui::run`).
pub fn init_from_env() {
    let env = |k: &str| std::env::var(k).ok();
    set_profile(detect(&env));
    set_ascii(
        env("QURANIFY_ICONS")
            .map(|v| v.trim().eq_ignore_ascii_case("ascii"))
            .unwrap_or(false),
    );
}

/// Token warna semantik.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tok {
    Bg0,
    Bg1,
    Bg2,
    Bg3,
    Sel,
    Border,
    Text,
    Text2,
    Dim,
    Acc,
    AccSoft,
    Gold,
    GoldSoft,
    Info,
    Warn,
    Danger,
    Prem,
    OnAcc,
}

fn hex(v: u32) -> Color {
    Color::Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// Warna token sesuai profil. `None` = biarkan warna bawaan terminal.
pub fn color(t: Tok) -> Option<Color> {
    let (rgb, idx): (u32, u8) = match t {
        Tok::Bg0 => (0x0e1411, 233),
        Tok::Bg1 => (0x131b17, 234),
        Tok::Bg2 => (0x1a2420, 235),
        Tok::Bg3 => (0x223029, 236),
        Tok::Sel => (0x1d4a3a, 22),
        Tok::Border => (0x2a3832, 238),
        Tok::Text => (0xe8eee9, 255),
        Tok::Text2 => (0xaab7b0, 145),
        Tok::Dim => (0x7b8b83, 244),
        Tok::Acc => (0x2ec48b, 42),
        Tok::AccSoft => (0x16372c, 236),
        Tok::Gold => (0xe8c06a, 179),
        Tok::GoldSoft => (0x2a2515, 237),
        Tok::Info => (0x6cb6ff, 75),
        Tok::Warn => (0xf0b34a, 215),
        Tok::Danger => (0xf0716b, 203),
        Tok::Prem => (0xc792ea, 176),
        Tok::OnAcc => (0x06150f, 232),
    };
    match profile() {
        Profile::TrueColor => Some(hex(rgb)),
        Profile::Ansi256 => Some(Color::Indexed(idx)),
        Profile::Mono => None,
        Profile::Ansi16 => match t {
            Tok::Bg0 | Tok::Bg1 | Tok::Bg2 | Tok::Bg3 | Tok::AccSoft | Tok::GoldSoft => None,
            Tok::Sel => Some(Color::Green),
            Tok::Border | Tok::Dim => Some(Color::DarkGray),
            Tok::Text => Some(Color::White),
            Tok::Text2 => Some(Color::Gray),
            Tok::Acc => Some(Color::Green),
            Tok::Gold | Tok::Warn => Some(Color::Yellow),
            Tok::Info => Some(Color::Cyan),
            Tok::Danger => Some(Color::Red),
            Tok::Prem => Some(Color::Magenta),
            Tok::OnAcc => Some(Color::Black),
        },
    }
}

// ---------- token tema semantik (siap tema; hanya Malam Madinah dikirim) ----------

/// Satu warna tema dengan cadangan per profil: truecolor, indeks 256, ANSI 16.
/// Pada NO_COLOR semua swatch menjadi `None` (warna bawaan terminal).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Swatch {
    pub rgb: u32,
    pub idx: u8,
    pub ansi: Option<Color>,
}

const fn sw(rgb: u32, idx: u8, ansi: Option<Color>) -> Swatch {
    Swatch { rgb, idx, ansi }
}

impl Swatch {
    pub fn color(self) -> Option<Color> {
        self.color_in(profile())
    }

    /// Warna untuk profil tertentu (murni; mudah dites).
    pub fn color_in(self, p: Profile) -> Option<Color> {
        match p {
            Profile::TrueColor => Some(hex(self.rgb)),
            Profile::Ansi256 => Some(Color::Indexed(self.idx)),
            Profile::Ansi16 => self.ansi,
            Profile::Mono => None,
        }
    }
}

/// Token khusus bilah pemutar (`bar.*`, `pill.*`, `progress.*`, `badge.*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarTokens {
    pub bg: Swatch,
    pub border: Swatch,
    pub shadow: Swatch,
    pub pill_bg: Swatch,
    pub pill_fg: Swatch,
    pub pill_hover: Swatch,
    pub pill_pressed: Swatch,
    pub progress_fill: Swatch,
    pub progress_track: Swatch,
    pub badge_stream_fg: Swatch,
    pub badge_stream_bg: Swatch,
    pub badge_queue_fg: Swatch,
    pub badge_queue_bg: Swatch,
}

/// Tema: token semantik umum + token bilah. Tata letak tidak bergantung tema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    pub app_bg: Swatch,
    pub accent: Swatch,
    pub accent_on: Swatch,
    pub accent2: Swatch,
    pub text_primary: Swatch,
    pub text_secondary: Swatch,
    pub text_dim: Swatch,
    pub danger: Swatch,
    pub danger_on: Swatch,
    pub info: Swatch,
    pub warn: Swatch,
    pub bar: BarTokens,
}

/// Tema bawaan "Malam Madinah".
pub const MALAM_MADINAH: Theme = Theme {
    id: "malam-madinah",
    name: "Malam Madinah",
    app_bg: sw(0x0e1411, 233, None),
    accent: sw(0x2ec48b, 42, Some(Color::Green)),
    accent_on: sw(0x06150f, 232, Some(Color::Black)),
    accent2: sw(0xe8c06a, 179, Some(Color::Yellow)),
    text_primary: sw(0xe8eee9, 255, Some(Color::White)),
    text_secondary: sw(0xaab7b0, 145, Some(Color::Gray)),
    text_dim: sw(0x7b8b83, 244, Some(Color::DarkGray)),
    danger: sw(0xf0716b, 203, Some(Color::Red)),
    danger_on: sw(0x1a0806, 232, Some(Color::Black)),
    info: sw(0x6cb6ff, 75, Some(Color::Cyan)),
    warn: sw(0xf0b34a, 215, Some(Color::Yellow)),
    bar: BarTokens {
        bg: sw(0x1a2420, 235, None),
        border: sw(0x7a9086, 102, Some(Color::Gray)),
        shadow: sw(0x080c0a, 232, None),
        pill_bg: sw(0x223029, 236, None),
        pill_fg: sw(0xaab7b0, 145, Some(Color::Gray)),
        pill_hover: sw(0x3d5348, 239, None),
        pill_pressed: sw(0x121a17, 234, None),
        progress_fill: sw(0x2ec48b, 42, Some(Color::Green)),
        progress_track: sw(0x3a4a43, 238, None),
        badge_stream_fg: sw(0x6cb6ff, 75, Some(Color::Cyan)),
        badge_stream_bg: sw(0x1a2830, 236, None),
        badge_queue_fg: sw(0xaab7b0, 145, Some(Color::Gray)),
        badge_queue_bg: sw(0x223029, 236, None),
    },
};

/// Tema aktif. Pemuatan berkas tema (TOML) belum ada; selalu Malam Madinah.
pub fn current() -> &'static Theme {
    &MALAM_MADINAH
}

/// Gaya `fg` di atas `bg` dari swatch (latar dilewati jika profil tak punya warna).
pub fn swatch_style(fg: Swatch, bg: Option<Swatch>) -> Style {
    let mut s = Style::default();
    if let Some(c) = fg.color() {
        s = s.fg(c);
    }
    if let Some(c) = bg.and_then(Swatch::color) {
        s = s.bg(c);
    }
    s
}

/// Gaya teks `fg` (tanpa latar).
pub fn fg(t: Tok) -> Style {
    match color(t) {
        Some(c) => Style::default().fg(c),
        None => Style::default(),
    }
}

/// Gaya `fg` di atas `bg`.
pub fn on(f: Tok, b: Tok) -> Style {
    let mut s = fg(f);
    if let Some(c) = color(b) {
        s = s.bg(c);
    }
    s
}

pub fn bg(b: Tok) -> Style {
    match color(b) {
        Some(c) => Style::default().bg(c),
        None => Style::default(),
    }
}

/// Baris terpilih: latar SEL; pada NO_COLOR/16 warna dibalik.
pub fn selected() -> Style {
    match profile() {
        Profile::Mono | Profile::Ansi16 => Style::default().add_modifier(Modifier::REVERSED),
        _ => on(Tok::Text, Tok::Sel).add_modifier(Modifier::BOLD),
    }
}

/// Chip/tab aktif (latar aksen).
pub fn active_chip() -> Style {
    match profile() {
        Profile::Mono => Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD),
        Profile::Ansi16 => Style::default()
            .fg(Color::Black)
            .bg(Color::Green)
            .add_modifier(Modifier::BOLD),
        _ => on(Tok::OnAcc, Tok::Acc).add_modifier(Modifier::BOLD),
    }
}

/// Chip/tombol pasif.
pub fn chip() -> Style {
    on(Tok::Text2, Tok::Bg3)
}

pub fn bold(t: Tok) -> Style {
    fg(t).add_modifier(Modifier::BOLD)
}

/// Apakah garis bingkai digambar (tidak pada 16 warna/mono agar tetap bersih).
pub fn rich() -> bool {
    matches!(profile(), Profile::TrueColor | Profile::Ansi256)
}

/// Warna monogram stabil per id.
pub fn hue(n: u64) -> Tok {
    [Tok::Acc, Tok::Gold, Tok::Info, Tok::Prem, Tok::Warn][(n % 5) as usize]
}

/// Ikon satu sel (BMP) atau cadangan ASCII.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Play,
    Pause,
    Stop,
    Prev,
    Next,
    Shuffle,
    Repeat,
    Note,
    Star,
    StarOff,
    Dot,
    Ring,
    Lock,
    Offline,
    Queue,
    Bar,
    Done,
    Rest,
    Knob,
    VolOn,
    VolOff,
    Back,
    More,
    Close,
    Moon,
    Eq,
}

pub fn icon(i: Icon) -> &'static str {
    let a = ascii();
    match i {
        Icon::Play => {
            if a {
                ">"
            } else {
                "▶"
            }
        }
        Icon::Pause => {
            if a {
                "||"
            } else {
                "❚❚"
            }
        }
        Icon::Stop => {
            if a {
                "#"
            } else {
                "■"
            }
        }
        Icon::Prev => {
            if a {
                "<<"
            } else {
                "‹‹"
            }
        }
        Icon::Next => {
            if a {
                ">>"
            } else {
                "››"
            }
        }
        Icon::Shuffle => {
            if a {
                "~"
            } else {
                "⇄"
            }
        }
        Icon::Repeat => {
            if a {
                "@"
            } else {
                "↻"
            }
        }
        Icon::Note => {
            if a {
                "*"
            } else {
                "♪"
            }
        }
        Icon::Star => "★",
        Icon::StarOff => "☆",
        Icon::Dot => {
            if a {
                "*"
            } else {
                "●"
            }
        }
        Icon::Ring => {
            if a {
                "o"
            } else {
                "○"
            }
        }
        Icon::Lock => {
            if a {
                "$"
            } else {
                "◈"
            }
        }
        Icon::Offline => {
            if a {
                "v"
            } else {
                "⤓"
            }
        }
        Icon::Queue => {
            if a {
                "="
            } else {
                "≡"
            }
        }
        Icon::Bar => {
            if a {
                "|"
            } else {
                "▍"
            }
        }
        Icon::Done => {
            if a {
                "="
            } else {
                "━"
            }
        }
        Icon::Rest => {
            if a {
                "-"
            } else {
                "─"
            }
        }
        Icon::Knob => {
            if a {
                "o"
            } else {
                "●"
            }
        }
        Icon::VolOn => {
            if a {
                "#"
            } else {
                "▮"
            }
        }
        Icon::VolOff => {
            if a {
                "."
            } else {
                "▯"
            }
        }
        Icon::Back => {
            if a {
                "<"
            } else {
                "‹"
            }
        }
        Icon::More => {
            if a {
                ">"
            } else {
                "›"
            }
        }
        Icon::Close => {
            if a {
                "x"
            } else {
                "✕"
            }
        }
        Icon::Moon => {
            if a {
                "("
            } else {
                "☾"
            }
        }
        Icon::Eq => {
            if a {
                "~"
            } else {
                "▁▃▅"
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_of(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |k: &str| pairs.iter().find(|(a, _)| *a == k).map(|(_, v)| v.to_string())
    }

    #[test]
    fn detect_profiles() {
        assert_eq!(
            detect(&env_of(&[("NO_COLOR", "1"), ("COLORTERM", "truecolor")])),
            Profile::Mono
        );
        assert_eq!(
            detect(&env_of(&[("TERM_PROGRAM", "ghostty")])),
            Profile::TrueColor
        );
        assert_eq!(
            detect(&env_of(&[("TERM_PROGRAM", "iTerm.app")])),
            Profile::TrueColor
        );
        assert_eq!(detect(&env_of(&[("COLORTERM", "24bit")])), Profile::TrueColor);
        assert_eq!(detect(&env_of(&[("TERM", "xterm-256color")])), Profile::Ansi256);
        assert_eq!(detect(&env_of(&[("TERM", "xterm")])), Profile::Ansi16);
        assert_eq!(
            detect(&env_of(&[("TERM", "xterm-256color"), ("QURANIFY_COLORS", "16")])),
            Profile::Ansi16
        );
        assert_eq!(detect(&env_of(&[])), Profile::Ansi16);
    }

    #[test]
    fn icons_are_single_cell() {
        use unicode_width::UnicodeWidthStr;
        for i in [Icon::Pause, Icon::Prev, Icon::Next] {
            // dua glif 1 sel: target klik lebih nyaman
            assert_eq!(UnicodeWidthStr::width(icon(i)), 2, "{i:?}");
            assert!(icon(i)
                .chars()
                .all(|c| UnicodeWidthStr::width(c.to_string().as_str()) == 1));
        }
        for i in [
            Icon::Play,
            Icon::Stop,
            Icon::Shuffle,
            Icon::Repeat,
            Icon::Note,
            Icon::Star,
            Icon::Dot,
            Icon::Lock,
            Icon::Offline,
            Icon::Queue,
            Icon::VolOn,
            Icon::VolOff,
            Icon::Back,
            Icon::More,
            Icon::Close,
            Icon::Moon,
        ] {
            assert_eq!(UnicodeWidthStr::width(icon(i)), 1, "{i:?}");
        }
    }

    #[test]
    fn bar_tokens_follow_profile() {
        let th = current();
        assert_eq!(th.id, "malam-madinah");
        assert_eq!(
            th.bar.bg.color_in(Profile::TrueColor),
            Some(Color::Rgb(0x1a, 0x24, 0x20))
        );
        assert_eq!(th.accent.color_in(Profile::Ansi256), Some(Color::Indexed(42)));
        assert_eq!(
            th.bar.bg.color_in(Profile::Ansi16),
            None,
            "16 warna: tanpa latar kartu"
        );
        assert_eq!(th.accent.color_in(Profile::Ansi16), Some(Color::Green));
        assert_eq!(th.accent.color_in(Profile::Mono), None);
        assert_eq!(th.bar.progress_track.color_in(Profile::Mono), None);
    }
}
