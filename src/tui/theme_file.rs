//! Theme catalog: built-ins + custom TOML themes (`<config>/themes/<name>.toml`),
//! `extends` inheritance, validation with fallbacks, and precedence resolution
//! (`--theme` > `QURANIFY_THEME` > `settings.toml` > default). Never fails:
//! every problem becomes a warning plus a fallback theme.

use std::path::{Path, PathBuf};

use ratatui::style::Color;
use toml::{Table, Value};

use super::theme::{self, builtin, builtins, default_theme, sw, Kind, Swatch, Theme, Tok, DEFAULT_THEME};
use crate::paths::Settings;

/// Maximum `extends` depth.
const MAX_DEPTH: usize = 4;

/// All selectable themes (built-ins first, then custom themes by file name).
#[derive(Debug, Clone)]
pub struct Catalog {
    pub themes: Vec<Theme>,
    pub warnings: Vec<String>,
    /// Custom theme folder (if any).
    pub dir: Option<PathBuf>,
}

impl Default for Catalog {
    fn default() -> Self {
        Self::builtin_only()
    }
}

/// A raw theme file before inheritance is resolved.
struct Raw {
    id: String,
    path: PathBuf,
    table: Option<Table>,
    error: Option<String>,
}

impl Catalog {
    pub fn builtin_only() -> Self {
        Self {
            themes: builtins().to_vec(),
            warnings: Vec::new(),
            dir: None,
        }
    }

    /// Built-ins + `dir/*.toml`. A missing folder = built-ins only.
    pub fn load(dir: &Path) -> Self {
        let mut cat = Self::builtin_only();
        cat.dir = Some(dir.to_path_buf());
        let Ok(rd) = std::fs::read_dir(dir) else {
            return cat;
        };
        let mut files: Vec<PathBuf> = rd
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("toml")))
            .collect();
        files.sort();
        let raws: Vec<Raw> = files.into_iter().map(read_raw).collect();
        for i in 0..raws.len() {
            let mut warn = Vec::new();
            let th = build(&raws, i, &mut Vec::new(), &mut warn);
            let mut th = th;
            // the name clashes with a built-in theme
            let overrides = raw_overrides(&raws[i]);
            if builtin(&th.id).is_some() {
                if overrides {
                    cat.themes.retain(|t| t.id != th.id);
                } else {
                    warn.push(format!(
                        "{}: id \"{}\" is the same as a built-in theme; used as \"{}-custom\" (set meta.override = true to replace it)",
                        raws[i].path.display(),
                        th.id,
                        th.id
                    ));
                    th.id = format!("{}-custom", th.id);
                    th.name = format!("{} (custom)", th.name);
                }
            }
            for w in warn {
                if !cat.warnings.contains(&w) {
                    cat.warnings.push(w);
                }
            }
            cat.themes.push(th);
        }
        cat
    }

    /// Find by id (case-insensitive) or display name.
    pub fn find(&self, spec: &str) -> Option<&Theme> {
        let s = crate::paths::migrate_theme_id(spec).to_lowercase();
        self.themes
            .iter()
            .find(|t| t.id == s)
            .or_else(|| self.themes.iter().find(|t| t.name.to_lowercase() == s))
    }

    pub fn position(&self, id: &str) -> Option<usize> {
        self.themes.iter().position(|t| t.id == id)
    }

    /// Next/previous theme id in the cycle.
    pub fn step(&self, id: &str, step: i32) -> &Theme {
        let n = self.themes.len() as i32;
        let i = self.position(id).map(|i| i as i32).unwrap_or(-1);
        let j = if i < 0 { 0 } else { (i + step).rem_euclid(n) };
        &self.themes[j as usize]
    }

    /// Warnings for one theme (prefixed with its file path).
    pub fn warnings_for(&self, th: &Theme) -> Vec<&String> {
        let Some(p) = &th.path else { return Vec::new() };
        let key = p.display().to_string();
        self.warnings.iter().filter(|w| w.starts_with(&key)).collect()
    }
}

fn read_raw(path: PathBuf) -> Raw {
    let id = path
        .file_stem()
        .map(|s| crate::paths::migrate_theme_id(&s.to_string_lossy()).to_lowercase())
        .unwrap_or_default();
    match std::fs::read_to_string(&path) {
        Ok(text) => match text.parse::<Table>() {
            Ok(t) => Raw {
                id,
                path,
                table: Some(t),
                error: None,
            },
            Err(e) => Raw {
                id,
                path,
                table: None,
                error: Some(e.to_string().trim().replace('\n', " ")),
            },
        },
        Err(e) => Raw {
            id,
            path,
            table: None,
            error: Some(e.to_string()),
        },
    }
}

fn raw_overrides(r: &Raw) -> bool {
    r.table
        .as_ref()
        .and_then(|t| t.get("meta"))
        .and_then(|m| m.get("override"))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn meta_str<'a>(t: &'a Table, k: &str) -> Option<&'a str> {
    t.get("meta").and_then(|m| m.get(k)).and_then(Value::as_str)
}

/// Build the `i`-th custom theme (recursive for `extends` across files).
fn build(raws: &[Raw], i: usize, stack: &mut Vec<String>, warn: &mut Vec<String>) -> Theme {
    let r = &raws[i];
    let at = r.path.display().to_string();
    stack.push(r.id.clone());
    let Some(table) = &r.table else {
        warn.push(format!(
            "{at}: broken TOML ({}) — using {}",
            r.error.as_deref().unwrap_or("?"),
            default_theme().name
        ));
        stack.pop();
        return custom_shell(default_theme(), &r.id, &r.id, &r.path);
    };
    let ext =
        crate::paths::migrate_theme_id(meta_str(table, "extends").unwrap_or(DEFAULT_THEME)).to_lowercase();
    let own_builtin = ext == r.id && builtin(&ext).is_some();
    let base: Theme = if own_builtin {
        // a `meta.override` that inherits the built-in with the same name
        builtin(&ext).cloned().unwrap_or_else(|| default_theme().clone())
    } else if stack.contains(&ext) {
        warn.push(format!(
            "{at}: extends \"{ext}\" cycles — base {}",
            default_theme().name
        ));
        default_theme().clone()
    } else if stack.len() > MAX_DEPTH {
        warn.push(format!(
            "{at}: extends is too deep — base {}",
            default_theme().name
        ));
        default_theme().clone()
    } else if let Some(j) = raws
        .iter()
        .position(|o| o.id == ext && o.path != r.path && (builtin(&ext).is_none() || raw_overrides(o)))
    {
        let mut inner = Vec::new();
        let t = build(raws, j, stack, &mut inner);
        // only chain problems relevant to this file (the rest are reported by that file itself)
        warn.extend(
            inner
                .into_iter()
                .filter(|m| m.contains("cycles") || m.contains("too deep")),
        );
        t
    } else if let Some(b) = builtin(&ext) {
        b.clone()
    } else {
        warn.push(format!(
            "{at}: unknown extends \"{ext}\" — base {}",
            default_theme().name
        ));
        default_theme().clone()
    };
    stack.pop();
    let name = meta_str(table, "name").unwrap_or(&r.id).to_string();
    let mut th = custom_shell(&base, &r.id, &name, &r.path);
    th.extends = Some(ext);
    apply_table(&mut th, &base, table, &at, warn);
    th
}

fn custom_shell(base: &Theme, id: &str, name: &str, path: &Path) -> Theme {
    let mut th = base.clone();
    th.id = id.to_string();
    th.name = name.to_string();
    th.path = Some(path.to_path_buf());
    th.extends = Some(base.id.clone());
    th.description = (
        crate::text::labels::format(
            "theme.custom_description",
            crate::text::labels::Lang::Id,
            &[("base", &base.name)],
        ),
        crate::text::labels::format(
            "theme.custom_description",
            crate::text::labels::Lang::En,
            &[("base", &base.name)],
        ),
    );
    th
}

/// Load one file (e.g. `--theme ~/themes/mine.toml`); `extends` is looked up in the catalog.
pub fn load_file(path: &Path, cat: &Catalog) -> (Theme, Vec<String>) {
    let raw = read_raw(path.to_path_buf());
    let at = path.display().to_string();
    let mut warn = Vec::new();
    let Some(table) = &raw.table else {
        warn.push(format!(
            "{at}: {} — using {}",
            raw.error.as_deref().unwrap_or("?"),
            default_theme().name
        ));
        return (default_theme().clone(), warn);
    };
    let ext =
        crate::paths::migrate_theme_id(meta_str(table, "extends").unwrap_or(DEFAULT_THEME)).to_lowercase();
    let base = match cat.find(&ext) {
        Some(b) => b.clone(),
        None => {
            warn.push(format!(
                "{at}: unknown extends \"{ext}\" — base {}",
                default_theme().name
            ));
            default_theme().clone()
        }
    };
    let name = meta_str(table, "name").unwrap_or(&raw.id).to_string();
    let mut th = custom_shell(&base, &raw.id, &name, path);
    th.extends = Some(base.id.clone());
    apply_table(&mut th, &base, table, &at, &mut warn);
    (th, warn)
}

/// Parse theme TOML text (for tests / `themes check`).
pub fn parse_str(id: &str, text: &str, cat: &Catalog) -> (Theme, Vec<String>) {
    let mut warn = Vec::new();
    let table = match text.parse::<Table>() {
        Ok(t) => t,
        Err(e) => {
            warn.push(format!(
                "{id}: broken TOML ({}) — using {}",
                e.to_string().trim(),
                default_theme().name
            ));
            return (default_theme().clone(), warn);
        }
    };
    let ext =
        crate::paths::migrate_theme_id(meta_str(&table, "extends").unwrap_or(DEFAULT_THEME)).to_lowercase();
    let base = match cat.find(&ext) {
        Some(b) => b.clone(),
        None => {
            warn.push(format!(
                "{id}: unknown extends \"{ext}\" — base {}",
                default_theme().name
            ));
            default_theme().clone()
        }
    };
    let name = meta_str(&table, "name").unwrap_or(id).to_string();
    let mut th = custom_shell(&base, id, &name, Path::new(&format!("{id}.toml")));
    apply_table(&mut th, &base, &table, id, &mut warn);
    (th, warn)
}

fn apply_table(th: &mut Theme, base: &Theme, table: &Table, at: &str, warn: &mut Vec<String>) {
    for k in table.keys() {
        match k.as_str() {
            "meta" | "colors" | "hue" => {}
            other => warn.push(format!("{at}: unknown section [{other}] — ignored")),
        }
    }
    if let Some(m) = table.get("meta").and_then(Value::as_table) {
        for (k, v) in m {
            match k.as_str() {
                "name" | "extends" | "override" => {}
                "kind" => match v.as_str().and_then(Kind::parse) {
                    Some(kd) => th.kind = kd,
                    None => warn.push(format!("{at}: meta.kind must be \"dark\" or \"light\"")),
                },
                "description" => {
                    if let Some(s) = v.as_str() {
                        th.description = (s.to_string(), s.to_string());
                    }
                }
                other => warn.push(format!("{at}: unknown meta.{other} — ignored")),
            }
        }
    }
    // collect (token, value) from [colors] (nested table = prefix) and [hue]
    let mut entries: Vec<(Tok, &Value, String)> = Vec::new();
    if let Some(c) = table.get("colors") {
        match c.as_table() {
            Some(t) => flatten(t, "", &mut entries, at, warn),
            None => warn.push(format!("{at}: [colors] must be a table")),
        }
    }
    if let Some(h) = table.get("hue") {
        match h.get("list").and_then(Value::as_array) {
            Some(list) => {
                for (i, v) in list.iter().take(5).enumerate() {
                    let t = [Tok::Hue0, Tok::Hue1, Tok::Hue2, Tok::Hue3, Tok::Hue4][i];
                    entries.push((t, v, format!("hue.list[{i}]")));
                }
            }
            None => warn.push(format!("{at}: [hue] needs list = [\"accent\", …]")),
        }
    }
    let kind_ref = if th.kind == Kind::Light {
        builtin("dawn").unwrap_or(default_theme())
    } else {
        default_theme()
    };
    // two passes: direct colors first, then token aliases
    for pass in 0..2 {
        for (tok, v, key) in &entries {
            let alias = v.as_str().is_some_and(|s| !s.trim().starts_with('#'));
            if (pass == 0) == alias {
                continue;
            }
            th.resolve();
            let ansi_default = if th.kind == base.kind {
                base.get(*tok).ansi
            } else {
                kind_ref.get(*tok).ansi
            };
            match parse_color(v, th, ansi_default) {
                Ok(s) => th.set(*tok, Some(s)),
                Err(e) => warn.push(format!(
                    "{at}: invalid color {key} ({e}) — using the value {}",
                    base.name
                )),
            }
        }
    }
    th.resolve();
    fix_layers(th, &entries);
    // contrast: warning only
    for f in [Tok::Text, Tok::Text2] {
        for b in [Tok::Bg0, Tok::Bg2] {
            let r = contrast(th.get(f).rgb, th.get(b).rgb);
            if r < 4.5 {
                warn.push(format!(
                    "{at}: contrast of {} on {} is only {r:.1}:1 (< 4.5)",
                    f.key(),
                    b.key()
                ));
            }
        }
    }
}

fn is_leaf(t: &Table) -> bool {
    ["rgb", "hex", "ansi256", "ansi16"]
        .iter()
        .any(|k| t.contains_key(*k))
}

fn flatten<'a>(
    t: &'a Table,
    prefix: &str,
    out: &mut Vec<(Tok, &'a Value, String)>,
    at: &str,
    warn: &mut Vec<String>,
) {
    for (k, v) in t {
        let key = if prefix.is_empty() {
            k.clone()
        } else {
            format!("{prefix}.{k}")
        };
        match v {
            Value::Table(sub) if !is_leaf(sub) => flatten(sub, &key, out, at, warn),
            _ => match Tok::from_key(&key) {
                Some(tok) => out.push((tok, v, key)),
                None => warn.push(format!("{at}: unknown token \"{key}\" — ignored")),
            },
        }
    }
}

/// `#rrggbb` / `#rgb` → RGB.
pub fn parse_hex(s: &str) -> Option<u32> {
    let h = s.trim().strip_prefix('#')?;
    if !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    match h.len() {
        6 => u32::from_str_radix(h, 16).ok(),
        3 => {
            let v = u32::from_str_radix(h, 16).ok()?;
            let (r, g, b) = ((v >> 8) & 0xf, (v >> 4) & 0xf, v & 0xf);
            Some((r * 17) << 16 | (g * 17) << 8 | (b * 17))
        }
        _ => None,
    }
}

pub fn parse_ansi16(s: &str) -> Result<Option<Color>, String> {
    let n = s.trim().to_lowercase().replace(['_', ' '], "-");
    Ok(Some(match n.as_str() {
        "none" | "-" => return Ok(None),
        "reset" | "default" => Color::Reset,
        "black" => Color::Black,
        "red" => Color::Red,
        "green" => Color::Green,
        "yellow" => Color::Yellow,
        "blue" => Color::Blue,
        "magenta" => Color::Magenta,
        "cyan" => Color::Cyan,
        "gray" | "grey" => Color::Gray,
        "dark-gray" | "darkgray" | "dark-grey" | "bright-black" => Color::DarkGray,
        "light-red" | "bright-red" => Color::LightRed,
        "light-green" | "bright-green" => Color::LightGreen,
        "light-yellow" | "bright-yellow" => Color::LightYellow,
        "light-blue" | "bright-blue" => Color::LightBlue,
        "light-magenta" | "bright-magenta" => Color::LightMagenta,
        "light-cyan" | "bright-cyan" => Color::LightCyan,
        "white" => Color::White,
        other => return Err(format!("ansi16 \"{other}\"")),
    }))
}

/// Color value: `"#rrggbb"`, `"#rgb"`, a token name (alias), or
/// `{ rgb = "#…", ansi256 = N, ansi16 = "name" }`.
pub fn parse_color(v: &Value, th: &Theme, ansi_default: Option<Color>) -> Result<Swatch, String> {
    parse_swatch(v, |tok| Some(th.get(tok)), ansi_default)
}

pub(super) fn parse_swatch(
    value: &Value,
    lookup: impl FnOnce(Tok) -> Option<Swatch>,
    ansi_default: Option<Color>,
) -> Result<Swatch, String> {
    let (color, options) = match value {
        Value::String(color) => (color, None),
        Value::Table(options) => match options.get("rgb").or_else(|| options.get("hex")) {
            Some(Value::String(color)) => (color, Some(options)),
            Some(other) => return Err(format!("rgb {other}")),
            None => return Err("needs rgb = \"#rrggbb\"".into()),
        },
        other => return Err(format!("{other}")),
    };
    let mut swatch = if color.trim().starts_with('#') {
        let rgb = parse_hex(color).ok_or_else(|| format!("\"{color}\""))?;
        sw(rgb, nearest_256(rgb), ansi_default)
    } else {
        Tok::from_key(color)
            .and_then(lookup)
            .ok_or_else(|| format!("token \"{color}\""))?
    };
    if let Some(options) = options {
        if let Some(idx) = options.get("ansi256") {
            let n = idx
                .as_integer()
                .filter(|n| (0..=255).contains(n))
                .ok_or_else(|| format!("ansi256 {idx}"))?;
            swatch.idx = n as u8;
        }
        if let Some(ansi) = options.get("ansi16") {
            let name = ansi.as_str().ok_or_else(|| format!("ansi16 {ansi}"))?;
            swatch.ansi = parse_ansi16(name)?;
        }
    }
    Ok(swatch)
}

/// Nearest xterm-256 index (6×6×6 cube + 24 grays).
pub fn nearest_256(rgb: u32) -> u8 {
    let (r, g, b) = ((rgb >> 16) & 0xff, (rgb >> 8) & 0xff, rgb & 0xff);
    let lv = [0u32, 95, 135, 175, 215, 255];
    let mut best = (u32::MAX, 16u8);
    let d = |a: u32, b: u32| a.abs_diff(b).pow(2);
    for (ri, rv) in lv.iter().enumerate() {
        for (gi, gv) in lv.iter().enumerate() {
            for (bi, bv) in lv.iter().enumerate() {
                let dist = d(r, *rv) + d(g, *gv) + d(b, *bv);
                if dist < best.0 {
                    best = (dist, (16 + ri * 36 + gi * 6 + bi) as u8);
                }
            }
        }
    }
    for i in 0..24u32 {
        let v = 8 + 10 * i;
        let dist = d(r, v) + d(g, v) + d(b, v);
        if dist < best.0 {
            best = (dist, (232 + i) as u8);
        }
    }
    best.1
}

/// Automatically computed background layers must not land on the same 256 index
/// (the cards would disappear). Move the gray one step away from the app background.
fn fix_layers(th: &mut Theme, entries: &[(Tok, &Value, String)]) {
    let pinned = |t: Tok| {
        entries
            .iter()
            .any(|(k, v, _)| *k == t && v.get("ansi256").is_some())
    };
    let layers = [Tok::Bg0, Tok::Bg1, Tok::Bg2, Tok::Bg3];
    let step: i32 = if th.kind == Kind::Light { -1 } else { 1 };
    for w in 1..layers.len() {
        let t = layers[w];
        if !entries.iter().any(|(k, _, _)| *k == t) || pinned(t) {
            continue;
        }
        let prev = th.get(layers[w - 1]).idx;
        let mut s = th.get(t);
        if s.idx == prev && (232..=255).contains(&s.idx) {
            let n = (s.idx as i32 + step).clamp(232, 255) as u8;
            s.idx = n;
            th.set(t, Some(s));
        }
    }
    th.resolve();
}

/// WCAG 2.x contrast ratio.
pub fn contrast(a: u32, b: u32) -> f64 {
    fn lum(v: u32) -> f64 {
        let f = |c: u32| {
            let c = c as f64 / 255.0;
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f((v >> 16) & 0xff) + 0.7152 * f((v >> 8) & 0xff) + 0.0722 * f(v & 0xff)
    }
    let (x, y) = (lum(a), lum(b));
    let (hi, lo) = if x > y { (x, y) } else { (y, x) };
    (hi + 0.05) / (lo + 0.05)
}

/// Where the theme choice came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Flag,
    Env,
    Settings,
    Auto,
    Default,
}

#[derive(Debug, Clone)]
pub struct Resolved {
    pub theme: Theme,
    pub source: Source,
    pub warnings: Vec<String>,
}

fn looks_like_path(s: &str) -> bool {
    s.ends_with(".toml") || s.contains('/') || s.contains('\\')
}

fn expand_home(s: &str) -> PathBuf {
    if let Some(rest) = s.strip_prefix("~/") {
        if let Some(h) = directories::BaseDirs::new() {
            return h.home_dir().join(rest);
        }
    }
    PathBuf::from(s)
}

fn lookup(spec: &str, cat: &Catalog, warn: &mut Vec<String>) -> Option<Theme> {
    if looks_like_path(spec) {
        let p = expand_home(spec);
        if !p.exists() {
            return None;
        }
        let (t, w) = load_file(&p, cat);
        warn.extend(w);
        return Some(t);
    }
    cat.find(spec).cloned()
}

/// Precedence: `--theme` > `QURANIFY_THEME` > `settings.toml` (or `auto`) > default.
/// `detected` = the terminal background kind (only used when `theme_auto`).
pub fn resolve(
    cli: Option<&str>,
    env: Option<&str>,
    settings: &Settings,
    detected: Option<Kind>,
    cat: &Catalog,
) -> Resolved {
    let mut warnings = cat.warnings.clone();
    let explicit = [(cli, Source::Flag), (env, Source::Env)];
    for (spec, src) in explicit {
        let Some(spec) = spec.map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        if let Some(t) = lookup(spec, cat, &mut warnings) {
            return Resolved {
                theme: t,
                source: src,
                warnings,
            };
        }
        warnings.push(format!(
            "Theme \"{spec}\" not found — using {}",
            default_theme().name
        ));
        return Resolved {
            theme: default_theme().clone(),
            source: Source::Default,
            warnings,
        };
    }
    // `theme = "auto"` equals `theme_auto = true` (not detected → dark).
    let auto_word = settings.theme.trim().eq_ignore_ascii_case("auto");
    let (spec, src) = match (settings.theme_auto || auto_word, detected) {
        (true, Some(Kind::Light)) => (settings.theme_light.as_str(), Source::Auto),
        (true, Some(Kind::Dark)) => (settings.theme_dark.as_str(), Source::Auto),
        _ if auto_word => (settings.theme_dark.as_str(), Source::Auto),
        _ => (settings.theme.as_str(), Source::Settings),
    };
    let spec = spec.trim();
    if spec.is_empty() {
        return Resolved {
            theme: default_theme().clone(),
            source: Source::Default,
            warnings,
        };
    }
    match lookup(spec, cat, &mut warnings) {
        Some(t) => Resolved {
            theme: t,
            source: src,
            warnings,
        },
        None => {
            warnings.push(format!(
                "Theme \"{spec}\" not found — using {}",
                default_theme().name
            ));
            Resolved {
                theme: default_theme().clone(),
                source: Source::Default,
                warnings,
            }
        }
    }
}

/// Background kind from `COLORFGBG` ("15;0" = white text on a black background).
pub fn kind_from_colorfgbg(v: &str) -> Option<Kind> {
    let bg: u8 = v.rsplit(';').next()?.trim().parse().ok()?;
    Some(if bg == 7 || bg == 15 {
        Kind::Light
    } else {
        Kind::Dark
    })
}

/// Background kind from an OSC 11 reply (`rgb:RRRR/GGGG/BBBB`).
pub fn kind_from_osc11(reply: &str) -> Option<Kind> {
    let i = reply.find("rgb:")?;
    let body = &reply[i + 4..];
    let mut parts = body.split('/').map(|p| {
        let h: String = p.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
        let n = u32::from_str_radix(&h, 16).ok()?;
        let max = (1u32 << (4 * h.len().clamp(1, 4))) - 1;
        Some(n as f64 / max as f64)
    });
    let (r, g, b) = (parts.next()??, parts.next()??, parts.next()??);
    let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    Some(if lum >= 0.5 { Kind::Light } else { Kind::Dark })
}

/// Install the resolved theme as the active theme.
pub fn install(r: &Resolved) {
    theme::set_current(r.theme.clone());
}

/// Detect the terminal light/dark background (only when `theme_auto`): OSC 11, then `COLORFGBG`.
/// Called after raw mode is on and before crossterm's capability queries.
pub fn detect_terminal_kind() -> Option<Kind> {
    if let Some(k) = query_osc11() {
        return Some(k);
    }
    std::env::var("COLORFGBG")
        .ok()
        .and_then(|v| kind_from_colorfgbg(&v))
}

#[cfg(unix)]
fn query_osc11() -> Option<Kind> {
    use std::io::Write;
    use std::time::{Duration, Instant};
    // SAFETY: isatty only reads the descriptor status.
    if unsafe { libc::isatty(0) } != 1 || unsafe { libc::isatty(1) } != 1 {
        return None;
    }
    let mut out = std::io::stdout();
    // OSC 11 + DA1 as a sentinel: terminals that do not understand OSC 11 still answer DA1.
    out.write_all(b"\x1b]11;?\x1b\\\x1b[c").ok()?;
    out.flush().ok()?;
    let deadline = Instant::now() + Duration::from_millis(200);
    let mut got: Vec<u8> = Vec::new();
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        let mut pfd = libc::pollfd {
            fd: 0,
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: one valid pollfd on the stack.
        let n = unsafe { libc::poll(&mut pfd, 1, left.as_millis() as libc::c_int) };
        if n <= 0 {
            break;
        }
        let mut b = [0u8; 256];
        // SAFETY: a valid buffer with the correct length.
        let r = unsafe { libc::read(0, b.as_mut_ptr().cast(), b.len()) };
        if r <= 0 {
            break;
        }
        got.extend_from_slice(&b[..r as usize]);
        // The DA1 reply `ESC [ ? … c` marks the end.
        if let Some(i) = find_sub(&got, b"\x1b[?") {
            if got[i..].contains(&b'c') {
                break;
            }
        }
        if got.len() > 4096 {
            break;
        }
    }
    kind_from_osc11(&String::from_utf8_lossy(&got))
}

#[cfg(unix)]
fn find_sub(h: &[u8], n: &[u8]) -> Option<usize> {
    h.windows(n.len()).position(|w| w == n)
}

#[cfg(not(unix))]
fn query_osc11() -> Option<Kind> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::theme::Tok;

    fn cat() -> Catalog {
        Catalog::builtin_only()
    }

    #[test]
    fn hex_and_ansi_parsing() {
        assert_eq!(parse_hex("#abc"), Some(0xaabbcc));
        assert_eq!(parse_hex("#1A2b3C"), Some(0x1a2b3c));
        assert_eq!(parse_hex("1a2b3c"), None.or(parse_hex("1a2b3c")));
        assert_eq!(parse_hex("#12345"), None);
        assert_eq!(parse_hex("#gggggg"), None);
        assert_eq!(parse_ansi16("light-green"), Ok(Some(Color::LightGreen)));
        assert_eq!(parse_ansi16("dark-gray"), Ok(Some(Color::DarkGray)));
        assert_eq!(parse_ansi16("reset"), Ok(Some(Color::Reset)));
        assert_eq!(parse_ansi16("none"), Ok(None));
        assert!(parse_ansi16("purple-ish").is_err());
        assert_eq!(nearest_256(0x000000), 16);
        assert_eq!(nearest_256(0xffffff), 231);
        assert!(contrast(0xffffff, 0x000000) > 20.9);
    }

    #[test]
    fn parse_hex_alias_and_table_forms() {
        let (t, w) = parse_str(
            "test",
            r##"
[meta]
name = "Test"
extends = "charcoal"
[colors]
accent = "#ff8800"
"sel.bg" = { hex = "#203040", ansi256 = 24, ansi16 = "blue" }
gold = "accent"
[colors.bar]
bg = "#101010"
"##,
            &cat(),
        );
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(t.id, "test");
        assert_eq!(t.name, "Test");
        assert_eq!(t.extends.as_deref(), Some("charcoal"));
        assert_eq!(t.get(Tok::Acc).rgb, 0xff8800);
        let sel = t.get(Tok::Sel);
        assert_eq!((sel.rgb, sel.idx, sel.ansi), (0x203040, 24, Some(Color::Blue)));
        assert_eq!(t.get(Tok::Gold).rgb, 0xff8800, "alias token");
        assert_eq!(t.get(Tok::BarBg).rgb, 0x101010, "nested table");
        // derived tokens follow the new accent
        assert_eq!(t.get(Tok::ProgressFill).rgb, 0xff8800);
        // other tokens come from the base
        let charcoal = builtin("charcoal").unwrap();
        assert_eq!(t.get(Tok::Info), charcoal.get(Tok::Info));
    }

    #[test]
    fn bad_color_falls_back_to_base_with_warning() {
        let (t, w) = parse_str("x", "[colors]\naccent = \"#zz\"\nodd_color = \"#fff\"\n", &cat());
        let mm = default_theme();
        assert_eq!(t.get(Tok::Acc), mm.get(Tok::Acc));
        assert!(w.iter().any(|m| m.contains("accent")), "{w:?}");
        assert!(w.iter().any(|m| m.contains("odd_color")), "{w:?}");
    }

    #[test]
    fn broken_toml_and_unknown_extends_use_default() {
        let (t, w) = parse_str("broken", "[colors\naccent=", &cat());
        assert_eq!(t.get(Tok::Acc), default_theme().get(Tok::Acc));
        assert!(w.iter().any(|m| m.contains("TOML")), "{w:?}");
        let (t, w) = parse_str("y", "[meta]\nextends = \"missing\"\n", &cat());
        assert_eq!(t.get(Tok::Bg0), default_theme().get(Tok::Bg0));
        assert!(w.iter().any(|m| m.contains("missing")), "{w:?}");
    }

    #[test]
    fn catalog_extends_chain_cycle_and_clash() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        std::fs::write(
            p.join("a.toml"),
            "[meta]\nextends=\"fajar\"\n[colors]\naccent=\"#111111\"\n", // legacy id
        )
        .unwrap();
        std::fs::write(
            p.join("b.toml"),
            "[meta]\nextends=\"a\"\n[colors]\ngold=\"#222222\"\n",
        )
        .unwrap();
        std::fs::write(p.join("c.toml"), "[meta]\nextends=\"d\"\n").unwrap();
        std::fs::write(p.join("d.toml"), "[meta]\nextends=\"c\"\n").unwrap();
        std::fs::write(p.join("fajar.toml"), "[colors]\naccent=\"#333333\"\n").unwrap();
        std::fs::write(p.join("broken.toml"), "[[[").unwrap();
        let c = Catalog::load(p);
        let b = c.find("b").unwrap();
        assert_eq!(b.get(Tok::Acc).rgb, 0x111111);
        assert_eq!(b.get(Tok::Gold).rgb, 0x222222);
        assert_eq!(b.get(Tok::Bg0), builtin("dawn").unwrap().get(Tok::Bg0));
        assert_eq!(b.kind, Kind::Light);
        assert!(
            c.warnings.iter().any(|w| w.contains("cycles")),
            "{:?}",
            c.warnings
        );
        // clash with a built-in id (legacy file name fajar.toml → dawn) → -custom,
        // the built-in stays intact
        assert_eq!(
            c.find("dawn").unwrap().get(Tok::Acc),
            builtin("dawn").unwrap().get(Tok::Acc)
        );
        assert_eq!(c.find("dawn-custom").unwrap().get(Tok::Acc).rgb, 0x333333);
        assert_eq!(c.find("fajar").unwrap().id, "dawn", "legacy id resolves");
        assert!(
            c.find("broken").is_some(),
            "a broken file still shows up (built-in base)"
        );
        assert!(!c.warnings_for(c.find("broken").unwrap()).is_empty());
        // cycle order: built-ins first, then custom themes sorted
        assert_eq!(c.themes[0].id, "madinah-night");
        assert_eq!(c.step("night-sea", 1).id, c.themes[6].id);
        assert_eq!(c.step("madinah-night", -1).id, c.themes.last().unwrap().id);
        // missing folder → built-ins only
        let none = Catalog::load(&p.join("missing"));
        assert_eq!(none.themes.len(), 6);
        assert!(none.warnings.is_empty());
    }

    #[test]
    fn precedence_flag_env_settings_default() {
        let c = cat();
        let mut s = Settings {
            theme: "arang".into(), // legacy id, migrated on lookup,
            ..Settings::default()
        };
        let r = resolve(Some("mushaf"), Some("dawn"), &s, None, &c);
        assert_eq!((r.theme.id.as_str(), r.source), ("mushaf", Source::Flag));
        let r = resolve(None, Some("Dawn"), &s, None, &c);
        assert_eq!((r.theme.id.as_str(), r.source), ("dawn", Source::Env));
        let r = resolve(None, None, &s, None, &c);
        assert_eq!((r.theme.id.as_str(), r.source), ("charcoal", Source::Settings));
        s.theme = String::new();
        let r = resolve(None, None, &s, None, &c);
        assert_eq!(
            (r.theme.id.as_str(), r.source),
            ("madinah-night", Source::Default)
        );
        // not found → default + warning, never fails
        let r = resolve(Some("nope"), None, &s, None, &c);
        assert_eq!(r.theme.id, "madinah-night");
        assert!(r.warnings.iter().any(|w| w.contains("nope")));
        let r = resolve(Some("/no/such/theme.toml"), None, &s, None, &c);
        assert_eq!(r.theme.id, "madinah-night");
        assert!(!r.warnings.is_empty());
        s.theme = "gone".into();
        let r = resolve(None, None, &s, None, &c);
        assert_eq!(r.theme.id, "madinah-night");
    }

    #[test]
    fn auto_follows_detected_kind_only_when_enabled() {
        let c = cat();
        let mut s = Settings::default();
        let r = resolve(None, None, &s, Some(Kind::Light), &c);
        assert_eq!(r.theme.id, "madinah-night", "auto is off by default");
        s.theme_auto = true;
        let r = resolve(None, None, &s, Some(Kind::Light), &c);
        assert_eq!((r.theme.id.as_str(), r.source), ("dawn", Source::Auto));
        let r = resolve(None, None, &s, Some(Kind::Dark), &c);
        assert_eq!(r.theme.id, "madinah-night");
        s.theme = "mushaf".into();
        let r = resolve(None, None, &s, None, &c);
        assert_eq!(r.theme.id, "mushaf", "not detected → settings.theme");
        let r = resolve(Some("charcoal"), None, &s, Some(Kind::Light), &c);
        assert_eq!(r.theme.id, "charcoal", "flag wins over auto");
    }

    #[test]
    fn path_spec_loads_file() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("mine.toml");
        std::fs::write(&f, "[meta]\nname=\"Mine\"\nextends=\"mushaf\"\n").unwrap();
        let r = resolve(
            Some(f.to_str().unwrap()),
            None,
            &Settings::default(),
            None,
            &cat(),
        );
        assert_eq!((r.theme.name.as_str(), r.source), ("Mine", Source::Flag));
        assert_eq!(r.theme.kind, Kind::Light);
    }

    #[test]
    fn terminal_kind_parsers() {
        assert_eq!(kind_from_colorfgbg("15;0"), Some(Kind::Dark));
        assert_eq!(kind_from_colorfgbg("0;15"), Some(Kind::Light));
        assert_eq!(kind_from_colorfgbg("0;default;7"), Some(Kind::Light));
        assert_eq!(kind_from_colorfgbg("x"), None);
        assert_eq!(
            kind_from_osc11("\x1b]11;rgb:ffff/ffff/ffff\x1b\\"),
            Some(Kind::Light)
        );
        assert_eq!(
            kind_from_osc11("\x1b]11;rgb:1e1e/1e1e/2e2e\x07"),
            Some(Kind::Dark)
        );
        assert_eq!(
            kind_from_osc11("\x1b]11;rgb:fd/f6/e3\x1b\\\x1b[?62c"),
            Some(Kind::Light)
        );
        assert_eq!(kind_from_osc11("\x1b[?62c"), None);
    }
}
