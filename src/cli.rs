//! Command-line interface (clap) and TUI launcher.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use clap::{Args, Parser, Subcommand};
use indicatif::{ProgressBar, ProgressStyle};
use tokio::sync::mpsc;

use crate::download::{dedup_jobs, plan_moshaf_jobs, run_jobs, Progress};
use crate::http::{client, fmt_bytes, DlStatus};
use crate::mapping::{build_reciter_maps, coverage_summary, map_track, ReciterMap, TrackMap};
use crate::mp3quran::{self, match_reciters, reciter_hits, select_moshafs};
use crate::names::parse_surah_spec;
use crate::paths::Settings;
use crate::player::ambient::{Preset as AmbientPreset, Source as AmbientSource, DEFAULT_VOLUME};
use crate::player::backends::{detect_backend, install_hints};
use crate::player::engine::{Engine, PlayState};
use crate::player::playlist::Controller;
use crate::player::sources::{resolve_track, Track};
use crate::player::{fmt_time, progress_bar};
use crate::quranify::{self, canonical_type, ResStatus, StreamResolution};
use crate::rtl::{self, MarkerStyle, RtlOptions, RtlOverrides, Script};
use crate::tanzil;

const EXAMPLES: &str = "Examples:
  quranify                     (open the TUI)
  quranify list-qari alafasy
  quranify list-quranify reciters --map
  quranify list-quranify collections
  quranify download --reciter alafasy --reciter sudais --out ./quran-data
  quranify download --reciter alafasy --surah 1,36,67-114 --out ./quran-data
  quranify download --collection focus-work --out ./quran-data
  quranify text --out ./quran-data
  quranify play --reciter alafasy --surah 1
  quranify play --reciter sudais --surah 1,2-5 --local ./quran-data --repeat
  quranify play-quranify --reciter yasser --surah 108
  quranify play-quranify --collection sleep-mode
  quranify play-quranify --story yunus";

#[derive(Parser, Debug)]
#[command(
    name = "quranify",
    version,
    about = "TUI/CLI to browse the Quranify catalog, stream Quranify recitations (personal listening), and download audio/text from open sources (MP3Quran, Tanzil).",
    long_about = None,
    after_help = EXAMPLES
)]
pub struct Cli {
    /// Turn off Arabic shaping/bidi (terminals with native RTL; or QURANIFY_RTL=0)
    #[arg(long, global = true)]
    pub no_rtl_shaping: bool,
    /// Arabic script: simple (default), simple-clean, or uthmani (QURANIFY_ARABIC_SCRIPT)
    #[arg(long, global = true, value_parser = ["simple", "simple-clean", "uthmani"])]
    pub arabic_script: Option<String>,
    /// Hide harakat (or QURANIFY_HARAKAT=0)
    #[arg(long, global = true)]
    pub no_harakat: bool,
    /// Ayah number marker: paren=(١) default, ornament=﴿١﴾ (QURANIFY_AYAH_MARKER)
    #[arg(long, global = true, value_parser = ["paren", "ornament"])]
    pub ayah_marker: Option<String>,
    /// Turn off the mouse in the TUI so terminal text can be selected (or QURANIFY_MOUSE=0)
    #[arg(long, global = true)]
    pub no_mouse: bool,
    /// Turn off OS media controls — Now Playing/MPRIS/SMTC (or QURANIFY_MEDIA_CONTROLS=0)
    #[arg(long, global = true)]
    pub no_media_controls: bool,
    /// Theme: name/id (madinah-night, dawn, charcoal, mushaf, high-contrast, night-sea,
    /// or a custom theme) or a .toml file path (or QURANIFY_THEME)
    #[arg(long, global = true, value_name = "NAME|PATH")]
    pub theme: Option<String>,
    /// TUI language: en (default) or id; overrides QURANIFY_LANG and settings.json
    #[arg(long = "lang", value_name = "LANG", value_parser = ["en", "id"])]
    pub ui_lang: Option<String>,
    #[command(subcommand)]
    pub command: Option<Cmd>,
}

/// `quranify tui` also accepts `--lang`, so `quranify tui --lang id` works like `quranify --lang id`.
#[derive(Args, Debug, Default)]
pub struct TuiArgs {
    /// TUI language: en (default) or id; overrides QURANIFY_LANG and settings.json
    #[arg(long = "lang", value_name = "LANG", value_parser = ["en", "id"])]
    pub ui_lang: Option<String>,
}

#[derive(Subcommand, Debug)]
pub enum Cmd {
    /// Open the TUI (default when no subcommand is given)
    Tui(TuiArgs),
    /// List MP3Quran reciters (all, or search by name/id)
    ListQari(ListQariArgs),
    /// List Quranify catalog metadata (no media)
    ListQuranify(ListQuranifyArgs),
    /// Download audio from MP3Quran (never from Quranify servers)
    Download(DownloadArgs),
    /// Download Arabic text + Indonesian/English translations (Tanzil)
    Text(TextArgs),
    /// Play recitations (local files or MP3Quran streams)
    Play(PlayArgs),
    /// Stream Quranify recitations (personal listening, audio is never saved)
    PlayQuranify(PlayQuranifyArgs),
    /// List themes (built-in + custom) with validation warnings
    Themes(ThemesArgs),
}

#[derive(Args, Debug)]
pub struct ThemesArgs {
    /// Show details for one theme (name, id, or .toml path)
    pub name: Option<String>,
}

#[derive(Args, Debug)]
pub struct ListQariArgs {
    /// (Part of a) name or id, e.g. alafasy
    pub query: Option<String>,
    #[arg(long, default_value = "eng", value_parser = ["eng", "ar"])]
    pub lang: String,
    /// Only reciters with a complete 114-surah moshaf
    #[arg(long)]
    pub complete: bool,
    /// JSON output
    #[arg(long)]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct ListQuranifyArgs {
    /// reciters | collections | reciter-collections | stories | surahs | languages | help | blog | all
    #[arg(default_value = "all")]
    pub r#type: String,
    #[arg(long)]
    pub json: bool,
    /// Show the mapping status to MP3Quran (needs network)
    #[arg(long)]
    pub map: bool,
}

#[derive(Args, Debug)]
pub struct DownloadArgs {
    #[arg(long, value_name = "ID_OR_NAME")]
    pub reciter: Vec<String>,
    #[arg(long)]
    pub moshaf: Vec<i64>,
    #[arg(long)]
    pub all_moshafs: bool,
    /// Example: "1,36,67-114"
    #[arg(long)]
    pub surah: Option<String>,
    /// Quranify collection: download only the tracks mapped to MP3Quran
    #[arg(long, value_name = "SLUG")]
    pub collection: Option<String>,
    #[arg(long)]
    pub out: Option<PathBuf>,
    #[arg(long)]
    pub workers: Option<usize>,
    #[arg(long, default_value = "eng", value_parser = ["eng", "ar"])]
    pub lang: String,
    #[arg(long)]
    pub min_free_gb: Option<f64>,
    /// Also download the Tanzil text
    #[arg(long)]
    pub text: bool,
}

#[derive(Args, Debug)]
pub struct TextArgs {
    #[arg(long)]
    pub out: Option<PathBuf>,
    /// Tanzil id, repeatable (default: id.indonesian and en.sahih)
    #[arg(long)]
    pub translation: Vec<String>,
}

#[derive(Args, Debug)]
pub struct PlayArgs {
    #[arg(long, value_name = "ID_OR_NAME")]
    pub reciter: Vec<String>,
    /// Example: "1" or "1,2-5"
    #[arg(long)]
    pub surah: String,
    #[arg(long)]
    pub moshaf: Vec<i64>,
    /// Download folder (local MP3s are tried first)
    #[arg(long, value_name = "DIR")]
    pub local: Option<PathBuf>,
    /// Repeat the surah being played
    #[arg(long)]
    pub repeat: bool,
    /// mpv audio output, e.g. null (no sound)
    #[arg(long)]
    pub ao: Option<String>,
    /// Force a backend: mpv, ffplay, mpg123, or vlc
    #[arg(long)]
    pub backend: Option<String>,
    #[command(flatten)]
    pub ambient: AmbientArgs,
    #[arg(long, hide = true)]
    pub max_seconds: Option<f64>,
    #[arg(long, hide = true)]
    pub no_input: bool,
}

#[derive(Args, Debug)]
pub struct PlayQuranifyArgs {
    #[arg(long, value_name = "ID_OR_NAME")]
    pub reciter: Option<String>,
    /// Required with --reciter, e.g. "108" or "1,36"
    #[arg(long)]
    pub surah: Option<String>,
    /// Collection slug, e.g. sleep-mode
    #[arg(long, value_name = "SLUG")]
    pub collection: Option<String>,
    /// Prophet story, e.g. yunus
    #[arg(long, value_name = "NAME")]
    pub story: Option<String>,
    /// Story preview language (en/ar/ru)
    #[arg(long, default_value = "en")]
    pub lang: String,
    #[arg(long)]
    pub repeat: bool,
    /// mpv audio output, e.g. null
    #[arg(long)]
    pub ao: Option<String>,
    #[command(flatten)]
    pub ambient: AmbientArgs,
    #[arg(long, hide = true)]
    pub max_seconds: Option<f64>,
    #[arg(long, hide = true)]
    pub no_input: bool,
}

#[derive(Args, Debug)]
pub struct AmbientArgs {
    /// Offline background sound preset (mpv)
    #[arg(long, value_enum, conflicts_with = "ambient_file")]
    pub ambient: Option<AmbientPreset>,
    /// Local audio file for the background sound (mpv)
    #[arg(long, value_name = "FILE")]
    pub ambient_file: Option<PathBuf>,
    /// Background sound volume, 0–100
    #[arg(long, value_parser = clap::value_parser!(u8).range(0..=100), default_value_t = DEFAULT_VOLUME)]
    pub ambient_volume: u8,
}

impl AmbientArgs {
    fn configure(self, engine: &mut Engine) -> anyhow::Result<()> {
        let source = match (self.ambient, self.ambient_file) {
            (Some(preset), _) => Some(AmbientSource::Preset(preset)),
            (_, Some(path)) => Some(AmbientSource::local(&path)?),
            _ => None,
        };
        engine.set_ambient_volume(i32::from(self.ambient_volume));
        engine.set_ambient(source)
    }
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("runtime tokio")
}

pub fn rtl_overrides(cli: &Cli) -> RtlOverrides {
    RtlOverrides {
        shaping: cli.no_rtl_shaping.then_some(false),
        script: cli.arabic_script.as_deref().and_then(Script::parse),
        harakat: cli.no_harakat.then_some(false),
        marker: cli.ayah_marker.as_deref().map(MarkerStyle::parse),
    }
}

pub fn main() -> i32 {
    // `quranify list-qari | head` must not panic on a closed pipe.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if info.to_string().contains("Broken pipe") {
            std::process::exit(0);
        }
        default_hook(info)
    }));
    let cli = Cli::parse();
    run(cli)
}

pub fn run(cli: Cli) -> i32 {
    let settings = Settings::load();
    let overrides = rtl_overrides(&cli);
    rtl::set_current(RtlOptions::from_process_env(&overrides, &settings));
    match cli.command {
        None | Some(Cmd::Tui(_)) => {
            let mouse = crate::paths::resolve_mouse(cli.no_mouse, settings.mouse);
            let media = crate::paths::resolve_media_controls(cli.no_media_controls, settings.media_controls);
            let lang = match &cli.command {
                Some(Cmd::Tui(t)) if t.ui_lang.is_some() => t.ui_lang.clone(),
                _ => cli.ui_lang.clone(),
            };
            crate::tui::run(overrides, mouse, media, cli.theme.clone(), lang)
        }
        Some(Cmd::ListQari(a)) => runtime().block_on(cmd_list_qari(a)),
        Some(Cmd::ListQuranify(a)) => runtime().block_on(cmd_list_quranify(a)),
        Some(Cmd::Download(a)) => runtime().block_on(cmd_download(a)),
        Some(Cmd::Text(a)) => runtime().block_on(cmd_text(a)),
        Some(Cmd::Play(a)) => cmd_play(a),
        Some(Cmd::PlayQuranify(a)) => cmd_play_quranify(a),
        Some(Cmd::Themes(a)) => cmd_themes(a, cli.theme.as_deref(), &settings),
    }
}

fn cmd_themes(a: ThemesArgs, flag: Option<&str>, settings: &Settings) -> i32 {
    use crate::tui::theme::Tok;
    use crate::tui::theme_file::{self, Catalog};
    let dir = crate::paths::config_dir().join("themes");
    let cat = Catalog::load(&dir);
    let env = std::env::var("QURANIFY_THEME")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let r = theme_file::resolve(flag, env.as_deref(), settings, None, &cat);
    if let Some(name) = a.name {
        let r1 = theme_file::resolve(Some(&name), None, settings, None, &cat);
        if r1.source != theme_file::Source::Flag {
            eprintln!("Theme \"{name}\" not found. Try: quranify themes");
            return 1;
        }
        let t = &r1.theme;
        println!("{} ({}) · {}", t.name, t.id, t.kind.label(false));
        println!("{}", t.describe(false));
        if let Some(p) = &t.path {
            println!("file: {}", p.display());
        }
        if let Some(b) = &t.extends {
            println!("extends: {b}");
        }
        let base = t.extends.as_deref().and_then(|b| cat.find(b));
        if base.is_some() {
            println!("(* = differs from the base theme)");
        }
        for tok in Tok::ALL {
            let s = t.get(*tok);
            let changed = base.is_some_and(|b| b.get(*tok) != s);
            let mark = if changed { "*" } else { " " };
            println!(
                "  {mark} {:<22} {}  256:{:<3} 16:{}",
                tok.key(),
                s.hex(),
                s.idx,
                s.ansi.map(|c| format!("{c:?}")).unwrap_or_else(|| "-".into())
            );
        }
        let mut extra: Vec<&String> = cat.warnings_for(t);
        for x in &r1.warnings {
            if !cat.warnings.contains(x) && !extra.contains(&x) {
                extra.push(x);
            }
        }
        for x in extra {
            println!("⚠ {x}");
        }
        return 0;
    }
    println!("Themes (Ctrl+T in the TUI to switch; * = active):");
    for t in &cat.themes {
        let on = if t.id == r.theme.id { "*" } else { " " };
        let src = if t.is_custom() { "custom" } else { "built-in" };
        println!(
            "  {on} {:<16} {:<18} {} {:<6} {src}",
            t.id,
            t.name,
            t.kind.icon(),
            t.kind.label(false)
        );
    }
    println!();
    println!("Custom theme folder: {}", dir.display());
    println!("Precedence: --theme > QURANIFY_THEME > settings.json > madinah-night");
    for x in &r.warnings {
        println!("⚠ {x}");
    }
    0
}

async fn cmd_list_qari(a: ListQariArgs) -> i32 {
    let cat = match mp3quran::load_catalog(&client(), &a.lang).await {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Failed to load the MP3Quran catalog: {e:#}");
            return 1;
        }
    };
    let mut recs = reciter_hits(&cat, a.query.as_deref().unwrap_or(""));
    if a.complete {
        recs.retain(|r| r.has_complete());
    }
    if a.json {
        println!("{}", serde_json::to_string_pretty(&recs).unwrap_or_default());
        return if recs.is_empty() { 1 } else { 0 };
    }
    if recs.is_empty() {
        eprintln!("No matching reciters.");
        return 1;
    }
    let complete = recs.iter().filter(|r| r.has_complete()).count();
    let moshafs: usize = recs.iter().map(|r| r.moshafs.len()).sum();
    let mut header = format!(
        "{} MP3Quran reciters, {} moshafs ({} reciters have a complete mushaf)",
        recs.len(),
        moshafs,
        complete
    );
    if let Some(q) = &a.query {
        header.push_str(&format!("  [search: {q}]"));
    }
    println!("{header}");
    println!("{}", "-".repeat(72));
    for r in recs {
        println!("{:>5}  {}", r.id, r.name);
        for m in &r.moshafs {
            println!(
                "       moshaf {:<6}  {}  ·  {:<8}  {:>3} surah ({})",
                m.id,
                m.riwayah,
                m.style,
                m.surah_count,
                if m.complete { "complete" } else { "partial" }
            );
        }
    }
    0
}

async fn cmd_list_quranify(a: ListQuranifyArgs) -> i32 {
    let cat = quranify::catalog();
    let Some(typ) = canonical_type(&a.r#type) else {
        eprintln!(
            "Unknown catalog type: {}. Choose: {} or all",
            a.r#type,
            quranify::TYPES.join(", ")
        );
        return 2;
    };
    let mut maps: Option<(BTreeMap<i64, ReciterMap>, mp3quran::Mp3Catalog)> = None;
    if a.map && matches!(typ, "all" | "reciters" | "collections") {
        eprintln!("Loading the MP3Quran catalog for mapping…");
        match mp3quran::load_catalog(&client(), "eng").await {
            Ok(mp3) => maps = Some((build_reciter_maps(cat, &mp3), mp3)),
            Err(e) => eprintln!("Failed to load MP3Quran: {e:#} (continuing without mapping)"),
        }
    }
    if a.json {
        let v = if typ == "all" {
            let mut stats = serde_json::Value::Object(cat.stats.clone());
            if let Some((m, mp3)) = &maps {
                stats["mapping"] = serde_json::to_value(coverage_summary(cat, m, mp3)).unwrap_or_default();
            }
            serde_json::json!({"stats": stats, "types": quranify::TYPES})
        } else if typ == "reciters" && maps.is_some() {
            let (m, _) = maps.as_ref().unwrap();
            serde_json::Value::Array(
                cat.reciters
                    .iter()
                    .map(|r| {
                        let mut v = serde_json::to_value(r).unwrap_or_default();
                        v["mapping"] = serde_json::to_value(m.get(&r.id)).unwrap_or_default();
                        v
                    })
                    .collect(),
            )
        } else {
            quranify::items_json(cat, typ)
        };
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return 0;
    }
    let opts = rtl::current();
    match typ {
        "all" => {
            println!("Quranify metadata catalog (not media)");
            println!("Source: public quranify.pro pages + sitemap. Media is never downloaded.");
            println!("{}", "-".repeat(72));
            for (k, v) in &cat.stats {
                println!("  {k:28}  {v}");
            }
            if let Some((m, mp3)) = &maps {
                let c = coverage_summary(cat, m, mp3);
                println!("\nPemetaan ke MP3Quran:");
                if let serde_json::Value::Object(o) = serde_json::to_value(c).unwrap_or_default() {
                    for (k, v) in o {
                        println!("  {k:28}  {v}");
                    }
                }
            }
            println!("\nListable types: {}", quranify::TYPES.join(", "));
        }
        "reciters" => {
            println!("reciters: {} item", cat.reciters.len());
            println!("{}", "-".repeat(72));
            for r in &cat.reciters {
                let flag = match maps.as_ref().and_then(|(m, _)| m.get(&r.id)) {
                    Some(ReciterMap::Mapped {
                        mp3quran_reciter_id,
                        mp3quran_reciter_name,
                        ..
                    }) => format!("  → MP3Quran {mp3quran_reciter_id} {mp3quran_reciter_name}"),
                    Some(_) => "  → quranify only, view on quranify.pro".into(),
                    None => String::new(),
                };
                let access = match r.access() {
                    quranify::Access::Stream => "stream",
                    quranify::Access::StreamCollection => "collection",
                    quranify::Access::NoAudio => "no audio",
                };
                println!(
                    "{:>6}  {:5}  {:<34} [{}]{}",
                    r.id,
                    r.country_code.as_deref().unwrap_or("?"),
                    r.name,
                    access,
                    flag
                );
            }
        }
        "collections" => {
            println!("collections: {} item", cat.surah_collections.len());
            println!("{}", "-".repeat(72));
            for c in &cat.surah_collections {
                println!(
                    "  {:<32}  {}  ({} track, special={})",
                    c.slug, c.title, c.track_count, c.is_special
                );
                println!("    {}", c.page);
                if let Some((m, mp3)) = &maps {
                    let mapped = c
                        .tracks
                        .iter()
                        .filter(|t| map_track(t, &c.page, mp3, m).is_mapped())
                        .count();
                    let clips = c.tracks.iter().filter(|t| t.is_clip_or_special).count();
                    println!(
                        "    mapped to MP3Quran: {mapped}/{}  (special clips: {clips})",
                        c.track_count
                    );
                }
            }
        }
        "reciter-collections" => {
            println!("reciter-collections: {} item", cat.reciter_collections.len());
            println!("{}", "-".repeat(72));
            for g in &cat.reciter_collections {
                println!(
                    "  {:<20}  {}  ({} qari)  {}",
                    g.slug,
                    g.title,
                    g.reciter_ids.len(),
                    g.page
                );
            }
        }
        "stories" => {
            println!("stories: {} item", cat.audio_stories.len());
            println!("{}", "-".repeat(72));
            for s in &cat.audio_stories {
                let st = if s.is_free_preview() {
                    "free preview"
                } else {
                    "requires quranify login/premium"
                };
                println!("  {}. {}  [{st}]", s.id, s.title);
                println!("     {}", s.description.chars().take(160).collect::<String>());
                println!("     quranify only, view on quranify.pro  →  https://quranify.pro/en");
            }
        }
        "surahs" => {
            println!("surahs: {} item", cat.surahs.len());
            println!("{}", "-".repeat(72));
            for s in &cat.surahs {
                println!(
                    "  {:>3}  {:<16}  {}  ({}, {} ayahs)",
                    s.id,
                    s.transliteration,
                    rtl::shape_arabic(&s.name_arabic, opts),
                    s.revelation_type,
                    s.total_verses
                );
            }
        }
        "languages" => {
            for l in &cat.site_languages {
                println!(
                    "  {:<4}  {:<12}  {:<20}  {}",
                    l.code,
                    l.name,
                    rtl::shape_arabic(&l.native, opts),
                    l.url
                );
            }
        }
        _ => {
            let items = quranify::items_json(cat, typ);
            let arr = items.as_array().cloned().unwrap_or_default();
            println!("{typ}: {} item", arr.len());
            for it in arr {
                println!(
                    "  {}",
                    it.get("url").and_then(|u| u.as_str()).unwrap_or(&it.to_string())
                );
            }
        }
    }
    0
}

fn resolve_out(out: &Option<PathBuf>, settings: &Settings) -> PathBuf {
    let p = out.clone().unwrap_or_else(|| settings.out_path());
    std::fs::create_dir_all(&p).ok();
    p.canonicalize().unwrap_or(p)
}

async fn cmd_text(a: TextArgs) -> i32 {
    let settings = Settings::load();
    let out = resolve_out(&a.out, &settings);
    let trans = if a.translation.is_empty() {
        vec!["id.indonesian".to_string(), "en.sahih".to_string()]
    } else {
        a.translation
    };
    match tanzil::write_text_bundle(&client(), &out, &trans, &|m| println!("{m}")).await {
        Ok(_) => 0,
        Err(e) => {
            eprintln!("Failed to download text: {e:#}");
            1
        }
    }
}

async fn cmd_download(a: DownloadArgs) -> i32 {
    let settings = Settings::load();
    let out = resolve_out(&a.out, &settings);
    let workers = a.workers.unwrap_or(settings.workers as usize);
    let min_free = a.min_free_gb.or(Some(settings.min_free_gb));
    let client = client();
    if a.text {
        let trans = vec!["id.indonesian".to_string(), "en.sahih".to_string()];
        if let Err(e) = tanzil::write_text_bundle(&client, &out, &trans, &|m| println!("{m}")).await {
            eprintln!("Failed to download text: {e:#}");
            return 1;
        }
    }
    if a.reciter.is_empty() && a.collection.is_none() {
        if a.text {
            return 0;
        }
        eprintln!("Specify --reciter and/or --collection, or --text.");
        return 2;
    }
    let wanted = match a.surah.as_deref().map(parse_surah_spec) {
        None => None,
        Some(Ok(v)) => Some(v),
        Some(Err(e)) => {
            eprintln!("invalid --surah: {e}");
            return 2;
        }
    };
    let cat = match mp3quran::load_catalog(&client, &a.lang).await {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Failed to load the MP3Quran catalog: {e:#}");
            return 1;
        }
    };
    let mut jobs = Vec::new();
    if let Some(slug) = &a.collection {
        let qf = quranify::catalog();
        let Some(col) = qf.collection(slug) else {
            eprintln!("Collection not found: {slug}");
            eprintln!(
                "Existing slugs: {}",
                qf.surah_collections
                    .iter()
                    .map(|c| c.slug.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            return 1;
        };
        let maps = build_reciter_maps(qf, &cat);
        println!(
            "Collection {} — {} tracks (only tracks mapped to MP3Quran are downloaded)",
            col.title, col.track_count
        );
        let mut skipped = 0;
        for t in &col.tracks {
            match map_track(t, &col.page, &cat, &maps) {
                TrackMap::Mapped {
                    mp3quran_reciter_id,
                    moshaf_id,
                    surah_number,
                    ..
                } => {
                    let Some(rec) = cat.reciters.iter().find(|r| r.id == mp3quran_reciter_id) else {
                        continue;
                    };
                    let Some(m) = rec.moshafs.iter().find(|m| Some(m.id) == moshaf_id) else {
                        continue;
                    };
                    match plan_moshaf_jobs(rec, m, &[surah_number], &out) {
                        Ok(j) => jobs.extend(j),
                        Err(e) => eprintln!("{e}"),
                    }
                }
                TrackMap::QuranifyOnly { reason, .. } => {
                    skipped += 1;
                    println!("  lewati: {}  ({reason})  → quranify.pro", t.title);
                }
            }
        }
        println!("Skipped quranify-only tracks: {skipped}");
    }
    if !a.reciter.is_empty() {
        let (recs, errors) = match_reciters(&cat, &a.reciter);
        for e in errors {
            eprintln!("{e}");
        }
        if recs.is_empty() && jobs.is_empty() {
            return 1;
        }
        for rec in recs {
            let (picked, note) = select_moshafs(rec, &a.moshaf, a.all_moshafs);
            if let Some(n) = note {
                eprintln!("{n}");
            }
            for m in picked {
                let surahs: Vec<u32> = match &wanted {
                    None => m.surah_list.clone(),
                    Some(w) => w.iter().copied().filter(|s| m.surah_list.contains(s)).collect(),
                };
                if let Some(w) = &wanted {
                    let missing: Vec<u32> = w.iter().copied().filter(|s| !m.surah_list.contains(s)).collect();
                    if !missing.is_empty() {
                        eprintln!(
                            "{} moshaf {}: surahs {:?} not available.",
                            rec.name, m.id, missing
                        );
                    }
                }
                if surahs.is_empty() {
                    continue;
                }
                match plan_moshaf_jobs(rec, m, &surahs, &out) {
                    Ok(j) => jobs.extend(j),
                    Err(e) => eprintln!("{e}"),
                }
            }
        }
    }
    let jobs = dedup_jobs(jobs);
    if jobs.is_empty() {
        eprintln!("No audio files to download from open sources.");
        return 1;
    }
    println!(
        "Downloading {} files to {}  (workers: {workers})",
        jobs.len(),
        out.join("audio").display()
    );
    let stop = Arc::new(AtomicBool::new(false));
    {
        let stop = stop.clone();
        tokio::spawn(async move {
            if tokio::signal::ctrl_c().await.is_ok() {
                stop.store(true, Ordering::Relaxed);
            }
        });
    }
    let (tx, mut rx) = mpsc::unbounded_channel();
    let names: Vec<String> = jobs.iter().map(|j| j.display()).collect();
    let paths: Vec<PathBuf> = jobs.iter().map(|j| j.path.clone()).collect();
    let pb = ProgressBar::new(jobs.len() as u64);
    pb.set_style(
        ProgressStyle::with_template("{bar:30.cyan/blue} {pos}/{len} files  {msg}")
            .unwrap()
            .progress_chars("█▉░"),
    );
    let task = tokio::spawn(run_jobs(
        client.clone(),
        jobs,
        workers,
        min_free,
        stop.clone(),
        tx,
    ));
    let mut bytes = 0u64;
    while let Some(ev) = rx.recv().await {
        match ev {
            Progress::Bytes { delta, .. } => {
                bytes += delta;
                pb.set_message(fmt_bytes(bytes));
            }
            Progress::Done {
                index,
                done,
                total,
                status,
                error,
                ..
            } => {
                pb.set_position(done as u64);
                let size = std::fs::metadata(&paths[index])
                    .map(|m| format!("  {}", fmt_bytes(m.len())))
                    .unwrap_or_default();
                let err = error.map(|e| format!("  ({e})")).unwrap_or_default();
                pb.println(format!(
                    "[{done}/{total}] {}  {}{size}{err}",
                    names[index],
                    status.label()
                ));
            }
            Progress::Log(m) => {
                if pb.is_hidden() {
                    println!("{m}");
                } else {
                    pb.println(m);
                }
            }
            Progress::Started { .. } => {}
        }
    }
    pb.finish_and_clear();
    let counts = task.await.unwrap_or_default();
    if stop.load(Ordering::Relaxed) && counts.stopped > 0 {
        println!("Stopped. Run the same command again to resume.");
    }
    println!("{}", "-".repeat(72));
    println!(
        "Done: {} new, {} already present, {} failed, {} stopped, {} written.",
        counts.ok,
        counts.skip,
        counts.fail,
        counts.stopped,
        fmt_bytes(counts.bytes)
    );
    let _ = DlStatus::Ok;
    if counts.fail > 0 || counts.stopped > 0 {
        1
    } else {
        0
    }
}

fn cmd_play(a: PlayArgs) -> i32 {
    let settings = Settings::load();
    let local = a.local.clone().unwrap_or_else(|| settings.out_path());
    if a.reciter.is_empty() {
        eprintln!("Required: --reciter (name or id, e.g. alafasy).");
        return 2;
    }
    let wanted = match parse_surah_spec(&a.surah) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("Invalid surah list: {e}");
            return 2;
        }
    };
    eprintln!("Loading the MP3Quran catalog…");
    let cat = match runtime().block_on(mp3quran::load_catalog(&client(), "eng")) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Failed to load the MP3Quran catalog: {e:#}");
            return 1;
        }
    };
    let (recs, errors) = match_reciters(&cat, &a.reciter);
    for e in errors {
        eprintln!("{e}");
    }
    let Some(rec) = recs.first().copied() else {
        return 1;
    };
    if recs.len() > 1 {
        eprintln!("Several reciters match; using the first: {} {}", rec.id, rec.name);
    }
    let (picked, note) = select_moshafs(rec, &a.moshaf, false);
    let moshaf = match picked.first() {
        Some(m) => *m,
        None if note.is_some() && !a.moshaf.is_empty() => {
            eprintln!("{}", note.unwrap_or_default());
            return 1;
        }
        None => match rec.moshafs.iter().find(|m| m.complete).or(rec.moshafs.first()) {
            Some(m) => m,
            None => {
                eprintln!("The reciter has no moshaf.");
                return 1;
            }
        },
    };
    let surahs: Vec<u32> = wanted
        .iter()
        .copied()
        .filter(|s| moshaf.surah_list.contains(s))
        .collect();
    let missing: Vec<u32> = wanted
        .iter()
        .copied()
        .filter(|s| !moshaf.surah_list.contains(s))
        .collect();
    if !missing.is_empty() {
        eprintln!("Surahs not available in moshaf {}: {missing:?}", moshaf.id);
    }
    if surahs.is_empty() {
        eprintln!("No playable surahs.");
        return 1;
    }
    let qf = quranify::catalog();
    let mut tracks = Vec::new();
    for s in &surahs {
        let (tr, ar) = qf.surah_names(*s);
        match resolve_track(rec, moshaf, *s, Some(&local), &tr, &ar) {
            Ok(t) => tracks.push(t),
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        }
    }
    let engine = Engine::new(a.backend.as_deref(), a.ao.clone(), 70);
    let Some(b) = engine.backend.clone() else {
        eprintln!("{}", install_hints());
        return 1;
    };
    println!("Backend: {}  ({})", b.kind, b.path.display());
    if let Some(ao) = &a.ao {
        println!("Audio output: --ao={ao}");
    }
    println!("Source: local files if present, otherwise MP3Quran streams (never Quranify media).");
    let n = tracks.len();
    let mut ctrl = Controller::new(engine);
    ctrl.load(tracks, 0, a.repeat, !a.repeat || n > 1);
    interactive_loop(ctrl, a.ambient, a.max_seconds, a.no_input)
}

fn cmd_play_quranify(a: PlayQuranifyArgs) -> i32 {
    let modes = [a.reciter.is_some(), a.collection.is_some(), a.story.is_some()];
    if modes.iter().filter(|m| **m).count() != 1 {
        eprintln!("Choose exactly one: --reciter ... --surah N  or  --collection SLUG  or  --story NAME.");
        return 2;
    }
    let client = client();
    let rt = runtime();
    let res: StreamResolution = if let Some(r) = &a.reciter {
        let Some(spec) = &a.surah else {
            eprintln!("Required: --surah (e.g. \"1\" or \"108\") together with --reciter.");
            return 2;
        };
        let wanted = match parse_surah_spec(spec) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("Invalid surah list: {e}");
                return 2;
            }
        };
        rt.block_on(quranify::resolve_reciter_surahs(&client, r, Some(&wanted), None))
    } else if let Some(c) = &a.collection {
        rt.block_on(quranify::resolve_collection(&client, c))
    } else {
        rt.block_on(quranify::resolve_story(
            &client,
            a.story.as_deref().unwrap_or(""),
            &a.lang,
        ))
    };
    if res.status == ResStatus::Gated {
        eprintln!(
            "{}",
            res.message.as_deref().unwrap_or(crate::qf_pages::GATED_MESSAGE)
        );
        return 3;
    }
    if !res.ok() {
        eprintln!("{}", res.message.as_deref().unwrap_or("No playable stream."));
        return 1;
    }
    if let Some(m) = &res.message {
        eprintln!("{m}");
    }
    if detect_backend(Some("mpv")).is_none() {
        eprintln!("Quranify streams need mpv.");
        eprintln!("{}", install_hints());
        return 1;
    }
    println!(
        "Mode: Quranify stream (personal listening). Audio is never saved to disk (mpv --cache-on-disk=no)."
    );
    println!("Content © Quranify. URLs follow the web player and may change if the site changes.");
    let engine = Engine::new(Some("mpv"), a.ao.clone(), 70);
    let mut ctrl = Controller::new(engine);
    ctrl.load(res.tracks, 0, a.repeat, true);
    interactive_loop(ctrl, a.ambient, a.max_seconds, a.no_input)
}

fn draw_status(ctrl: &mut Controller, inline: bool) {
    let st = ctrl.engine.status();
    let track: Option<Track> = ctrl.current().cloned();
    let pl = &ctrl.playlist;
    let label = track.map(|t| t.label()).unwrap_or_default();
    let flags = format!(
        "{}{}",
        if pl.repeat_surah { " [repeat]" } else { "" },
        if pl.continuous { " [continuous]" } else { "" }
    );
    let ambient = ctrl.engine.ambient_source().map_or_else(String::new, |source| {
        format!(
            "  background {} · {}%",
            source.label(false),
            ctrl.engine.ambient_volume()
        )
    });
    let line = format!(
        "{:>8} {} {} / {}  vol {:>3}{ambient}  [{}/{}]{flags}  {label}",
        st.state.label(),
        progress_bar(st.position, st.duration, 20),
        fmt_time(st.position),
        fmt_time(st.duration),
        st.volume,
        pl.index + 1,
        pl.tracks.len()
    );
    let line: String = line.chars().take(200).collect();
    if inline {
        print!("\r\x1b[2K{line}");
    } else {
        println!("{line}");
    }
    let _ = std::io::stdout().flush();
}

/// Interactive CLI control loop (space, n/b, ←/→, +/-, s, r, c, q).
fn interactive_loop(
    mut ctrl: Controller,
    ambient: AmbientArgs,
    max_seconds: Option<f64>,
    no_input: bool,
) -> i32 {
    use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
    use ratatui::crossterm::terminal;
    use std::io::IsTerminal;

    if let Err(error) = ambient.configure(&mut ctrl.engine) {
        eprintln!("Background sound — {error:#}");
    }
    if let Err(e) = ctrl.play_current() {
        eprintln!("Failed to start playback: {e:#}");
        return 1;
    }
    println!(
        "Controls: space pause  n/b surah  ←/→ ±10s  +/- volume  s stop  r repeat  c continuous  q/Ctrl+C quit"
    );
    println!("{}", "-".repeat(72));
    let interactive = std::io::stdin().is_terminal() && !no_input;
    let raw = interactive && terminal::enable_raw_mode().is_ok();
    let started = Instant::now();
    let mut last_draw = Instant::now() - Duration::from_secs(1);
    let mut code = 0;
    loop {
        if let Some(m) = max_seconds {
            if started.elapsed().as_secs_f64() >= m {
                // show the final status for verification
                draw_status(&mut ctrl, raw);
                ctrl.engine.stop();
                if raw {
                    print!("\r\n");
                }
                println!("Stopped (--max-seconds).");
                break;
            }
        }
        if raw && event::poll(Duration::from_millis(80)).unwrap_or(false) {
            if let Ok(Event::Key(k)) = event::read() {
                if k.kind == KeyEventKind::Press {
                    let r = match k.code {
                        KeyCode::Char('q') | KeyCode::Esc => break,
                        KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => break,
                        KeyCode::Char(' ') => {
                            ctrl.engine.toggle_pause();
                            Ok(None)
                        }
                        KeyCode::Char('n') => ctrl.next(),
                        KeyCode::Char('b') => ctrl.prev(),
                        KeyCode::Left => {
                            ctrl.engine.seek(-10.0);
                            Ok(None)
                        }
                        KeyCode::Right => {
                            ctrl.engine.seek(10.0);
                            Ok(None)
                        }
                        KeyCode::Char('+') | KeyCode::Char('=') => {
                            ctrl.engine.adjust_volume(5);
                            Ok(None)
                        }
                        KeyCode::Char('-') => {
                            ctrl.engine.adjust_volume(-5);
                            Ok(None)
                        }
                        KeyCode::Char('s') => {
                            ctrl.engine.stop();
                            Ok(None)
                        }
                        KeyCode::Char('r') => {
                            ctrl.toggle_repeat();
                            Ok(None)
                        }
                        KeyCode::Char('c') => {
                            ctrl.toggle_continuous();
                            Ok(None)
                        }
                        _ => Ok(None),
                    };
                    if let Err(e) = r {
                        print!("\r\n");
                        eprintln!("Error: {e:#}");
                    }
                }
            }
        } else if !raw {
            std::thread::sleep(Duration::from_millis(80));
        }
        let every = if raw { 250 } else { 1000 };
        if last_draw.elapsed() >= Duration::from_millis(every) {
            draw_status(&mut ctrl, raw);
            last_draw = Instant::now();
        }
        let st = ctrl.engine.status();
        if let Some(error) = ctrl.engine.take_ambient_error() {
            if raw {
                print!("\r\n");
            }
            eprintln!("Background sound — {error}");
        }
        if st.state == PlayState::Error {
            print!("\r\n");
            eprintln!("Error: {}", st.error.unwrap_or_default());
            code = 1;
            break;
        }
        if ctrl.engine.is_eof() {
            match ctrl.on_eof() {
                Ok(Some(_)) => {}
                Ok(None) => {
                    print!("\r\n");
                    println!("Selesai.");
                    break;
                }
                Err(e) => {
                    print!("\r\n");
                    eprintln!("Error: {e:#}");
                    code = 1;
                    break;
                }
            }
        }
    }
    if raw {
        let _ = terminal::disable_raw_mode();
        println!();
    }
    ctrl.engine.close();
    code
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn lang_flag_parses_and_rejects_unknown_codes() {
        let c = Cli::try_parse_from(["quranify"]).unwrap();
        assert_eq!(c.ui_lang, None);
        let c = Cli::try_parse_from(["quranify", "--lang", "id"]).unwrap();
        assert_eq!(c.ui_lang.as_deref(), Some("id"));
        let c = Cli::try_parse_from(["quranify", "--lang", "en", "tui"]).unwrap();
        assert_eq!(c.ui_lang.as_deref(), Some("en"));
        assert!(Cli::try_parse_from(["quranify", "--lang", "fr"]).is_err());
        let t = Cli::try_parse_from(["quranify", "tui", "--lang", "id"]).unwrap();
        assert!(matches!(t.command, Some(Cmd::Tui(TuiArgs { ui_lang: Some(ref l) })) if l == "id"));
        // The flag wins over the env and settings.json.
        let (lang, src) = crate::labels::resolve(c.ui_lang.as_deref(), Some("id"), "id");
        assert_eq!(
            (lang, src),
            (crate::labels::Lang::En, crate::labels::LangSource::Flag)
        );
    }

    #[test]
    fn ambient_options_are_shared_by_both_players() {
        for cmd in ["play", "play-quranify"] {
            let args = ["quranify", cmd, "--reciter", "alafasy", "--surah", "1"];
            assert!(Cli::try_parse_from(args.into_iter().chain([
                "--ambient",
                "rain",
                "--ambient-volume",
                "0"
            ]))
            .is_ok());
            assert!(Cli::try_parse_from(args.into_iter().chain([
                "--ambient-file",
                "test.opus",
                "--ambient-volume",
                "100"
            ]))
            .is_ok());
            assert!(Cli::try_parse_from(args.into_iter().chain([
                "--ambient",
                "rain",
                "--ambient-file",
                "test.opus"
            ]))
            .is_err());
            assert!(Cli::try_parse_from(args.into_iter().chain([
                "--ambient",
                "rain",
                "--ambient-volume",
                "101"
            ]))
            .is_err());
        }
    }

    #[test]
    fn cli_parses_flags_like_python() {
        Cli::command().debug_assert();
        let c = Cli::try_parse_from(["quranify", "--no-rtl-shaping", "tui"]).unwrap();
        assert!(c.no_rtl_shaping);
        let c = Cli::try_parse_from([
            "quranify",
            "--arabic-script",
            "simple-clean",
            "--no-harakat",
            "--ayah-marker",
            "ornament",
            "tui",
        ])
        .unwrap();
        let o = rtl_overrides(&c);
        assert_eq!(o.script, Some(Script::SimpleClean));
        assert_eq!(o.harakat, Some(false));
        assert_eq!(o.marker, Some(MarkerStyle::Ornament));
        let c = Cli::try_parse_from([
            "quranify",
            "download",
            "--reciter",
            "alafasy",
            "--reciter",
            "sudais",
            "--surah",
            "1,36",
            "--out",
            "/tmp/x",
            "--workers",
            "2",
            "--min-free-gb",
            "1.5",
            "--text",
        ])
        .unwrap();
        match c.command {
            Some(Cmd::Download(d)) => {
                assert_eq!(d.reciter, vec!["alafasy", "sudais"]);
                assert_eq!(d.workers, Some(2));
                assert!(d.text);
            }
            _ => panic!(),
        }
        let c = Cli::try_parse_from([
            "quranify",
            "play-quranify",
            "--reciter",
            "yasser",
            "--surah",
            "108",
            "--ao",
            "null",
        ])
        .unwrap();
        assert!(matches!(c.command, Some(Cmd::PlayQuranify(_))));
        let c = Cli::try_parse_from(["quranify", "list-quranify", "reciters", "--map"]).unwrap();
        assert!(matches!(
            c.command,
            Some(Cmd::ListQuranify(ListQuranifyArgs { map: true, .. }))
        ));
        assert!(Cli::try_parse_from(["quranify", "play", "--reciter", "x"]).is_err());
        let c = Cli::try_parse_from(["quranify"]).unwrap();
        assert!(c.command.is_none());
        let c = Cli::try_parse_from(["quranify", "--no-mouse", "tui"]).unwrap();
        assert!(c.no_mouse);
        assert!(!crate::paths::resolve_mouse(c.no_mouse, true));
        let c = Cli::try_parse_from(["quranify", "--no-media-controls", "tui"]).unwrap();
        assert!(c.no_media_controls);
        assert!(!crate::paths::resolve_media_controls(c.no_media_controls, true));
    }
}
