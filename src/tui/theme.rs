//! Sistem tema (QUR-4): token semantik tunggal, enam tema bawaan (Malam Madinah
//! bawaan), tema kustom TOML, dan cadangan 256/16 warna serta NO_COLOR.
//!
//! Profil dipilih sekali saat TUI mulai ([`init_from_env`]); bawaan (tes,
//! tangkapan layar) adalah truecolor. Ikon BMP satu sel, dengan cadangan ASCII
//! (`QURANIFY_ICONS=ascii`).

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, LazyLock, RwLock};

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

/// Jenis tema: menentukan pemetaan 16 warna, mode `auto`, dan label ☾/☀.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Dark,
    Light,
}

impl Kind {
    pub fn parse(s: &str) -> Option<Kind> {
        match s.trim().to_lowercase().as_str() {
            "dark" | "gelap" => Some(Kind::Dark),
            "light" | "terang" => Some(Kind::Light),
            _ => None,
        }
    }

    pub fn label(self, indonesian: bool) -> &'static str {
        match (self, indonesian) {
            (Kind::Dark, true) => "gelap",
            (Kind::Dark, false) => "dark",
            (Kind::Light, true) => "terang",
            (Kind::Light, false) => "light",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Kind::Dark => "☾",
            Kind::Light => "☀",
        }
    }
}

macro_rules! tokens {
    ($($v:ident = $key:literal $(=> $from:ident)?),* $(,)?) => {
        /// Token warna semantik — satu-satunya sumber warna UI (termasuk bilah pemutar).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Tok {
            $($v),*
        }

        impl Tok {
            pub const ALL: &'static [Tok] = &[$(Tok::$v),*];

            /// Kunci di berkas tema TOML (`"bg.app"`, `"bar.pill.hover"`, …).
            pub fn key(self) -> &'static str {
                match self {
                    $(Tok::$v => $key),*
                }
            }

            /// Token turunan: bila tema tidak menulisnya, ikut token ini.
            pub fn derived_from(self) -> Option<Tok> {
                match self {
                    $(Tok::$v => tokens!(@from $($from)?)),*
                }
            }
        }
    };
    (@from $from:ident) => { Some(Tok::$from) };
    (@from) => { None };
}

tokens! {
    Bg0 = "bg.app",
    Bg1 = "bg.panel",
    Bg2 = "bg.card",
    Bg3 = "bg.chip",
    Sel = "sel.bg",
    SelFg = "sel.fg" => Text,
    Border = "border",
    BorderFocus = "border.focus" => Acc,
    Text = "text",
    Text2 = "text.secondary",
    Dim = "text.dim",
    Acc = "accent",
    AccSoft = "accent.soft",
    OnAcc = "accent.on",
    Gold = "gold",
    GoldSoft = "gold.soft",
    Info = "info",
    Warn = "warn",
    Danger = "danger",
    DangerOn = "danger.on",
    Prem = "prem",
    QuranArabic = "quran.arabic" => Text,
    QuranActiveBg = "quran.active.bg" => GoldSoft,
    BarBg = "bar.bg" => Bg2,
    BarBorder = "bar.border",
    BarShadow = "bar.shadow",
    PillBg = "bar.pill.bg" => Bg3,
    PillFg = "bar.pill.fg" => Text2,
    PillHover = "bar.pill.hover",
    PillPressed = "bar.pill.pressed",
    ProgressFill = "bar.progress.fill" => Acc,
    ProgressTrack = "bar.progress.track",
    BadgeStreamFg = "bar.badge.stream.fg" => Info,
    BadgeStreamBg = "bar.badge.stream.bg",
    BadgeQueueFg = "bar.badge.queue.fg" => Text2,
    BadgeQueueBg = "bar.badge.queue.bg" => Bg3,
    Hue0 = "hue.0" => Acc,
    Hue1 = "hue.1" => Gold,
    Hue2 = "hue.2" => Info,
    Hue3 = "hue.3" => Prem,
    Hue4 = "hue.4" => Warn,
}

impl Tok {
    pub const COUNT: usize = Tok::ALL.len();

    pub fn from_key(k: &str) -> Option<Tok> {
        let k = k.trim().to_lowercase();
        // alias lama dari struct Theme sebelumnya
        let k = match k.as_str() {
            "app_bg" | "bg" => "bg.app",
            "accent2" => "gold",
            "accent_on" => "accent.on",
            "text_primary" => "text",
            "text_secondary" => "text.secondary",
            "text_dim" | "dim" => "text.dim",
            "danger_on" => "danger.on",
            "sel" => "sel.bg",
            other => other,
        };
        Tok::ALL.iter().copied().find(|t| t.key() == k)
    }

    fn index(self) -> usize {
        self as usize
    }
}

fn hex(v: u32) -> Color {
    Color::Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// Satu warna tema dengan cadangan per profil: truecolor, indeks 256, ANSI 16.
/// Pada NO_COLOR semua swatch menjadi `None` (warna bawaan terminal).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Swatch {
    pub rgb: u32,
    pub idx: u8,
    /// `None` = tidak dicat pada 16 warna (warna terminal).
    pub ansi: Option<Color>,
}

pub const fn sw(rgb: u32, idx: u8, ansi: Option<Color>) -> Swatch {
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

    pub fn hex(self) -> String {
        format!("#{:06x}", self.rgb)
    }
}

/// Tema: token semantik lengkap. Tata letak tidak bergantung tema.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    /// Deskripsi (Indonesia, Inggris).
    pub description: (String, String),
    /// Berkas TOML untuk tema kustom; `None` = bawaan.
    pub path: Option<std::path::PathBuf>,
    /// Tema dasar (`extends`) untuk tema kustom.
    pub extends: Option<String>,
    /// Token yang ditulis eksplisit (sisanya turunan).
    explicit: Vec<Option<Swatch>>,
    resolved: Vec<Swatch>,
}

impl Theme {
    /// Tema bawaan dari daftar token eksplisit (token turunan dihitung).
    pub fn builtin(id: &str, name: &str, kind: Kind, desc: (&str, &str), tokens: &[(Tok, Swatch)]) -> Theme {
        let mut explicit = vec![None; Tok::COUNT];
        for (t, s) in tokens {
            explicit[t.index()] = Some(*s);
        }
        let mut th = Theme {
            id: id.into(),
            name: name.into(),
            kind,
            description: (desc.0.into(), desc.1.into()),
            path: None,
            extends: None,
            explicit,
            resolved: vec![sw(0, 0, None); Tok::COUNT],
        };
        th.resolve();
        th
    }

    /// Hitung ulang token turunan (setelah penimpaan).
    pub fn resolve(&mut self) {
        for t in Tok::ALL {
            let mut cur = *t;
            let mut v = None;
            for _ in 0..4 {
                if let Some(s) = self.explicit[cur.index()] {
                    v = Some(s);
                    break;
                }
                match cur.derived_from() {
                    Some(f) => cur = f,
                    None => break,
                }
            }
            // token inti yang hilang (hanya mungkin pada data rusak): abu-abu netral
            self.resolved[t.index()] = v.unwrap_or(sw(0x808080, 244, Some(Color::Gray)));
        }
    }

    pub fn get(&self, t: Tok) -> Swatch {
        self.resolved[t.index()]
    }

    pub fn explicit(&self, t: Tok) -> Option<Swatch> {
        self.explicit[t.index()]
    }

    /// Timpa satu token (lalu panggil [`Theme::resolve`]).
    pub fn set(&mut self, t: Tok, s: Option<Swatch>) {
        self.explicit[t.index()] = s;
    }

    pub fn is_custom(&self) -> bool {
        self.path.is_some()
    }

    pub fn describe(&self, indonesian: bool) -> &str {
        if indonesian {
            &self.description.0
        } else {
            &self.description.1
        }
    }
}

/// Id tema bawaan.
pub const DEFAULT_THEME: &str = "malam-madinah";

static BUILTINS: LazyLock<Vec<Theme>> = LazyLock::new(super::theme_builtin::builtins);

/// Enam tema bawaan (urutan siklus).
pub fn builtins() -> &'static [Theme] {
    &BUILTINS
}

/// Malam Madinah.
pub fn default_theme() -> &'static Theme {
    &BUILTINS[0]
}

pub fn builtin(id: &str) -> Option<&'static Theme> {
    BUILTINS.iter().find(|t| t.id == id)
}

static CURRENT: LazyLock<RwLock<Arc<Theme>>> =
    LazyLock::new(|| RwLock::new(Arc::new(default_theme().clone())));

/// Tema aktif.
pub fn current() -> Arc<Theme> {
    CURRENT
        .read()
        .map(|g| g.clone())
        .unwrap_or_else(|e| e.into_inner().clone())
}

/// Pasang tema aktif (global, seperti profil warna).
pub fn set_current(t: Theme) {
    let mut g = CURRENT.write().unwrap_or_else(|e| e.into_inner());
    *g = Arc::new(t);
}

/// Swatch token pada tema aktif.
pub fn swatch(t: Tok) -> Swatch {
    match CURRENT.read() {
        Ok(g) => g.get(t),
        Err(e) => e.into_inner().get(t),
    }
}

/// Warna token sesuai profil dan tema aktif. `None` = biarkan warna bawaan terminal.
pub fn color(t: Tok) -> Option<Color> {
    swatch(t).color()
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
        _ => on(Tok::SelFg, Tok::Sel).add_modifier(Modifier::BOLD),
    }
}

/// Chip/tab aktif (latar aksen).
pub fn active_chip() -> Style {
    match profile() {
        Profile::Mono => Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD),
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

/// Warna monogram stabil per id (token `hue.0`–`hue.4` tema).
pub fn hue(n: u64) -> Tok {
    [Tok::Hue0, Tok::Hue1, Tok::Hue2, Tok::Hue3, Tok::Hue4][(n % 5) as usize]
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
        let th = default_theme();
        assert_eq!(th.id, "malam-madinah");
        let bar = th.get(Tok::BarBg);
        let acc = th.get(Tok::Acc);
        assert_eq!(
            bar.color_in(Profile::TrueColor),
            Some(Color::Rgb(0x1a, 0x24, 0x20))
        );
        assert_eq!(acc.color_in(Profile::Ansi256), Some(Color::Indexed(42)));
        assert_eq!(bar.color_in(Profile::Ansi16), None, "16 warna: tanpa latar kartu");
        assert_eq!(acc.color_in(Profile::Ansi16), Some(Color::Green));
        assert_eq!(acc.color_in(Profile::Mono), None);
        assert_eq!(th.get(Tok::ProgressTrack).color_in(Profile::Mono), None);
        // satu sumber: token bilah turunan dari token inti
        assert_eq!(th.get(Tok::ProgressFill), acc);
        assert_eq!(
            th.get(Tok::Text).ansi,
            Some(Color::Reset),
            "16 warna: teks = Reset"
        );
        assert_eq!(th.get(Tok::Dim).rgb, 0x7f8f87);
    }

    #[test]
    fn all_builtins_complete_and_ordered() {
        let ids: Vec<_> = builtins().iter().map(|t| t.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "malam-madinah",
                "fajar",
                "arang",
                "mushaf",
                "kontras",
                "laut-malam"
            ]
        );
        for t in builtins() {
            for tok in Tok::ALL {
                assert_eq!(Tok::from_key(tok.key()), Some(*tok));
                let _ = t.get(*tok);
            }
            assert_eq!(t.get(Tok::Text).ansi, Some(Color::Reset), "{}", t.id);
        }
    }
}
