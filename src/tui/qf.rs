//! Quranify browse model (like the website): home, reciters, surahs,
//! collections, stories, groups, favorites. Pure data → easy to test.

use std::collections::BTreeSet;

use serde_json::json;

use crate::labels::{t, Lang};
use crate::library::Library;
use crate::names::names_match;
use crate::quranify::{Access, QfCatalog, QfReciter};
use crate::rtl::{self, RtlOptions};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    Home,
    Reciters,
    Reciter(i64),
    Surahs,
    Surah(u32),
    Collections,
    Collection(String),
    Groups,
    Group(String),
    Stories,
    Favorites,
}

impl View {
    pub fn name(&self) -> &'static str {
        match self {
            View::Home => "home",
            View::Reciters => "reciters",
            View::Reciter(_) => "reciter",
            View::Surahs => "surahs",
            View::Surah(_) => "surah",
            View::Collections => "collections",
            View::Collection(_) => "collection",
            View::Groups => "groups",
            View::Group(_) => "group",
            View::Stories => "stories",
            View::Favorites => "favorites",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum RowAction {
    None,
    Goto(View),
    OpenReciter(i64),
    OpenSurah(u32),
    OpenCollection(String),
    OpenGroup(String),
    /// Play a reciter's surah (start at this surah, continue with the next ones).
    PlayReciterSurah(i64, u32),
    /// Play a reciter-collection track (index into collection_tracks, wrapping).
    PlayReciterTrack(i64, usize),
    PlayCollection(String, usize),
    PlayStory(i64),
}

#[derive(Debug, Clone)]
pub struct Row {
    pub cells: Vec<String>,
    pub action: RowAction,
    /// Section heading row (cannot be selected for playback).
    pub section: bool,
}

impl Row {
    fn new(cells: Vec<String>, action: RowAction) -> Self {
        Row {
            cells,
            action,
            section: false,
        }
    }
    fn section(title: String) -> Self {
        Row {
            cells: vec![format!("── {title} ──")],
            action: RowAction::None,
            section: true,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Filters {
    pub group: Option<String>,
    pub country: Option<String>,
    pub riwayah: Option<String>,
}

pub struct Browse {
    pub view: View,
    pub stack: Vec<(View, usize, String)>,
    pub rows: Vec<Row>,
    pub columns: Vec<String>,
    pub header: String,
    pub crumb: String,
    pub query: String,
    pub filters: Filters,
    pub selected: usize,
    /// Selected moshaf (index) for the reciter view.
    pub moshaf_idx: usize,
}

impl Default for Browse {
    fn default() -> Self {
        Self::new()
    }
}

pub struct Ctx<'a> {
    pub cat: &'a QfCatalog,
    pub lib: &'a Library,
    pub lang: Lang,
    pub rtl: RtlOptions,
}

fn country(r: &QfReciter) -> String {
    r.country_name
        .clone()
        .or_else(|| r.country_code.clone())
        .unwrap_or_default()
}

fn access_label(r: &QfReciter, lang: Lang) -> String {
    match r.access() {
        Access::Stream => t("playable", lang).into(),
        Access::StreamCollection => t("collection_only", lang).into(),
        Access::NoAudio => t("no_audio", lang).into(),
    }
}

fn place(rev: &str, lang: Lang) -> String {
    match rev.to_lowercase().as_str() {
        "meccan" | "makkiyah" | "mecca" => t("meccan", lang).into(),
        "medinan" | "madaniyah" | "medina" => t("medinan", lang).into(),
        other => other.into(),
    }
}

pub fn surah_meaning(cat: &QfCatalog, n: u32, lang: Lang) -> String {
    cat.surah(n)
        .map(|s| match lang {
            Lang::Id => s.translation_id.clone().unwrap_or_else(|| s.translation.clone()),
            Lang::En => s.translation.clone(),
        })
        .unwrap_or_default()
}

/// Surah number from the selected moshaf or collection track.
pub fn reciter_surahs(r: &QfReciter, moshaf_idx: usize) -> Vec<u32> {
    let usable: Vec<_> = r.moshafs.iter().filter(|m| !m.surah_list.is_empty()).collect();
    if let Some(m) = usable.get(moshaf_idx.min(usable.len().saturating_sub(1))) {
        let mut v: Vec<u32> = m.surah_list.iter().map(|s| s.surah_number).collect();
        v.sort_unstable();
        v.dedup();
        return v;
    }
    Vec::new()
}

pub fn usable_moshafs(r: &QfReciter) -> Vec<&crate::quranify::QfMoshaf> {
    r.moshafs.iter().filter(|m| !m.surah_list.is_empty()).collect()
}

impl Browse {
    pub fn new() -> Self {
        Browse {
            view: View::Home,
            stack: Vec::new(),
            rows: Vec::new(),
            columns: Vec::new(),
            header: String::new(),
            crumb: String::new(),
            query: String::new(),
            filters: Filters::default(),
            selected: 0,
            moshaf_idx: 0,
        }
    }

    pub fn open(&mut self, view: View, ctx: &Ctx, push: bool) {
        if push && self.view != view {
            self.stack
                .push((self.view.clone(), self.selected, std::mem::take(&mut self.query)));
        }
        if !matches!(view, View::Reciter(_)) || self.view != view {
            self.moshaf_idx = 0;
        }
        self.view = view;
        self.selected = 0;
        self.rebuild(ctx);
        self.select_first_actionable();
    }

    /// Go back to the previous view. False if already on home.
    pub fn back(&mut self, ctx: &Ctx) -> bool {
        if !self.query.is_empty() {
            self.query.clear();
            self.rebuild(ctx);
            return true;
        }
        match self.stack.pop() {
            Some((v, sel, query)) => {
                self.view = v;
                self.query = query;
                self.rebuild(ctx);
                self.selected = sel.min(self.rows.len().saturating_sub(1));
                true
            }
            None if self.view != View::Home => {
                self.view = View::Home;
                self.rebuild(ctx);
                self.select_first_actionable();
                true
            }
            None => false,
        }
    }

    pub fn select_first_actionable(&mut self) {
        self.selected = self.rows.iter().position(|r| !r.section).unwrap_or(0);
    }

    pub fn move_sel(&mut self, delta: i64) {
        if self.rows.is_empty() {
            self.selected = 0;
            return;
        }
        let n = self.rows.len() as i64;
        let mut i = (self.selected as i64 + delta).clamp(0, n - 1);
        // skip heading rows
        let step = if delta >= 0 { 1 } else { -1 };
        while self.rows[i as usize].section {
            let j = i + step;
            if j < 0 || j >= n {
                break;
            }
            i = j;
        }
        self.selected = i as usize;
    }

    pub fn current_action(&self) -> RowAction {
        self.rows
            .get(self.selected)
            .map(|r| r.action.clone())
            .unwrap_or(RowAction::None)
    }

    pub fn track_rows(&self) -> usize {
        self.rows.iter().filter(|r| !r.section).count()
    }

    fn reciter_visible(&self, r: &QfReciter, ctx: &Ctx) -> bool {
        if let Some(g) = &self.filters.group {
            if !r.groups.iter().any(|x| x == g) {
                return false;
            }
        }
        if let Some(c) = &self.filters.country {
            if &country(r) != c {
                return false;
            }
        }
        if let Some(w) = &self.filters.riwayah {
            if !r.moshafs.iter().any(|m| &m.name == w) {
                return false;
            }
        }
        if self.query.trim().is_empty() {
            return true;
        }
        let mut hay: Vec<String> = vec![r.name.clone(), country(r), r.id.to_string(), r.riwayah()];
        hay.extend(r.name_other_languages.iter().cloned());
        hay.extend(r.groups.iter().cloned());
        let refs: Vec<&str> = hay.iter().map(|s| s.as_str()).collect();
        let _ = ctx;
        names_match(&self.query, &refs)
    }

    pub fn filter_values(&self, kind: &str, ctx: &Ctx) -> Vec<String> {
        let mut set = BTreeSet::new();
        for r in &ctx.cat.reciters {
            match kind {
                "group" => set.extend(r.groups.iter().cloned()),
                "country" => {
                    let c = country(r);
                    if !c.is_empty() {
                        set.insert(c);
                    }
                }
                _ => set.extend(r.moshafs.iter().map(|m| m.name.clone()).filter(|s| !s.is_empty())),
            }
        }
        set.into_iter().collect()
    }

    /// Cycle to the next filter value (None → value 1 → … → None).
    pub fn cycle_filter(&mut self, kind: &str, ctx: &Ctx) {
        let values = self.filter_values(kind, ctx);
        let slot = match kind {
            "group" => &mut self.filters.group,
            "country" => &mut self.filters.country,
            _ => &mut self.filters.riwayah,
        };
        *slot = match slot.as_ref().and_then(|v| values.iter().position(|x| x == v)) {
            None => values.first().cloned(),
            Some(i) => values.get(i + 1).cloned(),
        };
        if self.view != View::Reciters {
            self.open(View::Reciters, ctx, true);
        } else {
            self.rebuild(ctx);
            self.select_first_actionable();
        }
    }

    pub fn rebuild(&mut self, ctx: &Ctx) {
        let lang = ctx.lang;
        let cat = ctx.cat;
        let mut rows = Vec::new();
        let columns: Vec<String>;
        let crumb_home = t("home", lang).to_string();
        let (header, crumb) = match self.view.clone() {
            View::Home => {
                columns = vec![t("name", lang).into(), t("status", lang).into(), "".into()];
                if !ctx.lib.favorites.is_empty() {
                    rows.push(Row::section(t("favorites", lang).into()));
                    for f in ctx.lib.favorites.iter().take(5) {
                        rows.push(Row::new(
                            vec![format!("★ {}", f.title), f.kind.clone(), String::new()],
                            lib_action(&f.kind, &f.id),
                        ));
                    }
                }
                if !ctx.lib.recent.is_empty() {
                    rows.push(Row::section(t("recent", lang).into()));
                    for f in ctx.lib.recent.iter().take(5) {
                        let action = match (f.kind.as_str(), f.surah) {
                            ("reciter", Some(s)) => {
                                f.id.as_i64()
                                    .map(|id| RowAction::PlayReciterSurah(id, s))
                                    .unwrap_or(RowAction::None)
                            }
                            _ => lib_action(&f.kind, &f.id),
                        };
                        rows.push(Row::new(
                            vec![format!("↺ {}", f.title), f.kind.clone(), String::new()],
                            action,
                        ));
                    }
                }
                rows.push(Row::section(t("top", lang).into()));
                if let Some(g) = cat.group("top-reciters") {
                    for id in &g.reciter_ids {
                        if let Some(r) = cat.reciter(*id) {
                            rows.push(Row::new(
                                vec![
                                    r.name.clone(),
                                    country(r),
                                    if r.playable() {
                                        r.riwayah()
                                    } else {
                                        access_label(r, lang)
                                    },
                                ],
                                RowAction::OpenReciter(r.id),
                            ));
                        }
                    }
                }
                rows.push(Row::new(
                    vec![
                        format!("» {} ({})", t("reciters", lang), cat.reciters.len()),
                        String::new(),
                        String::new(),
                    ],
                    RowAction::Goto(View::Reciters),
                ));
                rows.push(Row::new(
                    vec![
                        format!("» {} (114)", t("surahs", lang)),
                        String::new(),
                        String::new(),
                    ],
                    RowAction::Goto(View::Surahs),
                ));
                rows.push(Row::section(t("groups", lang).into()));
                for g in &cat.reciter_collections {
                    rows.push(Row::new(
                        vec![
                            g.title.clone(),
                            format!("{} {}", g.reciter_ids.len(), t("listed", lang)),
                            String::new(),
                        ],
                        RowAction::OpenGroup(g.slug.clone()),
                    ));
                }
                rows.push(Row::section(t("collections", lang).into()));
                for c in &cat.surah_collections {
                    rows.push(Row::new(
                        vec![
                            c.title.clone(),
                            format!("{} {}", c.track_count, t("tracks", lang)),
                            c.subtitle.clone(),
                        ],
                        RowAction::OpenCollection(c.slug.clone()),
                    ));
                }
                rows.push(Row::section(t("stories", lang).into()));
                for s in &cat.audio_stories {
                    let st = if s.is_free_preview() {
                        t("free_preview", lang)
                    } else {
                        t("gated", lang)
                    };
                    rows.push(Row::new(
                        vec![s.title.clone(), st.into(), String::new()],
                        RowAction::PlayStory(s.id),
                    ));
                }
                (format!("Quranify — {}", t("home_blurb", lang)), crumb_home)
            }
            View::Reciters => {
                columns = vec![
                    "ID".into(),
                    t("name", lang).into(),
                    t("country", lang).into(),
                    t("status", lang).into(),
                    t("riwayah", lang).into(),
                ];
                for r in &cat.reciters {
                    if !self.reciter_visible(r, ctx) {
                        continue;
                    }
                    let fav = if ctx.lib.is_favorite("reciter", &json!(r.id)) {
                        "★ "
                    } else {
                        ""
                    };
                    rows.push(Row::new(
                        vec![
                            r.id.to_string(),
                            format!("{fav}{}", r.name),
                            country(r),
                            access_label(r, lang),
                            r.riwayah(),
                        ],
                        RowAction::OpenReciter(r.id),
                    ));
                }
                let mut f = Vec::new();
                if let Some(g) = &self.filters.group {
                    f.push(format!("{}: {g}", t("group", lang)));
                }
                if let Some(c) = &self.filters.country {
                    f.push(format!("{}: {c}", t("country", lang)));
                }
                if let Some(w) = &self.filters.riwayah {
                    f.push(format!("{}: {w}", t("riwayah", lang)));
                }
                let filt = if f.is_empty() {
                    format!("{}: {}", t("all", lang), cat.reciters.len())
                } else {
                    f.join(" · ")
                };
                (
                    format!("{} — {} ({filt})", t("reciters", lang), rows.len()),
                    format!("{crumb_home} › {}", t("reciters", lang)),
                )
            }
            View::Reciter(id) => {
                let Some(r) = cat.reciter(id) else {
                    self.rows.clear();
                    return;
                };
                let fav = if ctx.lib.is_favorite("reciter", &json!(r.id)) {
                    " ★"
                } else {
                    ""
                };
                let moshafs = usable_moshafs(r);
                let crumb = format!("{crumb_home} › {} › {}", t("reciters", lang), r.name);
                if !moshafs.is_empty() {
                    columns = vec![
                        "#".into(),
                        t("latin", lang).into(),
                        t("arabic", lang).into(),
                        t("meaning", lang).into(),
                        t("ayahs", lang).into(),
                        t("place", lang).into(),
                    ];
                    let idx = self.moshaf_idx.min(moshafs.len() - 1);
                    for n in reciter_surahs(r, idx) {
                        let s = cat.surah(n);
                        rows.push(Row::new(
                            vec![
                                format!("{n:>3}"),
                                s.map(|s| s.transliteration.clone()).unwrap_or_default(),
                                s.map(|s| rtl::shape_arabic(&s.name_arabic, ctx.rtl))
                                    .unwrap_or_default(),
                                surah_meaning(cat, n, lang),
                                s.map(|s| s.total_verses.to_string()).unwrap_or_default(),
                                s.map(|s| place(&s.revelation_type, lang)).unwrap_or_default(),
                            ],
                            RowAction::PlayReciterSurah(r.id, n),
                        ));
                    }
                    let m = moshafs[idx];
                    let more = if moshafs.len() > 1 {
                        format!("  [{}/{} m]", idx + 1, moshafs.len())
                    } else {
                        String::new()
                    };
                    (
                        format!(
                            "{}{fav} · {} · {}: {}{more} · {} {}",
                            r.name,
                            country(r),
                            t("riwayah", lang),
                            if m.name.is_empty() { "-" } else { &m.name },
                            rows.len(),
                            t("surahs", lang)
                        ),
                        crumb,
                    )
                } else if !r.collection_tracks.is_empty() {
                    columns = vec![
                        "#".into(),
                        t("name", lang).into(),
                        t("arabic", lang).into(),
                        t("collections", lang).into(),
                    ];
                    for (i, tr) in r.collection_tracks.iter().enumerate() {
                        let n = tr.surah_number.unwrap_or(0);
                        let ar = cat
                            .surah(n)
                            .map(|s| rtl::shape_arabic(&s.name_arabic, ctx.rtl))
                            .unwrap_or_default();
                        rows.push(Row::new(
                            vec![
                                format!("{:>3}", if n > 0 { n.to_string() } else { "-".into() }),
                                tr.title.clone(),
                                ar,
                                tr.collection_title.clone().unwrap_or_default(),
                            ],
                            RowAction::PlayReciterTrack(r.id, i),
                        ));
                    }
                    (
                        format!(
                            "{}{fav} · {} · {} · {} {}",
                            r.name,
                            country(r),
                            t("collection_only", lang),
                            rows.len(),
                            t("tracks", lang)
                        ),
                        crumb,
                    )
                } else {
                    columns = vec![t("status", lang).into()];
                    let reason = r.reason.clone().unwrap_or_else(|| t("no_audio", lang).into());
                    (
                        format!(
                            "{}{fav} · {} — {reason}. quranify only, view on quranify.pro",
                            r.name,
                            t("no_audio", lang)
                        ),
                        crumb,
                    )
                }
            }
            View::Surahs => {
                columns = vec![
                    "#".into(),
                    t("latin", lang).into(),
                    t("arabic", lang).into(),
                    t("meaning", lang).into(),
                    t("ayahs", lang).into(),
                    t("place", lang).into(),
                ];
                for s in &cat.surahs {
                    let meaning = surah_meaning(cat, s.id, lang);
                    if !self.query.trim().is_empty()
                        && !names_match(
                            &self.query,
                            &[
                                &s.transliteration,
                                &meaning,
                                &s.translation,
                                &s.id.to_string(),
                                &s.name_arabic,
                            ],
                        )
                    {
                        continue;
                    }
                    rows.push(Row::new(
                        vec![
                            format!("{:>3}", s.id),
                            s.transliteration.clone(),
                            rtl::shape_arabic(&s.name_arabic, ctx.rtl),
                            meaning,
                            s.total_verses.to_string(),
                            place(&s.revelation_type, lang),
                        ],
                        RowAction::OpenSurah(s.id),
                    ));
                }
                (
                    format!("{} — {}", t("surahs", lang), rows.len()),
                    format!("{crumb_home} › {}", t("surahs", lang)),
                )
            }
            View::Surah(n) => {
                columns = vec![
                    "ID".into(),
                    t("name", lang).into(),
                    t("country", lang).into(),
                    t("riwayah", lang).into(),
                ];
                for r in &cat.reciters {
                    if !r.has_surah(n) || !r.playable() {
                        continue;
                    }
                    if !self.query.trim().is_empty() && !self.reciter_visible(r, ctx) {
                        continue;
                    }
                    rows.push(Row::new(
                        vec![r.id.to_string(), r.name.clone(), country(r), r.riwayah()],
                        RowAction::PlayReciterSurah(r.id, n),
                    ));
                }
                let s = cat.surah(n);
                let title = s
                    .map(|s| {
                        format!(
                            "{} {} {} · {} · {} {}",
                            s.id,
                            s.transliteration,
                            rtl::shape_arabic(&s.name_arabic, ctx.rtl),
                            surah_meaning(cat, n, lang),
                            s.total_verses,
                            t("ayahs", lang)
                        )
                    })
                    .unwrap_or_else(|| n.to_string());
                (
                    format!("{title} — {} {}", rows.len(), t("listed", lang)),
                    format!(
                        "{crumb_home} › {} › {}",
                        t("surahs", lang),
                        s.map(|s| s.transliteration.clone()).unwrap_or_default()
                    ),
                )
            }
            View::Collections => {
                columns = vec![t("name", lang).into(), t("tracks", lang).into(), "".into()];
                for c in &cat.surah_collections {
                    if !self.query.trim().is_empty()
                        && !names_match(&self.query, &[&c.title, &c.slug, &c.subtitle])
                    {
                        continue;
                    }
                    let fav = if ctx.lib.is_favorite("collection", &json!(c.slug)) {
                        "★ "
                    } else {
                        ""
                    };
                    rows.push(Row::new(
                        vec![
                            format!("{fav}{}", c.title),
                            c.track_count.to_string(),
                            c.subtitle.clone(),
                        ],
                        RowAction::OpenCollection(c.slug.clone()),
                    ));
                }
                (
                    format!("{} — {}", t("collections", lang), rows.len()),
                    format!("{crumb_home} › {}", t("collections", lang)),
                )
            }
            View::Collection(slug) => {
                columns = vec![
                    "#".into(),
                    t("name", lang).into(),
                    t("reciter", lang).into(),
                    t("status", lang).into(),
                ];
                let Some(c) = cat.collection(&slug) else {
                    self.rows.clear();
                    return;
                };
                for (i, tr) in c.tracks.iter().enumerate() {
                    let st = if tr.audio_url.as_deref().is_some_and(|u| !u.is_empty()) {
                        t("playable", lang)
                    } else {
                        t("gated", lang)
                    };
                    rows.push(Row::new(
                        vec![
                            format!("{:>2}", i + 1),
                            tr.title.clone(),
                            tr.reciter_name.clone().unwrap_or_default(),
                            st.into(),
                        ],
                        RowAction::PlayCollection(slug.clone(), i),
                    ));
                }
                (
                    format!(
                        "{} — {} {} · {}",
                        c.title,
                        c.track_count,
                        t("tracks", lang),
                        c.description
                    ),
                    format!("{crumb_home} › {} › {}", t("collections", lang), c.title),
                )
            }
            View::Groups => {
                columns = vec![t("name", lang).into(), t("listed", lang).into()];
                for g in &cat.reciter_collections {
                    rows.push(Row::new(
                        vec![g.title.clone(), g.reciter_ids.len().to_string()],
                        RowAction::OpenGroup(g.slug.clone()),
                    ));
                }
                (
                    format!("{} — {}", t("groups", lang), rows.len()),
                    format!("{crumb_home} › {}", t("groups", lang)),
                )
            }
            View::Group(slug) => {
                columns = vec![
                    "ID".into(),
                    t("name", lang).into(),
                    t("country", lang).into(),
                    t("status", lang).into(),
                ];
                let g = cat.group(&slug);
                for id in g.map(|g| g.reciter_ids.clone()).unwrap_or_default() {
                    if let Some(r) = cat.reciter(id) {
                        rows.push(Row::new(
                            vec![
                                r.id.to_string(),
                                r.name.clone(),
                                country(r),
                                access_label(r, lang),
                            ],
                            RowAction::OpenReciter(r.id),
                        ));
                    }
                }
                let title = g.map(|g| g.title.clone()).unwrap_or(slug);
                (
                    format!("{title} — {} {}", rows.len(), t("listed", lang)),
                    format!("{crumb_home} › {} › {title}", t("groups", lang)),
                )
            }
            View::Stories => {
                columns = vec![t("name", lang).into(), t("status", lang).into(), "".into()];
                for s in &cat.audio_stories {
                    let st = if s.is_free_preview() {
                        t("free_preview", lang)
                    } else {
                        t("gated", lang)
                    };
                    rows.push(Row::new(
                        vec![
                            s.title.clone(),
                            st.into(),
                            s.description.chars().take(80).collect(),
                        ],
                        RowAction::PlayStory(s.id),
                    ));
                }
                (
                    format!("{} — {}", t("stories", lang), rows.len()),
                    format!("{crumb_home} › {}", t("stories", lang)),
                )
            }
            View::Favorites => {
                columns = vec![t("name", lang).into(), "".into()];
                rows.push(Row::section(t("favorites", lang).into()));
                for f in &ctx.lib.favorites {
                    rows.push(Row::new(
                        vec![format!("★ {}", f.title), f.kind.clone()],
                        lib_action(&f.kind, &f.id),
                    ));
                }
                rows.push(Row::section(t("recent", lang).into()));
                for f in &ctx.lib.recent {
                    let action = match (f.kind.as_str(), f.surah) {
                        ("reciter", Some(s)) => {
                            f.id.as_i64()
                                .map(|id| RowAction::PlayReciterSurah(id, s))
                                .unwrap_or(RowAction::None)
                        }
                        _ => lib_action(&f.kind, &f.id),
                    };
                    rows.push(Row::new(vec![format!("↺ {}", f.title), f.kind.clone()], action));
                }
                (
                    format!(
                        "{} {} · {} {}",
                        ctx.lib.favorites.len(),
                        t("favorites", lang),
                        ctx.lib.recent.len(),
                        t("recent", lang)
                    ),
                    format!("{crumb_home} › {}", t("favorites", lang)),
                )
            }
        };
        self.rows = rows;
        self.columns = columns;
        self.header = header;
        self.crumb = crumb;
        if self.selected >= self.rows.len() {
            self.selected = self.rows.len().saturating_sub(1);
        }
    }

    /// Favorite item for the selected row (kind, id, title).
    pub fn favorite_target(&self, ctx: &Ctx) -> Option<(String, serde_json::Value, String)> {
        let cat = ctx.cat;
        let from_action = |a: &RowAction| -> Option<(String, serde_json::Value, String)> {
            match a {
                RowAction::OpenReciter(id)
                | RowAction::PlayReciterSurah(id, _)
                | RowAction::PlayReciterTrack(id, _) => cat
                    .reciter(*id)
                    .map(|r| ("reciter".into(), json!(r.id), r.name.clone())),
                RowAction::OpenCollection(s) | RowAction::PlayCollection(s, _) => cat
                    .collection(s)
                    .map(|c| ("collection".into(), json!(c.slug), c.title.clone())),
                RowAction::OpenGroup(s) => cat
                    .group(s)
                    .map(|g| ("group".into(), json!(g.slug), g.title.clone())),
                RowAction::OpenSurah(n) => cat.surah(*n).map(|s| {
                    (
                        "surah".into(),
                        json!(s.id),
                        format!("{} {}", s.id, s.transliteration),
                    )
                }),
                RowAction::PlayStory(id) => cat
                    .audio_stories
                    .iter()
                    .find(|s| s.id == *id)
                    .map(|s| ("story".into(), json!(s.id), s.title.clone())),
                _ => None,
            }
        };
        // In a detail view, the favorite is the object currently open.
        match &self.view {
            View::Reciter(id) => from_action(&RowAction::OpenReciter(*id)),
            View::Collection(s) => from_action(&RowAction::OpenCollection(s.clone())),
            View::Surah(n) => from_action(&RowAction::OpenSurah(*n)),
            View::Group(s) => from_action(&RowAction::OpenGroup(s.clone())),
            _ => from_action(&self.current_action()),
        }
    }
}

fn lib_action(kind: &str, id: &serde_json::Value) -> RowAction {
    match kind {
        "reciter" => id.as_i64().map(RowAction::OpenReciter).unwrap_or(RowAction::None),
        "collection" => id
            .as_str()
            .map(|s| RowAction::OpenCollection(s.into()))
            .unwrap_or(RowAction::None),
        "group" => id
            .as_str()
            .map(|s| RowAction::OpenGroup(s.into()))
            .unwrap_or(RowAction::None),
        "surah" => id
            .as_u64()
            .map(|n| RowAction::OpenSurah(n as u32))
            .unwrap_or(RowAction::None),
        "story" => id.as_i64().map(RowAction::PlayStory).unwrap_or(RowAction::None),
        _ => RowAction::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quranify::catalog;

    fn ctx(lib: &Library) -> Ctx<'_> {
        Ctx {
            cat: catalog(),
            lib,
            lang: Lang::Id,
            rtl: RtlOptions::default(),
        }
    }

    #[test]
    fn navigation_matches_python_expectations() {
        let lib = Library::default();
        let c = ctx(&lib);
        let mut b = Browse::new();
        b.open(View::Home, &c, false);
        assert_eq!(b.view, View::Home);
        assert!(b.rows.len() >= 25, "home rows {}", b.rows.len());
        b.open(View::Reciters, &c, true);
        assert_eq!(b.track_rows(), 89);
        b.open(View::Reciter(92), &c, true);
        assert!(b.track_rows() >= 100);
        assert!(b.header.contains("Yasser") || b.crumb.contains("Yasser"));
        assert!(b.back(&c));
        assert_eq!(b.view, View::Reciters);
        b.open(View::Surahs, &c, true);
        assert_eq!(b.track_rows(), 114);
        b.open(View::Surah(1), &c, true);
        assert!(b.track_rows() >= 70, "fatihah reciters {}", b.track_rows());
        b.open(View::Reciter(1030), &c, true);
        assert_eq!(b.track_rows(), 29);
        b.open(View::Reciter(1040), &c, false);
        assert_eq!(b.track_rows(), 0);
        assert!(b.header.contains("Ismail") || b.header.contains("Annuri"));
        b.open(View::Collections, &c, true);
        assert_eq!(b.track_rows(), 11);
        b.open(View::Stories, &c, true);
        assert_eq!(b.track_rows(), 5);
        b.open(View::Groups, &c, true);
        assert_eq!(b.track_rows(), 9);
        // go back to home
        while b.back(&c) {}
        assert_eq!(b.view, View::Home);
    }

    #[test]
    fn search_and_filters() {
        let lib = Library::default();
        let c = ctx(&lib);
        let mut b = Browse::new();
        b.open(View::Reciters, &c, false);
        b.query = "yasser".into();
        b.rebuild(&c);
        assert!(b.track_rows() >= 1 && b.track_rows() < 89);
        assert!(b.rows.iter().any(|r| r.cells[1].contains("Yasser")));
        b.query.clear();
        b.cycle_filter("group", &c);
        assert!(b.filters.group.is_some());
        assert!(b.track_rows() < 89);
        b.filters = Filters::default();
        b.cycle_filter("country", &c);
        assert!(b.track_rows() >= 1 && b.track_rows() < 89);
    }

    #[test]
    fn favorites_appear_on_home() {
        let mut lib = Library::default();
        lib.toggle_favorite("reciter", json!(92), "Yasser Al-Dosari");
        let c = ctx(&lib);
        let mut b = Browse::new();
        b.open(View::Home, &c, false);
        assert!(b.rows[0].section);
        assert_eq!(b.rows[1].action, RowAction::OpenReciter(92));
        b.open(View::Reciter(92), &c, true);
        let (kind, id, _) = b.favorite_target(&c).unwrap();
        assert_eq!((kind.as_str(), id), ("reciter", json!(92)));
    }
}
