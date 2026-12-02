//! Tata letak responsif: potong teks, petunjuk, tab, kolom, dan kerangka layar.

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use super::app::Tab;
use crate::labels::{t, Lang};

/// Lebar minimum sebelum tampilan "perbesar terminal".
pub const MIN_COLS: u16 = 40;
/// Tinggi minimum sebelum tampilan "perbesar terminal".
pub const MIN_ROWS: u16 = 12;
/// Di bawah ini, panel dua kolom ditumpuk atau disembunyikan.
pub const STACK_COLS: u16 = 100;
/// Satu baris mini-pemutar jika lebar ≥ ini dan tinggi cukup.
pub const MINI_SINGLE_COLS: u16 = 120;

pub fn too_small(width: u16, height: u16) -> bool {
    width < MIN_COLS || height < MIN_ROWS
}

pub fn resize_message(lang: Lang) -> String {
    match lang {
        Lang::Id => "Perbesar terminal (min. 40×12)".into(),
        Lang::En => "Make the terminal larger (min. 40×12)".into(),
    }
}

pub fn display_width(s: &str) -> usize {
    UnicodeWidthStr::width(s)
}

/// Potong menurut lebar tampilan (termasuk Arab), akhiri dengan `…`.
/// Tidak memotong di tengah grafem.
pub fn truncate_ellipsis(s: &str, max: usize) -> String {
    if max == 0 {
        return String::new();
    }
    if display_width(s) <= max {
        return s.to_string();
    }
    if max == 1 {
        return "…".into();
    }
    let budget = max - 1;
    let mut out = String::new();
    let mut w = 0usize;
    for g in s.graphemes(true) {
        let gw = display_width(g);
        if w + gw > budget {
            break;
        }
        out.push_str(g);
        w += gw;
    }
    out.push('…');
    out
}

/// Gabungkan `parts` (prioritas: indeks kecil lebih penting) agar muat di `width`.
/// Tidak memotong di tengah bagian; bagian berprioritas rendah dijatuhkan.
/// Jika bahkan bagian pertama terlalu panjang, dipotong dengan `…`.
pub fn fit_parts(parts: &[&str], width: usize, sep: &str) -> String {
    if width == 0 {
        return String::new();
    }
    let sw = display_width(sep);
    let mut used = 0usize;
    let mut out: Vec<&str> = Vec::new();
    for p in parts {
        if p.is_empty() {
            continue;
        }
        let pw = display_width(p);
        let need = if out.is_empty() { pw } else { sw + pw };
        if used + need <= width {
            out.push(p);
            used += need;
        } else {
            break;
        }
    }
    if out.is_empty() {
        return truncate_ellipsis(parts.iter().copied().find(|p| !p.is_empty()).unwrap_or(""), width);
    }
    out.join(sep)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MiniMode {
    /// Semua di satu baris (lebar).
    Single,
    /// Judul di atas, kontrol + progres di bawah.
    Double,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chrome {
    pub footer_h: u16,
    pub mini_h: u16,
    pub mini_mode: MiniMode,
}

/// Anggaran baris untuk kaki + mini-pemutar. Sisa (min. 3) untuk isi.
pub fn chrome(width: u16, height: u16) -> Chrome {
    let footer_h = if height < 16 { 1 } else { 2 };
    let want_single = width >= MINI_SINGLE_COLS && height >= 18;
    let mut mini_inner: u16 = if want_single { 1 } else { 2 };
    let mut mini_h = mini_inner + 2;
    let max_mini = height.saturating_sub(1 + 3 + footer_h).max(3);
    if mini_h > max_mini {
        mini_h = max_mini;
        mini_inner = mini_h.saturating_sub(2);
    }
    let mini_mode = if mini_inner <= 1 {
        MiniMode::Single
    } else {
        MiniMode::Double
    };
    Chrome {
        footer_h,
        mini_h,
        mini_mode,
    }
}

/// Apakah panel kedua (teks/detail) ditumpuk di bawah, disembunyikan, atau berdampingan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneSplit {
    Horizontal,
    Vertical,
    PrimaryOnly,
}

pub fn pane_split(width: u16, height: u16) -> PaneSplit {
    if width >= STACK_COLS {
        PaneSplit::Horizontal
    } else if height >= 16 {
        PaneSplit::Vertical
    } else {
        PaneSplit::PrimaryOnly
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabStrip {
    pub logo: String,
    pub tabs: Vec<(usize, String)>,
    pub left_more: bool,
    pub right_more: bool,
}

fn full_tab_title(i: usize, tab: Tab, lang: Lang) -> String {
    format!("F{} {}", i + 1, t(tab.key(), lang))
}

fn short_tab_title(i: usize, tab: Tab, lang: Lang) -> String {
    let short = match (tab, lang) {
        (Tab::Quranify, _) => "Qf",
        (Tab::Qari, Lang::Id) => "Qari",
        (Tab::Qari, Lang::En) => "Rec",
        (Tab::Surah, _) => "Sur",
        (Tab::Player, Lang::Id) => "Putar",
        (Tab::Player, Lang::En) => "Play",
        (Tab::Catalog, Lang::Id) => "Kat",
        (Tab::Catalog, Lang::En) => "Cat",
        (Tab::Text, _) => "Teks",
        (Tab::Queue, Lang::Id) => "Ant",
        (Tab::Queue, Lang::En) => "Dl",
        (Tab::Settings, Lang::Id) => "Set",
        (Tab::Settings, Lang::En) => "Set",
    };
    format!("F{} {short}", i + 1)
}

fn num_tab_title(i: usize) -> String {
    format!("F{}", i + 1)
}

fn tab_span_width(labels: &[String]) -> usize {
    // pad kiri+kanan 1 + pembagi "│" di antara
    labels.iter().map(|s| 2 + display_width(s)).sum::<usize>() + labels.len().saturating_sub(1)
}

/// Pilih label tab yang muat di `tabs_width` (tanpa logo), jendela di sekitar `selected`.
pub fn tab_strip(tabs_width: u16, lang: Lang, selected: usize) -> TabStrip {
    let n = Tab::ALL.len();
    let selected = selected.min(n.saturating_sub(1));
    let variants: [Vec<String>; 3] = [
        (0..n).map(|i| full_tab_title(i, Tab::ALL[i], lang)).collect(),
        (0..n).map(|i| short_tab_title(i, Tab::ALL[i], lang)).collect(),
        (0..n).map(num_tab_title).collect(),
    ];
    let budget = tabs_width as usize;
    let labels = variants
        .into_iter()
        .find(|v| tab_span_width(v) <= budget)
        .unwrap_or_else(|| (0..n).map(num_tab_title).collect());

    if tab_span_width(&labels) <= budget {
        return TabStrip {
            logo: String::new(), // diisi pemanggil
            tabs: labels.into_iter().enumerate().collect(),
            left_more: false,
            right_more: false,
        };
    }

    // Jendela yang memuat tab terpilih, plus ‹/› (lebar 1) jika perlu.
    let mut start = selected;
    let mut end = selected + 1;
    let mut left = start > 0;
    let mut right = end < n;
    let window = |s: usize, e: usize, l: bool, r: bool| -> usize {
        let slice: Vec<String> = labels[s..e].to_vec();
        tab_span_width(&slice) + usize::from(l) + usize::from(r)
    };
    // Perluas ke kanan, lalu kiri, selama muat.
    loop {
        let mut grew = false;
        if end < n {
            let r = end + 1 < n;
            if window(start, end + 1, left, r) <= budget {
                end += 1;
                right = end < n;
                grew = true;
            }
        }
        if start > 0 {
            let l = start - 1 > 0;
            if window(start - 1, end, l, right) <= budget {
                start -= 1;
                left = start > 0;
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    left = start > 0;
    right = end < n;
    // Jika jendela masih kebesaran (satu label pun panjang), potong label terpilih.
    if window(start, end, left, right) > budget {
        let avail = budget.saturating_sub(usize::from(left) + usize::from(right) + 2);
        let cut = truncate_ellipsis(&labels[selected], avail.max(1));
        return TabStrip {
            logo: String::new(),
            tabs: vec![(selected, cut)],
            left_more: left,
            right_more: right,
        };
    }
    TabStrip {
        logo: String::new(),
        tabs: (start..end).map(|i| (i, labels[i].clone())).collect(),
        left_more: left,
        right_more: right,
    }
}

pub fn logo_for_width(total_width: u16) -> &'static str {
    if total_width >= 80 {
        " quranify "
    } else if total_width >= 48 {
        " qf "
    } else {
        "q "
    }
}

/// Indeks kolom yang tetap ditampilkan. `view` seperti `Browse::view.name()`.
/// Kolom prioritas rendah (Arti, Tempat, Ayat, dll.) dijatuhkan dulu.
pub fn visible_cols(view: &str, ncols: usize, width: u16) -> Vec<usize> {
    let all: Vec<usize> = (0..ncols).collect();
    if ncols == 0 {
        return all;
    }
    // Daftar indeks yang boleh dijatuhkan, prioritas buang lebih dulu.
    let drop_order: &[usize] = match (view, ncols) {
        ("reciter", 6) | ("surahs", 6) => &[5, 4, 3], // Tempat, Ayat, Arti
        ("reciters", 5) => &[4, 2, 3],                // Riwayat, Negara, Status
        ("surah", 4) | ("group", 4) => &[3, 2],       // Riwayat, Negara
        ("collection", 4) | ("reciter", 4) => &[3, 2],
        ("qari", 6) => &[5, 4, 3],      // riwayah, 114, M
        ("surah_tab", 7) => &[4, 5, 6], // arti, ayat, tanda
        ("playerq", 4) => &[3],
        ("catalog", 5) => &[4, 3, 2],
        ("queue", 4) => &[3, 2],
        ("settings", 3) => &[2],
        (_, 3) => &[2, 1],
        _ => &[],
    };
    let mut drop_n = 0usize;
    if width < 120 {
        drop_n = drop_n.max(1.min(drop_order.len()));
    }
    if width < 100 {
        drop_n = drop_n.max(2.min(drop_order.len()));
    }
    if width < 80 {
        drop_n = drop_order.len();
    }
    // Lebar sangat sempit: tetap sisakan minimal 2 kolom (atau 1).
    let mut keep = all;
    for &idx in drop_order.iter().take(drop_n) {
        if keep.len() <= 2 {
            break;
        }
        keep.retain(|&c| c != idx);
    }
    keep.sort_unstable();
    keep
}

pub fn project_row(cells: &[String], keep: &[usize]) -> Vec<String> {
    keep.iter()
        .map(|&i| cells.get(i).cloned().unwrap_or_default())
        .collect()
}

pub fn widths_for(view: &str, n: usize, total: u16) -> Vec<ratatui::layout::Constraint> {
    use ratatui::layout::Constraint::{Length, Min};
    if n == 0 {
        return vec![];
    }
    // total sudah lebar area tabel (termasuk bingkai).
    match (view, n) {
        ("reciter", 6) | ("surahs", 6) => vec![
            Length(4),
            Length(18.min(total.saturating_sub(20) / 3).max(8)),
            Length(14.min(total.saturating_sub(20) / 3).max(6)),
            Min(10),
            Length(5),
            Length(10),
        ],
        ("reciter", 5) | ("surahs", 5) => vec![Length(4), Length(16), Length(12), Min(10), Length(5)],
        ("reciter", 4) | ("surahs", 4) | ("collection", 4) => {
            vec![Length(4), Min(12), Length(12), Min(8)]
        }
        ("reciter", 3) | ("surahs", 3) => vec![Length(4), Min(12), Min(8)],
        ("reciters", 5) => vec![Length(5), Min(16), Length(12), Length(16), Min(10)],
        ("reciters", 4) => vec![Length(5), Min(16), Length(12), Min(10)],
        ("reciters", 3) => vec![Length(5), Min(16), Min(10)],
        ("reciters", 2) => vec![Length(5), Min(12)],
        ("surah", 4) | ("group", 4) => vec![Length(5), Min(16), Length(14), Min(10)],
        ("surah", 3) | ("group", 3) => vec![Length(5), Min(16), Min(10)],
        ("surah", 2) | ("group", 2) => vec![Length(5), Min(12)],
        ("qari", 6) => vec![Length(1), Length(5), Min(16), Length(2), Length(3), Min(10)],
        ("qari", 5) => vec![Length(1), Length(5), Min(16), Length(2), Length(3)],
        ("qari", 4) => vec![Length(1), Length(5), Min(16), Length(3)],
        ("qari", 3) => vec![Length(1), Length(5), Min(16)],
        ("surah_tab", 7) => vec![
            Length(1),
            Length(4),
            Length(16),
            Length(12),
            Min(12),
            Length(5),
            Length(2),
        ],
        ("surah_tab", 6) => vec![Length(1), Length(4), Length(16), Length(12), Min(12), Length(5)],
        ("surah_tab", 5) => vec![Length(1), Length(4), Length(16), Length(12), Min(10)],
        ("surah_tab", 4) => vec![Length(1), Length(4), Min(12), Min(8)],
        ("playerq", 4) => vec![Length(1), Length(4), Min(10), Min(10)],
        ("playerq", 3) => vec![Length(1), Length(4), Min(10)],
        ("catalog", 5) => vec![Length(12), Min(16), Length(12), Length(8), Min(10)],
        ("catalog", 4) => vec![Length(12), Min(16), Length(12), Min(8)],
        ("catalog", 3) => vec![Length(12), Min(16), Min(8)],
        ("queue", 4) => vec![Min(16), Length(16), Length(8), Length(5)],
        ("queue", 3) => vec![Min(16), Length(16), Length(8)],
        ("queue", 2) => vec![Min(16), Length(12)],
        ("settings", 3) => vec![Length(14), Length(16), Min(10)],
        ("settings", 2) => vec![Length(14), Min(12)],
        (_, 3) => vec![Min(14), Length(16.min(total / 3)), Min(8)],
        (_, 2) => vec![Min(12), Length(14.min(total / 2).max(6))],
        _ => vec![Min(8); n],
    }
}

fn help_word(lang: Lang) -> &'static str {
    match lang {
        Lang::Id => "? bantuan",
        Lang::En => "? help",
    }
}

/// Petunjuk lengkap (tab + global), urutan prioritas.
pub fn hint_parts(tab: Tab, lang: Lang) -> Vec<&'static str> {
    let tab_parts: &[&str] = match tab {
        Tab::Quranify => &[
            "Enter buka",
            "p putar",
            "Esc kembali",
            "/ cari",
            "f favorit",
            "a semua",
            "x acak",
            "H R S C G T F",
            "g/o/w filter",
            "m moshaf",
            "L bahasa",
        ],
        Tab::Qari => &[
            "Enter → Surah",
            "↑↓ pilih",
            "/ cari",
            "spasi tandai",
            "d unduh",
            "l lengkap",
        ],
        Tab::Surah => &[
            "Enter putar",
            "spasi tandai",
            "e rentang",
            "m moshaf",
            "d unduh",
            "t teks",
        ],
        Tab::Player => &["Enter putar", "↑↓ antrean"],
        Tab::Catalog => &["[ ] tipe", "Enter buka"],
        Tab::Text => &["[ ] surah", "↑↓ gulir"],
        Tab::Queue => &["x hentikan"],
        Tab::Settings => &["Enter ubah"],
    };
    let global: &[&str] = &[
        "spasi jeda",
        "n/b",
        "←/→ ±10s",
        "+/- vol",
        "s stop",
        "r ulang",
        "c beruntun",
        "Tab",
        "q keluar",
        "klik tetikus",
        "Shift+seret pilih teks",
    ];
    // Prioritas: aksi tab penting, keluar, kontrol pemutar, lalu sisanya.
    let mut out = Vec::new();
    out.extend_from_slice(tab_parts);
    out.push("q keluar");
    for g in global {
        if *g != "q keluar" {
            out.push(*g);
        }
    }
    let _ = lang;
    out
}

/// Satu baris petunjuk yang muat di `width`. Sangat sempit: "? bantuan".
pub fn footer_hints(tab: Tab, lang: Lang, width: usize) -> String {
    let help = help_word(lang);
    if width == 0 {
        return String::new();
    }
    if width < 24 {
        return truncate_ellipsis(help, width);
    }
    let mut parts = hint_parts(tab, lang);
    // Sisipkan "? bantuan" di awal agar tetap ada di lebar menengah.
    parts.insert(0, help);
    fit_parts(&parts, width, " · ")
}

pub fn full_help(tab: Tab, lang: Lang) -> String {
    fit_parts(&hint_parts(tab, lang), 2000, " · ")
}

/// Lebar tombol mini (rapat atau longgar).
pub fn mini_buttons_width(spaced: bool, pause: bool) -> u16 {
    // [<<] [>] / [||] [>>] [#] [R] [C]  [-] [+]
    let play = if pause { 4 } else { 3 }; // [||] vs [>]
    if spaced {
        4 + 1 + play + 1 + 4 + 1 + 3 + 1 + 3 + 1 + 3 + 2 + 3 + 1 + 3
    } else {
        4 + play + 4 + 3 + 3 + 3 + 3 + 3
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_respects_width_and_graphemes() {
        assert_eq!(truncate_ellipsis("hello", 5), "hello");
        assert_eq!(truncate_ellipsis("hello world", 8), "hello w…");
        assert_eq!(display_width(&truncate_ellipsis("hello world", 8)), 8);
        assert_eq!(truncate_ellipsis("abc", 0), "");
        assert_eq!(truncate_ellipsis("abc", 1), "…");
        let ar = "بِسْمِ اللَّهِ";
        let t = truncate_ellipsis(ar, 4);
        assert!(display_width(&t) <= 4);
        assert!(t.ends_with('…') || display_width(ar) <= 4);
    }

    #[test]
    fn fit_parts_drops_low_priority_not_mid_token() {
        let parts = ["aaa", "bbbb", "ccccc"];
        assert_eq!(fit_parts(&parts, 11, " · "), "aaa · bbbb");
        assert_eq!(fit_parts(&parts, 3, " · "), "aaa");
        assert_eq!(fit_parts(&parts, 2, " · "), "a…");
        let h = footer_hints(Tab::Quranify, Lang::Id, 20);
        assert!(display_width(&h) <= 20);
        assert!(!h.contains("Shift+seret pilih teks"), "{h}");
        let narrow = footer_hints(Tab::Quranify, Lang::Id, 12);
        assert_eq!(narrow, "? bantuan");
        let wide = footer_hints(Tab::Player, Lang::Id, 160);
        assert!(wide.contains("q keluar"));
        assert!(display_width(&wide) <= 160);
    }

    #[test]
    fn chrome_keeps_body_and_changes_with_size() {
        assert!(too_small(39, 12));
        assert!(too_small(40, 11));
        assert!(!too_small(40, 12));
        let c = chrome(40, 12);
        assert_eq!(c.footer_h, 1);
        assert_eq!(c.mini_mode, MiniMode::Double);
        assert!(c.mini_h <= 4);
        assert!(1 + 3 + c.mini_h + c.footer_h <= 12);
        let w = chrome(140, 40);
        assert_eq!(w.mini_mode, MiniMode::Single);
        assert_eq!(w.footer_h, 2);
        assert_eq!(w.mini_h, 3);
        assert_eq!(pane_split(100, 24), PaneSplit::Horizontal);
        assert_eq!(pane_split(99, 24), PaneSplit::Vertical);
        assert_eq!(pane_split(80, 14), PaneSplit::PrimaryOnly);
    }

    #[test]
    fn tabs_compact_and_window() {
        let full = tab_strip(160, Lang::Id, 0);
        assert_eq!(full.tabs.len(), 8);
        assert!(full.tabs[0].1.contains("Quranify"));
        let mid = tab_strip(70, Lang::Id, 0);
        assert!(mid.tabs.iter().all(|(_, s)| display_width(s) <= 12));
        assert_eq!(mid.tabs.len(), 8);
        let tiny = tab_strip(20, Lang::Id, 3);
        assert!(tiny.tabs.iter().any(|(i, _)| *i == 3));
        assert!(tab_span_width(&tiny.tabs.iter().map(|(_, s)| s.clone()).collect::<Vec<_>>()) <= 20 + 4);
    }

    #[test]
    fn columns_drop_arti_ayat_tempat() {
        let all = visible_cols("reciter", 6, 140);
        assert_eq!(all, vec![0, 1, 2, 3, 4, 5]);
        let m = visible_cols("reciter", 6, 110);
        assert!(!m.contains(&5), "Tempat jatuh lebih dulu: {m:?}");
        let n = visible_cols("reciter", 6, 90);
        assert!(!n.contains(&5) && !n.contains(&4));
        let s = visible_cols("reciter", 6, 60);
        assert_eq!(s, vec![0, 1, 2]); // # Latin Arab
    }
}
