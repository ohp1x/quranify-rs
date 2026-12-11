//! Command-line options.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

use crate::player::ambient::{Preset as AmbientPreset, DEFAULT_VOLUME};

const EXAMPLES: &str = "Examples:
  quranify                     (open the TUI)
  quranify list-qari alafasy
  quranify doctor
  quranify catalog status
  quranify list-quranify reciters --map
  quranify list-quranify collections
  quranify download --reciter alafasy --reciter sudais --out ./quran-data
  quranify download --reciter alafasy --surah 1,36,67-114 --out ./quran-data
  quranify download --collection example-collection --out ./quran-data
  quranify text --out ./quran-data
  quranify play --reciter alafasy --surah 1
  quranify play --reciter sudais --surah 1,2-5 --local ./quran-data --repeat
  Quranify catalog commands require an authorized feed.
  quranify play-quranify --reciter 1 --surah 108
  quranify play-quranify --collection example-collection
  quranify play-quranify --story example-story";

#[derive(Parser, Debug)]
#[command(
    name = "quranify",
    version,
    about = "Read the Quran and listen to recitations from your terminal.",
    long_about = None,
    after_help = EXAMPLES
)]
pub struct Cli {
    /// Use cached metadata, saved text, and local audio without network access
    #[arg(long, global = true)]
    pub offline: bool,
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
    /// TUI language: en (default) or id; overrides QURANIFY_LANG and settings.toml
    #[arg(long = "lang", value_name = "LANG", value_parser = ["en", "id"])]
    pub ui_lang: Option<String>,
    #[command(subcommand)]
    pub command: Option<Cmd>,
}

/// `quranify tui` also accepts `--lang`, so `quranify tui --lang id` works like `quranify --lang id`.
#[derive(Args, Debug, Default)]
pub struct TuiArgs {
    /// TUI language: en (default) or id; overrides QURANIFY_LANG and settings.toml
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
    /// Play streams from a configured Quranify catalog (memory-only audio)
    PlayQuranify(PlayQuranifyArgs),
    /// List themes (built-in + custom) with validation warnings
    Themes(ThemesArgs),
    /// Inspect or refresh the configured Quranify catalog
    #[command(subcommand)]
    Catalog(CatalogCommand),
    /// Check player availability and local configuration
    Doctor,
}

#[derive(Subcommand, Debug)]
pub enum CatalogCommand {
    /// Show the catalog source and cache status without contacting the network
    Status,
    /// Load and cache the latest catalog from the configured source
    Refresh,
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
