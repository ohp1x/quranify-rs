//! Pembentukan huruf Arab (shaping) dan penyusunan kanan-ke-kiri untuk terminal.
//!
//! Kebanyakan terminal tidak melakukan bidi/shaping, jadi teks Arab tampil
//! terbalik dan huruf tidak tersambung. Modul ini: menormalkan naskah untuk
//! font terminal (mode `simple` bawaan), membungkus baris pada teks *logis*
//! menurut lebar setelah shaping, lalu me-reshape dan menata ulang tiap baris
//! (unicode-bidi) dengan harakat tetap menempel pada huruf dasarnya.
//!
//! Mode ([`RtlMode`]): **Bentuk** (bawaan), **Otomatis** (deteksi terminal —
//! Ghostty/iTerm2/umum tetap dibentuk karena layar alternatif tidak menyusun
//! bidi; Konsole/mlterm memakai bidi terminal; `QURANIFY_TERM_BIDI=1/0` memaksa),
//! dan **Mati** untuk terminal yang sudah mendukung bidi asli
//! (`--no-rtl-shaping` atau `QURANIFY_RTL=0`; `QURANIFY_RTL=auto` = Otomatis).

use std::sync::{OnceLock, RwLock};

use ar_reshaper::{ArabicReshaper, ReshaperConfig};
use unicode_bidi::{BidiInfo, Level};
use unicode_normalization::char::is_combining_mark;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::paths::Settings;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Script {
    Simple,
    SimpleClean,
    Uthmani,
}

impl Script {
    pub const ALL: [Script; 3] = [Script::Simple, Script::SimpleClean, Script::Uthmani];

    pub fn as_str(self) -> &'static str {
        match self {
            Script::Simple => "simple",
            Script::SimpleClean => "simple-clean",
            Script::Uthmani => "uthmani",
        }
    }

    /// Nama naskah dengan alias seperti versi Python; nilai tak dikenal → None.
    pub fn parse(raw: &str) -> Option<Script> {
        let r = raw.trim().to_lowercase().replace('_', "-");
        match r.as_str() {
            "simple" | "quran-simple" => Some(Script::Simple),
            "simple-clean" | "quran-simple-clean" | "clean" => Some(Script::SimpleClean),
            "uthmani" | "mushaf" | "uthmani-hafs" => Some(Script::Uthmani),
            _ => None,
        }
    }

    pub fn next(self) -> Script {
        match self {
            Script::Simple => Script::SimpleClean,
            Script::SimpleClean => Script::Uthmani,
            Script::Uthmani => Script::Simple,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerStyle {
    Paren,
    Ornament,
}

impl MarkerStyle {
    pub fn parse(raw: &str) -> MarkerStyle {
        if raw.trim().eq_ignore_ascii_case("ornament") {
            MarkerStyle::Ornament
        } else {
            MarkerStyle::Paren
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            MarkerStyle::Paren => "paren",
            MarkerStyle::Ornament => "ornament",
        }
    }
}

/// Mode RTL: aplikasi membentuk sendiri (bawaan), otomatis menurut terminal, atau mati.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RtlMode {
    /// Reshape + bidi oleh aplikasi (aman untuk Ghostty, iTerm2, Kitty, …).
    #[default]
    Shape,
    /// Matikan shaping hanya jika terminal diketahui menangani bidi sendiri.
    Auto,
    /// Kirim teks logis apa adanya (terminal dengan bidi asli).
    Off,
}

impl RtlMode {
    pub fn parse(raw: &str) -> Option<RtlMode> {
        match raw.trim().to_lowercase().as_str() {
            "shape" | "bentuk" | "on" | "1" | "true" | "yes" | "ya" | "aktif" => Some(RtlMode::Shape),
            "auto" | "otomatis" => Some(RtlMode::Auto),
            "off" | "0" | "false" | "no" | "tidak" | "mati" | "native" | "asli" => Some(RtlMode::Off),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            RtlMode::Shape => "shape",
            RtlMode::Auto => "auto",
            RtlMode::Off => "off",
        }
    }
    pub fn next(self) -> RtlMode {
        match self {
            RtlMode::Shape => RtlMode::Auto,
            RtlMode::Auto => RtlMode::Off,
            RtlMode::Off => RtlMode::Shape,
        }
    }
    /// Mode dari pengaturan: `rtl_mode` jika diisi, selain itu `rtl_shaping` lama.
    pub fn from_settings(settings: &Settings) -> RtlMode {
        RtlMode::parse(&settings.rtl_mode).unwrap_or(if settings.rtl_shaping {
            RtlMode::Shape
        } else {
            RtlMode::Off
        })
    }
}

/// Terminal yang menangani bidi + penyambungan huruf Arab sendiri di layar alternatif.
///
/// Sengaja konservatif: Ghostty (belum ada bidi) dan iTerm2 (RTL eksperimental,
/// tidak berlaku di layar alternatif) tetap dibentuk aplikasi. `QURANIFY_TERM_BIDI=1/0`
/// memaksa hasilnya.
pub fn terminal_native_bidi(env: &dyn Fn(&str) -> Option<String>) -> (bool, &'static str) {
    if let Some(v) = env("QURANIFY_TERM_BIDI").filter(|v| !v.trim().is_empty()) {
        return if env_flag(&v) {
            (true, "QURANIFY_TERM_BIDI=1")
        } else {
            (false, "QURANIFY_TERM_BIDI=0")
        };
    }
    if env("MLTERM").is_some_and(|v| !v.is_empty()) {
        return (true, "mlterm");
    }
    if env("KONSOLE_VERSION").is_some_and(|v| !v.is_empty()) {
        return (true, "Konsole");
    }
    let prog = env("TERM_PROGRAM").unwrap_or_default().to_lowercase();
    let term = env("TERM").unwrap_or_default().to_lowercase();
    if prog.contains("ghostty") || term.contains("ghostty") {
        return (false, "Ghostty");
    }
    if prog.contains("iterm") {
        return (false, "iTerm2");
    }
    if prog.contains("wezterm") {
        return (false, "WezTerm");
    }
    if term.contains("kitty") {
        return (false, "kitty");
    }
    (false, "terminal umum")
}

/// Opsi tampilan Arab yang berlaku.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtlOptions {
    pub shaping: bool,
    pub mode: RtlMode,
    pub script: Script,
    pub harakat: bool,
    pub marker: MarkerStyle,
}

impl Default for RtlOptions {
    fn default() -> Self {
        Self {
            shaping: true,
            mode: RtlMode::Shape,
            script: Script::Simple,
            harakat: true,
            marker: MarkerStyle::Paren,
        }
    }
}

/// Override dari baris perintah (None = ikuti env/pengaturan).
#[derive(Debug, Clone, Default)]
pub struct RtlOverrides {
    pub shaping: Option<bool>,
    pub script: Option<Script>,
    pub harakat: Option<bool>,
    pub marker: Option<MarkerStyle>,
}

fn env_flag(v: &str) -> bool {
    !matches!(
        v.trim().to_lowercase().as_str(),
        "0" | "false" | "no" | "off" | "tidak"
    )
}

impl RtlOptions {
    /// Prioritas: flag CLI → variabel lingkungan → settings.json → bawaan.
    pub fn resolve(
        cli: &RtlOverrides,
        env: &dyn Fn(&str) -> Option<String>,
        settings: &Settings,
    ) -> RtlOptions {
        let mode = match cli.shaping {
            Some(true) => RtlMode::Shape,
            Some(false) => RtlMode::Off,
            None => env("QURANIFY_RTL")
                .filter(|v| !v.trim().is_empty())
                .map(|v| RtlMode::parse(&v).unwrap_or(RtlMode::Shape))
                .unwrap_or_else(|| RtlMode::from_settings(settings)),
        };
        let shaping = match mode {
            RtlMode::Shape => true,
            RtlMode::Off => false,
            RtlMode::Auto => !terminal_native_bidi(env).0,
        };
        let script = cli.script.unwrap_or_else(|| {
            env("QURANIFY_ARABIC_SCRIPT")
                .filter(|v| !v.trim().is_empty())
                .map(|v| Script::parse(&v).unwrap_or(Script::Simple))
                .unwrap_or_else(|| Script::parse(&settings.arabic_script).unwrap_or(Script::Simple))
        });
        let harakat = cli.harakat.unwrap_or_else(|| {
            env("QURANIFY_HARAKAT")
                .map(|v| env_flag(&v))
                .unwrap_or(settings.show_harakat)
        });
        let marker = cli.marker.unwrap_or_else(|| {
            env("QURANIFY_AYAH_MARKER")
                .filter(|v| !v.trim().is_empty())
                .map(|v| MarkerStyle::parse(&v))
                .unwrap_or_else(|| MarkerStyle::parse(&settings.ayah_marker))
        });
        RtlOptions {
            shaping,
            mode,
            script,
            harakat,
            marker,
        }
    }

    pub fn from_process_env(cli: &RtlOverrides, settings: &Settings) -> RtlOptions {
        Self::resolve(cli, &|k| std::env::var(k).ok(), settings)
    }
}

fn current_lock() -> &'static RwLock<RtlOptions> {
    static C: OnceLock<RwLock<RtlOptions>> = OnceLock::new();
    C.get_or_init(|| RwLock::new(RtlOptions::default()))
}

/// Opsi global (diisi saat start dari CLI/env/pengaturan; bisa diubah di TUI).
pub fn current() -> RtlOptions {
    *current_lock().read().unwrap()
}

pub fn set_current(o: RtlOptions) {
    *current_lock().write().unwrap() = o;
}

/// Angka Arab-Indic (U+0660–U+0669).
pub fn to_arabic_indic(n: u32) -> String {
    n.to_string()
        .chars()
        .map(|c| char::from_u32(0x0660 + c.to_digit(10).unwrap_or(0)).unwrap_or(c))
        .collect()
}

/// Penanda ayat: `(١)` bawaan, atau ornamen `﴿١﴾`.
pub fn ayah_marker(n: u32, style: MarkerStyle) -> String {
    let d = to_arabic_indic(n);
    match style {
        MarkerStyle::Ornament => format!("\u{FD3F}{d}\u{FD3E}"),
        MarkerStyle::Paren => format!("({d})"),
    }
}

fn is_uthmani_mark(c: char) -> bool {
    let o = c as u32;
    o == 0x0670
        || (0x0610..0x061B).contains(&o)
        || (0x064B..0x0660).contains(&o)
        || (0x06D6..0x06EE).contains(&o)
        || (0x08D3..0x0900).contains(&o)
}

/// Tanda mushaf (waqf, rub el hizb, sajdah, huruf kecil): U+06D6–U+06ED.
pub fn is_mushaf_mark(c: char) -> bool {
    (0x06D6..=0x06ED).contains(&(c as u32))
}

pub fn is_mark(c: char) -> bool {
    is_combining_mark(c) || is_uthmani_mark(c)
}

pub fn is_presentation_form(c: char) -> bool {
    let o = c as u32;
    (0xFB50..0xFD3E).contains(&o) || (0xFD40..0xFE00).contains(&o) || (0xFE70..0xFEFF).contains(&o)
}

pub fn has_presentation_forms(s: &str) -> bool {
    s.chars().any(is_presentation_form)
}

/// Lebar sel terminal, dihitung per grafem (sama seperti buffer ratatui).
pub fn display_width(s: &str) -> usize {
    s.graphemes(true).map(UnicodeWidthStr::width).sum()
}

fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Buang harakat, dagger alef, tatweel, dan tanda mushaf.
pub fn strip_harakat(text: &str) -> String {
    collapse_ws(
        &text
            .chars()
            .filter(|c| !is_mark(*c) && *c != '\u{0640}')
            .collect::<String>(),
    )
}

/// Ubah Uthmani agar ramah font terminal (mode simple / simple-clean):
/// ٱ→ا, buang U+06D6–U+06ED, buang tatweel (tanda berikutnya tetap menempel).
pub fn normalize_uthmani(text: &str, script: Script) -> String {
    let mut buf = String::with_capacity(text.len());
    for c in text.chars() {
        match c as u32 {
            0x0671 => buf.push('\u{0627}'),
            0x0640 => {}
            o if (0x06D6..=0x06ED).contains(&o) => {}
            _ => buf.push(c),
        }
    }
    let cleaned = collapse_ws(&buf);
    if script == Script::SimpleClean {
        strip_harakat(&cleaned)
    } else {
        cleaned
    }
}

/// Teks Arab siap tampil: korpus Tanzil (simple) jika ada, atau normalisasi.
pub fn prepare_arabic(text: &str, script: Script, harakat: bool, ref_ayah: Option<(u32, u32)>) -> String {
    let mut source = text.trim().to_string();
    if script != Script::Uthmani {
        let alt = ref_ayah.and_then(|(s, a)| crate::tanzil::lookup_script_ayah(script.as_str(), s, a));
        source = match alt {
            Some(a) => a.trim().to_string(),
            None => normalize_uthmani(&source, script),
        };
    }
    if script == Script::SimpleClean || !harakat {
        source = strip_harakat(&source);
    }
    source
}

fn reshaper() -> &'static ArabicReshaper {
    static R: OnceLock<ArabicReshaper> = OnceLock::new();
    R.get_or_init(|| {
        let mut cfg = ReshaperConfig {
            delete_harakat: false,
            shift_harakat_position: false,
            delete_tatweel: false,
            support_zwj: true,
            ..Default::default()
        };
        // Hanya ligatur lam-alif (ligatur "Allah" ﷲ sering terlalu lebar di
        // font terminal dan menelan harakat).
        cfg.update_ligature(ar_reshaper::prelude::LigatureNames::ARABIC_LIGATURE_ALLAH, false);
        ArabicReshaper::new(cfg)
    })
}

fn mirror(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        _ => c,
    }
}

/// Urutan visual satu baris (paragraf RTL). Run RTL dibalik per grafem,
/// sehingga harakat tetap *setelah* huruf dasarnya (aturan L3 UAX#9), dan
/// karakter berpasangan dicerminkan (L4).
pub fn visual_order(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let info = BidiInfo::new(text, Some(Level::rtl()));
    let mut out = String::with_capacity(text.len());
    for para in &info.paragraphs {
        let line = para.range.clone();
        let (levels, runs) = info.visual_runs(para, line);
        for run in runs {
            let seg = &text[run.clone()];
            if levels[run.start].is_rtl() {
                let gs: Vec<&str> = seg.graphemes(true).collect();
                for g in gs.into_iter().rev() {
                    let mut chars = g.chars();
                    if let (Some(c), None) = (chars.next(), chars.next()) {
                        out.push(mirror(c));
                    } else {
                        out.push_str(g);
                    }
                }
            } else {
                out.push_str(seg);
            }
        }
    }
    out.trim_end_matches(['\n', '\r']).to_string()
}

/// Reshape + bidi untuk satu baris visual. Harakat dipertahankan.
pub fn shape_line(text: &str, enabled: bool) -> String {
    if text.is_empty() || !enabled {
        return text.to_string();
    }
    visual_order(&reshaper().reshape(text))
}

fn line_width(logical: &str, enabled: bool) -> usize {
    if enabled {
        display_width(&reshaper().reshape(logical))
    } else {
        display_width(logical)
    }
}

fn clusters(word: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in word.chars() {
        match out.last_mut() {
            Some(last) if is_mark(c) => last.push(c),
            _ => out.push(c.to_string()),
        }
    }
    out
}

fn break_word(word: &str, width: usize, enabled: bool) -> Vec<String> {
    let mut lines = Vec::new();
    let mut chunk = String::new();
    for cl in clusters(word) {
        let trial = format!("{chunk}{cl}");
        if !chunk.is_empty() && line_width(&trial, enabled) > width {
            lines.push(std::mem::take(&mut chunk));
            chunk = cl;
        } else {
            chunk = trial;
        }
    }
    if !chunk.is_empty() {
        lines.push(chunk);
    }
    if lines.is_empty() {
        lines.push(word.to_string());
    }
    lines
}

/// Bungkus teks logis per kata *sebelum* bidi, menurut lebar setelah shaping.
pub fn wrap_logical(text: &str, width: usize, enabled: bool) -> Vec<String> {
    let text = collapse_ws(text);
    if text.is_empty() {
        return vec![String::new()];
    }
    if width == 0 || line_width(&text, enabled) <= width {
        return vec![text];
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split(' ') {
        let tentative = if current.is_empty() {
            word.to_string()
        } else {
            format!("{current} {word}")
        };
        if line_width(&tentative, enabled) <= width {
            current = tentative;
            continue;
        }
        if !current.is_empty() {
            lines.push(std::mem::take(&mut current));
        }
        if line_width(word, enabled) <= width {
            current = word.to_string();
            continue;
        }
        for chunk in break_word(word, width, enabled) {
            if !current.is_empty() {
                lines.push(std::mem::take(&mut current));
            }
            current = chunk;
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

/// Rata kanan dengan spasi hingga `width` sel.
pub fn pad_right_align(text: &str, width: usize) -> String {
    let dw = display_width(text);
    if width > 0 && dw < width {
        format!("{}{}", " ".repeat(width - dw), text)
    } else {
        text.to_string()
    }
}

/// Parameter `format_arabic_ayah`.
#[derive(Debug, Clone, Copy)]
pub struct AyahFormat {
    pub width: usize,
    pub align: bool,
    pub prepare: bool,
    pub opts: RtlOptions,
    pub surah: Option<u32>,
}

/// Baris visual untuk satu ayat: dibungkus dulu (logis), lalu shaping,
/// rata kanan. Penanda ayat di akhir teks logis → tampil di sisi kiri.
pub fn format_arabic_ayah(arabic: &str, ayah: u32, f: AyahFormat) -> Vec<String> {
    let enabled = f.opts.shaping;
    let mut body = arabic.trim().to_string();
    if f.prepare {
        body = prepare_arabic(&body, f.opts.script, f.opts.harakat, f.surah.map(|s| (s, ayah)));
    }
    let marker = ayah_marker(ayah, f.opts.marker);
    let mut lines = if body.is_empty() {
        vec![String::new()]
    } else {
        wrap_logical(&body, f.width, enabled)
    };
    let last_idx = lines.len() - 1;
    let last = format!("{} {}", lines[last_idx], marker).trim().to_string();
    if f.width > 0 && !lines[last_idx].is_empty() && line_width(&last, enabled) > f.width {
        lines.push(marker);
    } else {
        lines[last_idx] = last;
    }
    let mut visual = Vec::new();
    for line in lines {
        let shaped = shape_line(&line, enabled);
        if f.width > 0 && display_width(&shaped) > f.width {
            for part in wrap_logical(&line, f.width, enabled) {
                let mut piece = shape_line(&part, enabled);
                if f.align {
                    piece = pad_right_align(&piece, f.width);
                }
                visual.push(piece);
            }
            continue;
        }
        visual.push(if f.align && f.width > 0 {
            pad_right_align(&shaped, f.width)
        } else {
            shaped
        });
    }
    visual
}

/// Shaping untuk frasa pendek (nama surah, dll.) tanpa bungkus.
pub fn shape_arabic(text: &str, opts: RtlOptions) -> String {
    let prepared = prepare_arabic(text, opts.script, opts.harakat, None);
    shape_line(&prepared, opts.shaping)
}

#[cfg(test)]
mod tests {
    use super::*;

    pub const SURAH1: [&str; 7] = [
        "بِسْمِ ٱللَّهِ ٱلرَّحْمَٰنِ ٱلرَّحِيمِ",
        "ٱلْحَمْدُ لِلَّهِ رَبِّ ٱلْعَٰلَمِينَ",
        "ٱلرَّحْمَٰنِ ٱلرَّحِيمِ",
        "مَٰلِكِ يَوْمِ ٱلدِّينِ",
        "إِيَّاكَ نَعْبُدُ وَإِيَّاكَ نَسْتَعِينُ",
        "ٱهْدِنَا ٱلصِّرَٰطَ ٱلْمُسْتَقِيمَ",
        "صِرَٰطَ ٱلَّذِينَ أَنْعَمْتَ عَلَيْهِمْ غَيْرِ ٱلْمَغْضُوبِ عَلَيْهِمْ وَلَا ٱلضَّآلِّينَ",
    ];
    const AYAT_KURSI: &str = "ٱللَّهُ لَآ إِلَٰهَ إِلَّا هُوَ ٱلْحَىُّ ٱلْقَيُّومُ لَا تَأْخُذُهُۥ سِنَةٌ وَلَا نَوْمٌ لَّهُۥ مَا فِى ٱلسَّمَٰوَٰتِ وَمَا فِى ٱلْأَرْضِ مَن ذَا ٱلَّذِى يَشْفَعُ عِندَهُۥٓ إِلَّا بِإِذْنِهِۦ يَعْلَمُ مَا بَيْنَ أَيْدِيهِمْ وَمَا خَلْفَهُمْ وَلَا يُحِيطُونَ بِشَىْءٍ مِّنْ عِلْمِهِۦٓ إِلَّا بِمَا شَآءَ وَسِعَ كُرْسِيُّهُ ٱلسَّمَٰوَٰتِ وَٱلْأَرْضَ وَلَا يَـُٔودُهُۥ حِفْظُهُمَا وَهُوَ ٱلْعَلِىُّ ٱلْعَظِيمُ";
    const HAJJ5: &str = "يَٰٓأَيُّهَا ٱلنَّاسُ إِن كُنتُمْ فِى رَيْبٍ مِّنَ ٱلْبَعْثِ فَإِنَّا خَلَقْنَٰكُم مِّن تُرَابٍ ثُمَّ مِن نُّطْفَةٍ ثُمَّ مِنْ عَلَقَةٍ ثُمَّ مِن مُّضْغَةٍ مُّخَلَّقَةٍ وَغَيْرِ مُخَلَّقَةٍ لِّنُبَيِّنَ لَكُمْ وَنُقِرُّ فِى ٱلْأَرْحَامِ مَا نَشَآءُ إِلَىٰٓ أَجَلٍ مُّسَمًّى ثُمَّ نُخْرِجُكُمْ طِفْلًا ثُمَّ لِتَبْلُغُوٓا۟ أَشُدَّكُمْ وَمِنكُم مَّن يُتَوَفَّىٰ وَمِنكُم مَّن يُرَدُّ إِلَىٰٓ أَرْذَلِ ٱلْعُمُرِ لِكَيْلَا يَعْلَمَ مِنۢ بَعْدِ عِلْمٍ شَيْـًٔا وَتَرَى ٱلْأَرْضَ هَامِدَةً فَإِذَآ أَنزَلْنَا عَلَيْهَا ٱلْمَآءَ ٱهْتَزَّتْ وَرَبَتْ وَأَنۢبَتَتْ مِن كُلِّ زَوْجٍۭ بَهِيجٍ";

    fn harakat(s: &str) -> Vec<char> {
        let mut v: Vec<char> = s
            .chars()
            .filter(|c| ('\u{064B}'..='\u{065F}').contains(c) || *c == '\u{0670}')
            .collect();
        v.sort();
        v
    }

    fn fmt(width: usize, align: bool, script: Script) -> AyahFormat {
        AyahFormat {
            width,
            align,
            prepare: true,
            opts: RtlOptions {
                script,
                ..RtlOptions::default()
            },
            surah: None,
        }
    }

    #[test]
    fn rtl_mode_auto_follows_terminal() {
        let mut st = Settings::default();
        let env_of = |pairs: &'static [(&'static str, &'static str)]| {
            move |k: &str| pairs.iter().find(|(a, _)| *a == k).map(|(_, v)| v.to_string())
        };
        // bawaan: shape
        let o = RtlOptions::resolve(&RtlOverrides::default(), &env_of(&[]), &st);
        assert_eq!(o.mode, RtlMode::Shape);
        assert!(o.shaping);
        st.rtl_mode = "auto".into();
        for prog in [
            &[("TERM_PROGRAM", "ghostty")][..],
            &[("TERM_PROGRAM", "iTerm.app")][..],
        ] {
            let pairs: &'static [(&'static str, &'static str)] = prog;
            let o = RtlOptions::resolve(&RtlOverrides::default(), &env_of(pairs), &st);
            assert_eq!(o.mode, RtlMode::Auto);
            assert!(o.shaping, "Ghostty/iTerm2 tetap dibentuk aplikasi");
        }
        let o = RtlOptions::resolve(
            &RtlOverrides::default(),
            &env_of(&[("KONSOLE_VERSION", "230804")]),
            &st,
        );
        assert!(!o.shaping);
        let o = RtlOptions::resolve(
            &RtlOverrides::default(),
            &env_of(&[("QURANIFY_TERM_BIDI", "1")]),
            &st,
        );
        assert!(!o.shaping);
        // QURANIFY_RTL=auto dan CLI --no-rtl-shaping
        st.rtl_mode.clear();
        let o = RtlOptions::resolve(
            &RtlOverrides::default(),
            &env_of(&[("QURANIFY_RTL", "auto"), ("MLTERM", "3.9")]),
            &st,
        );
        assert_eq!(o.mode, RtlMode::Auto);
        assert!(!o.shaping);
        let cli = RtlOverrides {
            shaping: Some(false),
            ..RtlOverrides::default()
        };
        let o = RtlOptions::resolve(&cli, &env_of(&[]), &st);
        assert_eq!(o.mode, RtlMode::Off);
        // rtl_shaping lama tetap dihormati
        st.rtl_shaping = false;
        assert_eq!(RtlMode::from_settings(&st), RtlMode::Off);
        assert_eq!(RtlMode::Shape.next(), RtlMode::Auto);
        assert_eq!(RtlMode::parse("otomatis"), Some(RtlMode::Auto));
    }

    #[test]
    fn shaping_joins_and_keeps_harakat() {
        for a in SURAH1 {
            let v = shape_line(a, true);
            assert!(has_presentation_forms(&v), "{a}");
            assert_ne!(v, a);
            assert_eq!(harakat(&v), harakat(a));
        }
    }

    #[test]
    fn marks_follow_base_letter_after_reorder() {
        let v = shape_line(&prepare_arabic(SURAH1[0], Script::Simple, true, None), true);
        // tidak ada grafem yang diawali tanda gabung (harakat yatim)
        for g in v.graphemes(true) {
            let first = g.chars().next().unwrap();
            assert!(!is_mark(first) || g == " ", "harakat terlepas: {g:?}");
        }
        // kata pertama logis (بسم) ada di sisi kanan visual
        let last_word = v.split(' ').next_back().unwrap();
        assert!(strip_harakat(last_word).chars().count() >= 3);
    }

    #[test]
    fn simple_script_strips_wasla_and_mushaf_marks() {
        let s = prepare_arabic(SURAH1[0], Script::Simple, true, None);
        assert!(!s.contains('ٱ') && s.contains('ا'));
        assert!(!s.chars().any(is_mushaf_mark));
        assert!(s.chars().any(|c| ('\u{064B}'..='\u{065F}').contains(&c)));
        let clean = prepare_arabic(SURAH1[0], Script::SimpleClean, true, None);
        assert!(!clean.chars().any(is_mark));
        let uth = prepare_arabic(SURAH1[0], Script::Uthmani, true, None);
        assert!(uth.contains('ٱ'));
        let nh = prepare_arabic(SURAH1[0], Script::Simple, false, None);
        assert!(!nh.chars().any(is_mark));
    }

    #[test]
    fn marker_default_paren_on_visual_left() {
        assert_eq!(to_arabic_indic(108), "١٠٨");
        assert_eq!(ayah_marker(1, MarkerStyle::Paren), "(١)");
        assert_eq!(ayah_marker(1, MarkerStyle::Ornament), "\u{FD3F}١\u{FD3E}");
        let lines = format_arabic_ayah(SURAH1[0], 1, fmt(0, false, Script::Simple));
        assert_eq!(lines.len(), 1);
        assert!(lines[0].starts_with("(١)"), "{}", lines[0]);
    }

    #[test]
    fn wrap_keeps_logical_order() {
        let text = prepare_arabic(SURAH1[6], Script::Simple, true, None);
        let words: Vec<&str> = text.split(' ').collect();
        let longest = words
            .iter()
            .map(|w| display_width(&shape_line(w, true)))
            .max()
            .unwrap();
        let width = longest + 8;
        let logical = wrap_logical(&text, width, true);
        assert!(logical.len() > 1);
        assert_eq!(logical.join(" "), words.join(" "));
        assert!(logical[0].starts_with(words[0]));
        let mut f = fmt(width, false, Script::Simple);
        f.prepare = false;
        let visual = format_arabic_ayah(&text, 7, f);
        assert!(visual.len() == logical.len() || visual.len() == logical.len() + 1);
        assert!(visual.last().unwrap().contains('٧'));
    }

    #[test]
    fn long_ayahs_fit_width_all_scripts() {
        for script in Script::ALL {
            for width in [36usize, 42, 48, 60, 80, 96] {
                for (n, text) in [(255u32, AYAT_KURSI), (5, HAJJ5)] {
                    let v = format_arabic_ayah(text, n, fmt(width, true, script));
                    assert!(v.len() > 1 || width > 200);
                    for ln in &v {
                        assert!(display_width(ln) <= width, "{script:?} w={width}: {ln}");
                    }
                    assert!(v.iter().any(|l| l.starts_with(' ')));
                }
            }
        }
        let uth = format_arabic_ayah(AYAT_KURSI, 255, fmt(42, false, Script::Uthmani)).join("");
        assert_eq!(harakat(&uth), harakat(AYAT_KURSI));
    }

    #[test]
    fn toggle_off_keeps_logical_text() {
        assert_eq!(shape_line(SURAH1[0], false), SURAH1[0]);
        let mut f = fmt(0, false, Script::Uthmani);
        f.opts.shaping = false;
        f.prepare = false;
        let lines = format_arabic_ayah(SURAH1[0], 1, f);
        assert!(lines[0].contains(SURAH1[0]));
        assert!(!has_presentation_forms(&lines[0]));
    }

    #[test]
    fn resolve_priority_and_tatweel() {
        let s = Settings::default();
        let env = |k: &str| match k {
            "QURANIFY_RTL" => Some("0".to_string()),
            "QURANIFY_ARABIC_SCRIPT" => Some("uthmani".to_string()),
            "QURANIFY_HARAKAT" => Some("off".to_string()),
            "QURANIFY_AYAH_MARKER" => Some("ornament".to_string()),
            _ => None,
        };
        let o = RtlOptions::resolve(&RtlOverrides::default(), &env, &s);
        assert!(!o.shaping && !o.harakat);
        assert_eq!(o.script, Script::Uthmani);
        assert_eq!(o.marker, MarkerStyle::Ornament);
        let cli = RtlOverrides {
            shaping: Some(true),
            script: Some(Script::SimpleClean),
            ..Default::default()
        };
        let o = RtlOptions::resolve(&cli, &env, &s);
        assert!(o.shaping);
        assert_eq!(o.script, Script::SimpleClean);
        let none = RtlOptions::resolve(&RtlOverrides::default(), &|_| None, &s);
        assert_eq!(none, RtlOptions::default());
        let out = normalize_uthmani("يَـٰ", Script::Simple);
        assert!(!out.contains('ـ') && out.contains('ٰ'));
        assert_eq!(Script::parse("quran_simple_clean"), Some(Script::SimpleClean));
    }
}
