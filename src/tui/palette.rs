//! Command palette (Ctrl+P): search reciters, surahs, collections, groups, stories, and commands.
//!
//! Prefixes: `>` commands, `@` reciters, `#` surahs, `:` jump to surah[:ayah].

use super::app::{App, Tab};
use crate::labels::Lang;
use crate::names::names_match;
use crate::quranify::catalog;
use crate::rtl;

#[derive(Debug, Clone, PartialEq)]
pub enum PalKind {
    Reciter(i64),
    Surah(u32),
    Collection(String),
    Group(String),
    Story(i64),
    Section(Tab),
    /// Open the surah (and ayah) reading in "Now playing".
    Read(u32, Option<u32>),
    Cmd(&'static str),
    /// Apply + save a theme (id).
    Theme(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct PalItem {
    /// Short category ("Reciter", "Surah", …).
    pub group: &'static str,
    pub label: String,
    /// Right-hand text (Arabic already shaped, or a shortcut).
    pub hint: String,
    pub kind: PalKind,
}

const MAX: usize = 60;

fn cmds(lang: Lang) -> Vec<(&'static str, &'static str, &'static str)> {
    let id = lang == Lang::Id;
    vec![
        (
            "play",
            if id { "Putar / jeda" } else { "Play / pause" },
            if id { "Spasi" } else { "Space" },
        ),
        ("next", if id { "Trek berikutnya" } else { "Next track" }, ">"),
        ("prev", if id { "Trek sebelumnya" } else { "Previous track" }, "<"),
        ("stop", "Stop", "S"),
        (
            "repeat",
            if id {
                "Ganti mode ulang"
            } else {
                "Cycle repeat mode"
            },
            "r",
        ),
        ("shuffle", if id { "Acak antrean" } else { "Shuffle queue" }, "s"),
        ("mute", if id { "Bisu / suarakan" } else { "Mute / unmute" }, "M"),
        (
            "speed",
            if id { "Kecepatan putar" } else { "Playback speed" },
            "V",
        ),
        ("sleep", if id { "Timer tidur" } else { "Sleep timer" }, "T"),
        (
            "ambient",
            if id { "Suara latar" } else { "Background sounds" },
            "B",
        ),
        ("drawer", if id { "Buka antrean" } else { "Open queue" }, "q"),
        (
            "nowplaying",
            if id { "Sedang diputar" } else { "Now playing" },
            "n",
        ),
        (
            "continue",
            if id { "Lanjutkan terakhir" } else { "Continue last" },
            "c",
        ),
        (
            "lang",
            if id {
                "Bahasa: English"
            } else {
                "Language: Bahasa Indonesia"
            },
            "L",
        ),
        ("help", if id { "Bantuan pintasan" } else { "Keyboard help" }, "?"),
        (
            "theme",
            if id {
                "Tema… (pilih dengan pratinjau)"
            } else {
                "Theme… (pick with preview)"
            },
            "",
        ),
        (
            "theme_next",
            if id { "Tema berikutnya" } else { "Next theme" },
            "Ctrl+T",
        ),
        (
            "theme_prev",
            if id { "Tema sebelumnya" } else { "Previous theme" },
            "",
        ),
        (
            "theme_reload",
            if id {
                "Tema: muat ulang berkas kustom"
            } else {
                "Theme: reload custom files"
            },
            "",
        ),
        ("quit", if id { "Keluar" } else { "Quit" }, "Q"),
    ]
}

pub fn items(app: &App, query: &str) -> Vec<PalItem> {
    let lang = app.lang;
    let cat = catalog();
    let q = query.trim();
    let (prefix, rest) = match q.chars().next() {
        Some(c @ ('>' | '@' | '#' | ':')) => (Some(c), q[c.len_utf8()..].trim()),
        _ => (None, q),
    };
    let mut out = Vec::new();
    if prefix == Some(':') {
        let mut it = rest.split([':', ' ', '.']).filter(|s| !s.is_empty());
        let s = it.next().and_then(|s| s.parse::<u32>().ok());
        let a = it.next().and_then(|s| s.parse::<u32>().ok());
        if let Some(n) = s.filter(|n| (1..=114).contains(n)) {
            let name = cat
                .surah(n)
                .map(|s| s.transliteration.clone())
                .unwrap_or_default();
            out.push(PalItem {
                group: if lang == Lang::Id { "Ayat" } else { "Ayah" },
                label: match a {
                    Some(a) => format!("{n}:{a} {name}"),
                    None => format!("{n} {name}"),
                },
                hint: if lang == Lang::Id { "baca" } else { "read" }.into(),
                kind: PalKind::Read(n, a),
            });
        }
        return out;
    }
    let want = |p: char| prefix.is_none() || prefix == Some(p);
    let m = |cands: &[&str]| rest.is_empty() || names_match(rest, cands);
    if want('>') {
        for t in Tab::SECTIONS {
            let label = t.label(lang).to_string();
            if m(&[&label]) {
                out.push(PalItem {
                    group: if lang == Lang::Id { "Buka" } else { "Go" },
                    label,
                    hint: format!("{}", t.index() + 1),
                    kind: PalKind::Section(t),
                });
            }
        }
        for (key, label, hint) in cmds(lang) {
            if m(&[label, key]) {
                out.push(PalItem {
                    group: if lang == Lang::Id { "Perintah" } else { "Command" },
                    label: label.into(),
                    hint: hint.into(),
                    kind: PalKind::Cmd(key),
                });
            }
        }
    }
    if want('>') && !rest.is_empty() {
        let group = if lang == Lang::Id { "Tema" } else { "Theme" };
        for th in &app.themes.themes {
            let label = format!("{group}: {}", th.name);
            let c1 = format!("tema {}", th.id);
            let c2 = format!("theme {}", th.id);
            if m(&[&label, &c1, &c2, &th.name]) {
                let mut hint = format!("{} {}", th.kind.icon(), th.kind.label(lang == Lang::Id));
                if th.id == app.theme_id {
                    hint = format!("✓ {hint}");
                }
                out.push(PalItem {
                    group,
                    label,
                    hint,
                    kind: PalKind::Theme(th.id.clone()),
                });
            }
        }
    }
    if prefix == Some('>') {
        return out;
    }
    // Empty: recent items first so the palette is useful right away.
    if rest.is_empty() && prefix.is_none() {
        let mut recent = Vec::new();
        for f in app.library.recent.iter().take(5) {
            let kind = match f.kind.as_str() {
                "reciter" => f.id.as_i64().map(PalKind::Reciter),
                "collection" => f.id.as_str().map(|s| PalKind::Collection(s.into())),
                "story" => f.id.as_i64().map(PalKind::Story),
                _ => None,
            };
            if let Some(kind) = kind {
                recent.push(PalItem {
                    group: if lang == Lang::Id {
                        "Baru diputar"
                    } else {
                        "Recent"
                    },
                    label: f.title.clone(),
                    hint: f.surah.map(|s| format!("surah {s}")).unwrap_or_default(),
                    kind,
                });
            }
        }
        recent.extend(out);
        return recent;
    }
    if want('@') {
        for r in &cat.reciters {
            let mut hay: Vec<&str> = vec![&r.name];
            hay.extend(r.name_other_languages.iter().map(|s| s.as_str()));
            if m(&hay) {
                out.push(PalItem {
                    group: "Reciter",
                    label: r.name.clone(),
                    hint: r.country_name.clone().unwrap_or_default(),
                    kind: PalKind::Reciter(r.id),
                });
            }
            if out.len() >= MAX {
                return out;
            }
        }
    }
    if want('#') {
        for s in &cat.surahs {
            let meaning = super::qf::surah_meaning(cat, s.id, lang);
            let num = s.id.to_string();
            if rest.is_empty() || rest == num || m(&[&s.transliteration, &meaning, &s.name_arabic]) {
                out.push(PalItem {
                    group: "Surah",
                    label: format!("{} {} — {meaning}", s.id, s.transliteration),
                    hint: rtl::shape_arabic(&s.name_arabic, app.rtl),
                    kind: PalKind::Surah(s.id),
                });
            }
            if out.len() >= MAX {
                return out;
            }
        }
    }
    if prefix.is_none() {
        for c in &cat.surah_collections {
            if m(&[&c.title, &c.slug, &c.subtitle]) {
                out.push(PalItem {
                    group: if lang == Lang::Id { "Koleksi" } else { "Collection" },
                    label: c.title.clone(),
                    hint: format!("{} trek", c.track_count),
                    kind: PalKind::Collection(c.slug.clone()),
                });
            }
        }
        for g in &cat.reciter_collections {
            if m(&[&g.title, &g.slug]) {
                out.push(PalItem {
                    group: if lang == Lang::Id { "Grup" } else { "Group" },
                    label: g.title.clone(),
                    hint: format!("{} qari", g.reciter_ids.len()),
                    kind: PalKind::Group(g.slug.clone()),
                });
            }
        }
        for s in &cat.audio_stories {
            if m(&[&s.title, s.slug.as_deref().unwrap_or("")]) {
                out.push(PalItem {
                    group: if lang == Lang::Id { "Cerita" } else { "Story" },
                    label: s.title.clone(),
                    hint: String::new(),
                    kind: PalKind::Story(s.id),
                });
            }
        }
    }
    out.truncate(MAX);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::Settings;
    use crate::rtl::RtlOverrides;

    fn app() -> (tempfile::TempDir, App) {
        let dir = tempfile::tempdir().unwrap();
        let s = Settings {
            out_dir: dir.path().join("out").display().to_string(),
            ..Settings::default()
        };
        let a = App::new(s, RtlOverrides::default(), dir.path().join("library.json"), None);
        (dir, a)
    }

    #[test]
    fn prefixes_filter_kinds() {
        let (_d, a) = app();
        let all = items(&a, "");
        assert!(all.iter().any(|i| matches!(i.kind, PalKind::Section(Tab::Home))));
        let r = items(&a, "@yasser");
        assert!(!r.is_empty() && r.iter().all(|i| matches!(i.kind, PalKind::Reciter(_))));
        let s = items(&a, "#kahf");
        assert_eq!(s.first().map(|i| i.kind.clone()), Some(PalKind::Surah(18)));
        let c = items(&a, ">quit");
        assert_eq!(c.first().map(|i| i.kind.clone()), Some(PalKind::Cmd("quit")));
        // Indonesian labels still match when the UI language is Indonesian
        let mut a = a;
        a.lang = Lang::Id;
        let c = items(&a, ">keluar");
        assert_eq!(c.first().map(|i| i.kind.clone()), Some(PalKind::Cmd("quit")));
        assert_eq!(items(&a, ":2:255")[0].kind, PalKind::Read(2, Some(255)));
        assert!(items(&a, ":999").is_empty());
        let mixed = items(&a, "sleep");
        assert!(mixed.iter().any(|i| matches!(i.kind, PalKind::Collection(_))));
    }
}
