//! Command palette (Ctrl+P): search reciters, surahs, collections, groups, stories, and commands.
//!
//! Prefixes: `>` commands, `@` reciters, `#` surahs, `:` jump to surah[:ayah].

use super::app::{App, Tab};
use crate::text::labels::{self, t as translate, Lang};
use crate::text::names::names_match;
use crate::text::rtl;

#[derive(Debug, Clone, PartialEq)]
pub enum PalKind {
    Reciter(i64),
    Mp3Reciter(i64),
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
    vec![
        (
            "play",
            translate("help.play_pause", lang),
            translate("help.space", lang),
        ),
        ("next", translate("palette.next_track", lang), ">"),
        ("prev", translate("palette.previous_track", lang), "<"),
        ("stop", translate("player.stop", lang), "S"),
        ("repeat", translate("palette.cycle_repeat", lang), "r"),
        ("shuffle", translate("palette.shuffle_queue", lang), "s"),
        ("mute", translate("help.mute", lang), "M"),
        ("speed", translate("palette.playback_speed", lang), "V"),
        ("sleep", translate("palette.sleep_timer", lang), "T"),
        ("ambient", translate("ambient.title", lang), "B"),
        ("drawer", translate("palette.open_queue", lang), "q"),
        ("nowplaying", translate("nav.now_playing", lang), "n"),
        ("continue", translate("palette.continue_last", lang), "c"),
        ("lang", translate("palette.switch_language", lang), "L"),
        ("help", translate("palette.keyboard_help", lang), "?"),
        ("theme", translate("palette.pick_theme", lang), ""),
        ("theme_next", translate("palette.next_theme", lang), "Ctrl+T"),
        ("theme_prev", translate("palette.previous_theme", lang), ""),
        ("theme_reload", translate("palette.reload_themes", lang), ""),
        ("quit", translate("help.quit", lang), "Q"),
    ]
}

pub fn items(app: &App, query: &str) -> Vec<PalItem> {
    let lang = app.lang;
    let cat = app.catalog();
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
                group: translate("reading.ayah", lang),
                label: match a {
                    Some(a) => format!("{n}:{a} {name}"),
                    None => format!("{n} {name}"),
                },
                hint: translate("hint.read", lang).into(),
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
                    group: translate("palette.go", lang),
                    label,
                    hint: format!("{}", t.index() + 1),
                    kind: PalKind::Section(t),
                });
            }
        }
        for (key, label, hint) in cmds(lang) {
            if m(&[label, key]) {
                out.push(PalItem {
                    group: translate("palette.command", lang),
                    label: label.into(),
                    hint: hint.into(),
                    kind: PalKind::Cmd(key),
                });
            }
        }
    }
    if want('>') && !rest.is_empty() {
        let group = translate("theme.title", lang);
        for th in &app.themes.themes {
            let label = labels::format("palette.theme_name", lang, &[("theme", &th.name)]);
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
                    group: translate("palette.recent", lang),
                    label: f.title.clone(),
                    hint: f
                        .surah
                        .map(|s| {
                            labels::format("reading.surah_number_lower", lang, &[("surah", &s.to_string())])
                        })
                        .unwrap_or_default(),
                    kind,
                });
            }
        }
        recent.extend(out);
        return recent;
    }
    if want('@') {
        if cat.reciters.is_empty() {
            if let Some(mp3) = app.mp3.as_deref() {
                for reciter in crate::providers::mp3quran::reciter_hits(mp3, rest)
                    .into_iter()
                    .take(MAX.saturating_sub(out.len()))
                {
                    out.push(PalItem {
                        group: translate("catalog.reciter", lang),
                        label: reciter.name.clone(),
                        hint: "MP3Quran".into(),
                        kind: PalKind::Mp3Reciter(reciter.id),
                    });
                }
            }
        }
        for r in &cat.reciters {
            let mut hay: Vec<&str> = vec![&r.name];
            hay.extend(r.name_other_languages.iter().map(|s| s.as_str()));
            if m(&hay) {
                out.push(PalItem {
                    group: translate("catalog.reciter", lang),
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
                    group: translate("nav.surah", lang),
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
                    group: translate("palette.collection", lang),
                    label: c.title.clone(),
                    hint: labels::format(
                        "catalog.track_count",
                        lang,
                        &[("count", &c.track_count.to_string())],
                    ),
                    kind: PalKind::Collection(c.slug.clone()),
                });
            }
        }
        for g in &cat.reciter_collections {
            if m(&[&g.title, &g.slug]) {
                out.push(PalItem {
                    group: translate("catalog.group", lang),
                    label: g.title.clone(),
                    hint: labels::format(
                        "catalog.reciter_count",
                        lang,
                        &[("count", &g.reciter_ids.len().to_string())],
                    ),
                    kind: PalKind::Group(g.slug.clone()),
                });
            }
        }
        for s in &cat.audio_stories {
            if m(&[&s.title, s.slug.as_deref().unwrap_or("")]) {
                out.push(PalItem {
                    group: translate("nav.story_short", lang),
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
    use crate::text::rtl::RtlOverrides;

    fn app() -> (tempfile::TempDir, App) {
        let dir = tempfile::tempdir().unwrap();
        let s = Settings {
            out_dir: dir.path().join("out").display().to_string(),
            ..Settings::default()
        };
        let a = App::with_catalog(
            s,
            RtlOverrides::default(),
            dir.path().join("library.json"),
            None,
            crate::tui::catalog_app::test_catalog(),
        );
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
