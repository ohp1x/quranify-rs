//! Normalisasi nama, slug folder, dan parse daftar surah.

use std::collections::{BTreeSet, HashSet};

use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

/// Normalisasi transliterasi: buang tanda baca, y≈i, huruf ganda dilipat.
pub fn fold_name(text: &str) -> String {
    let lowered: String = text
        .nfkd()
        .filter(|c| !is_combining_mark(*c))
        .collect::<String>()
        .to_lowercase();
    let mut out = String::with_capacity(lowered.len());
    let mut last: Option<char> = None;
    for ch in lowered.chars() {
        if !(ch.is_ascii_lowercase() || ch.is_ascii_digit()) {
            continue;
        }
        let ch = if ch == 'y' { 'i' } else { ch };
        if last == Some(ch) {
            continue;
        }
        out.push(ch);
        last = Some(ch);
    }
    out
}

pub fn consonant_key(text: &str) -> String {
    fold_name(text)
        .chars()
        .filter(|c| !matches!(c, 'a' | 'e' | 'i' | 'o' | 'u'))
        .collect()
}

/// Pencocokan longgar nama qari (substring, terlipat, atau kerangka konsonan).
pub fn names_match(query: &str, candidates: &[&str]) -> bool {
    let q = query.trim();
    if q.is_empty() {
        return false;
    }
    let needle = q.to_lowercase();
    let folded = fold_name(q);
    let cons = consonant_key(q);
    for raw in candidates {
        if raw.is_empty() {
            continue;
        }
        if raw.to_lowercase().contains(&needle) {
            return true;
        }
        if !folded.is_empty() && fold_name(raw).contains(&folded) {
            return true;
        }
        if cons.chars().count() >= 3 && consonant_key(raw).contains(&cons) {
            return true;
        }
    }
    false
}

/// Rasio kemiripan ala `difflib.SequenceMatcher.ratio()` (tanpa heuristik junk).
pub fn sequence_ratio(a: &str, b: &str) -> f64 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let total = a.len() + b.len();
    if total == 0 {
        return 1.0;
    }
    let matches = matching_chars(&a, &b);
    2.0 * matches as f64 / total as f64
}

fn matching_chars(a: &[char], b: &[char]) -> usize {
    if a.is_empty() || b.is_empty() {
        return 0;
    }
    // Longest common substring: pertama di a, lalu pertama di b (seperti difflib).
    let mut best = (0usize, 0usize, 0usize);
    let mut prev = vec![0usize; b.len() + 1];
    for (i, ai) in a.iter().enumerate() {
        let mut cur = vec![0usize; b.len() + 1];
        for (j, bj) in b.iter().enumerate() {
            if ai == bj {
                cur[j + 1] = prev[j] + 1;
                let k = cur[j + 1];
                if k > best.2 {
                    best = (i + 1 - k, j + 1 - k, k);
                }
            }
        }
        prev = cur;
    }
    let (i, j, k) = best;
    if k == 0 {
        return 0;
    }
    k + matching_chars(&a[..i], &b[..j]) + matching_chars(&a[i + k..], &b[j + k..])
}

const STOP: &[&str] = &["al", "el", "bin", "ibn", "the", "ash", "an"];

fn ascii_tokens(s: &str) -> Vec<String> {
    let lower = s.to_lowercase();
    lower
        .split(|c: char| !c.is_ascii_lowercase())
        .filter(|t| !t.is_empty())
        .map(fold_name)
        .collect()
}

/// Skor kasar 0..1 untuk merangking kecocokan nama qari.
pub fn similarity(a: &str, b: &str) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let (fa, fb) = (fold_name(a), fold_name(b));
    if fa.is_empty() || fb.is_empty() {
        return 0.0;
    }
    if fa == fb {
        return 1.0;
    }
    let mut scores: Vec<f64> = Vec::new();
    let (la, lb) = (fa.chars().count() as f64, fb.chars().count() as f64);
    if fa.contains(&fb) || fb.contains(&fa) {
        scores.push(0.92 * la.min(lb) / la.max(lb));
    }
    let (ca, cb) = (consonant_key(a), consonant_key(b));
    if !ca.is_empty() && !cb.is_empty() && (ca == cb || ca.contains(&cb) || cb.contains(&ca)) {
        let (x, y) = (ca.chars().count() as f64, cb.chars().count() as f64);
        scores.push(0.8 * x.min(y) / x.max(y));
    }
    scores.push(sequence_ratio(&fa, &fb));
    let toks = |s: &str| -> HashSet<String> {
        ascii_tokens(s)
            .into_iter()
            .filter(|t| !t.is_empty() && !STOP.contains(&t.as_str()))
            .collect()
    };
    let (ta, tb) = (toks(a), toks(b));
    if !ta.is_empty() && !tb.is_empty() {
        let inter = ta.intersection(&tb).count();
        let union = ta.union(&tb).count();
        scores.push(if inter > 0 {
            0.6 + 0.4 * inter as f64 / union as f64
        } else {
            0.0
        });
    }
    scores.into_iter().fold(0.0, f64::max)
}

/// Token terakhir yang terlipat (perkiraan nama keluarga).
pub fn last_name_key(text: &str) -> String {
    let stop = ["al", "el", "bin", "ibn", "the", "ash", "an", "sr", "jr"];
    ascii_tokens(text)
        .into_iter()
        .rev()
        .find(|t| !t.is_empty() && !stop.contains(&t.as_str()))
        .unwrap_or_default()
}

pub fn last_names_match(a: &str, b: &str) -> bool {
    let (la, lb) = (last_name_key(a), last_name_key(b));
    if la.is_empty() || lb.is_empty() {
        return false;
    }
    la == lb || la.contains(&lb) || lb.contains(&la)
}

/// Slug ASCII huruf kecil dengan tanda hubung.
pub fn slugify(text: &str, fallback: &str) -> String {
    let ascii: String = text
        .nfkd()
        .filter(|c| !is_combining_mark(*c))
        .collect::<String>()
        .to_lowercase();
    let mut slug = String::new();
    let mut dash = false;
    for ch in ascii.chars() {
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() {
            slug.push(ch);
            dash = false;
        } else if !dash {
            slug.push('-');
            dash = true;
        }
    }
    let slug = slug.trim_matches('-');
    let cut: String = slug.chars().take(80).collect();
    let cut = cut.trim_matches('-').to_string();
    if cut.is_empty() {
        fallback.to_string()
    } else {
        cut
    }
}

/// Ubah `"1,36,67-114"` menjadi daftar nomor surah terurut unik.
pub fn parse_surah_spec(spec: &str) -> Result<Vec<u32>, String> {
    if spec.trim().is_empty() {
        return Err("daftar surah kosong".into());
    }
    let mut out: BTreeSet<i64> = BTreeSet::new();
    for part in spec.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some((l, r)) = part.split_once('-') {
            let (Ok(mut a), Ok(mut b)) = (l.trim().parse::<i64>(), r.trim().parse::<i64>()) else {
                return Err(format!("rentang surah tidak valid: {part:?}"));
            };
            if a > b {
                std::mem::swap(&mut a, &mut b);
            }
            if b - a > 1000 {
                return Err(format!("rentang surah tidak valid: {part:?}"));
            }
            out.extend(a..=b);
        } else {
            let n = part
                .parse::<i64>()
                .map_err(|_| format!("nomor surah tidak valid: {part:?}"))?;
            out.insert(n);
        }
    }
    let invalid: Vec<i64> = out.iter().copied().filter(|n| !(1..=114).contains(n)).collect();
    if !invalid.is_empty() {
        return Err(format!("nomor surah di luar 1–114: {invalid:?}"));
    }
    if out.is_empty() {
        return Err("daftar surah kosong".into());
    }
    Ok(out.into_iter().map(|n| n as u32).collect())
}

/// Gaya bacaan dari nama moshaf MP3Quran.
pub fn style_of(moshaf_name: &str) -> &'static str {
    let name = moshaf_name.to_lowercase();
    if ["mo'lim", "molim", "muallim", "moalim"]
        .iter()
        .any(|k| name.contains(k))
    {
        "mo'lim"
    } else if name.contains("mojawwad") || name.contains("mujawwad") {
        "mojawwad"
    } else if name.contains("murattal") {
        "murattal"
    } else {
        "lainnya"
    }
}

pub fn is_hafs_murattal(name: &str, rewaya_id: Option<i64>) -> bool {
    let name = name.to_lowercase();
    if let Some(r) = rewaya_id {
        if r != 1 {
            return false;
        }
    }
    name.contains("murattal")
        && !name.contains("mojawwad")
        && !name.contains("mo'lim")
        && (rewaya_id == Some(1) || name.contains("hafs"))
}

/// Pengacak sederhana tanpa dependensi (xorshift, benih dari waktu).
pub fn shuffle<T>(items: &mut [T]) {
    let mut seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15)
        | 1;
    for i in (1..items.len()).rev() {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let j = (seed % (i as u64 + 1)) as usize;
        items.swap(i, j);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fold_and_match() {
        assert_eq!(fold_name("Mishary Alafasy"), "misharialafasi");
        assert!(names_match("alafasy", &["Mishary Rashid Alafasy"]));
        assert!(names_match("alafasi", &["Mishary Alafasy"]));
        assert!(names_match("sudais", &["Abdulrahman Alsudaes"]));
        assert!(!names_match("", &["x"]));
    }

    #[test]
    fn surah_spec() {
        assert_eq!(
            parse_surah_spec("1,36,67-70").unwrap(),
            vec![1, 36, 67, 68, 69, 70]
        );
        assert_eq!(parse_surah_spec("5-3").unwrap(), vec![3, 4, 5]);
        assert!(parse_surah_spec("0").is_err());
        assert!(parse_surah_spec("115").is_err());
        assert!(parse_surah_spec("a").is_err());
        assert!(parse_surah_spec("").is_err());
    }

    #[test]
    fn slug_and_style() {
        assert_eq!(
            slugify("Mishary Alafasy-murattal", "x"),
            "mishary-alafasy-murattal"
        );
        assert_eq!(slugify("", "r1"), "r1");
        assert_eq!(style_of("Rewayat Hafs A'n Assem - Murattal"), "murattal");
        assert_eq!(style_of("Almusshaf Al Mojawwad"), "mojawwad");
        assert!(is_hafs_murattal("Rewayat Hafs A'n Assem - Murattal", Some(1)));
        assert!(!is_hafs_murattal("Rewayat Warsh - Murattal", Some(2)));
    }

    #[test]
    fn ratio_like_difflib() {
        assert!((sequence_ratio("abcd", "bcde") - 0.75).abs() < 1e-9);
        assert!(similarity("Yasser Al-Dosari", "Yasser Al-Dossari") > 0.9);
        assert!(last_names_match(
            "Abdulbasit Abdulsamad",
            "Abdul Basit Abdul Samad"
        ));
    }
}
