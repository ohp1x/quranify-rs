//! Command dispatch and terminal startup.

mod args;
mod browse;
mod catalog;
mod downloads;
mod play;
mod themes;

use clap::Parser;

use crate::paths::Settings;
use crate::text::rtl::{self, MarkerStyle, RtlOptions, RtlOverrides, Script};

pub use args::*;

use browse::{cmd_list_qari, cmd_list_quranify};
use downloads::{cmd_download, cmd_text};
use play::{cmd_play, cmd_play_quranify};
use themes::cmd_themes;

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("start Tokio runtime")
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
            crate::tui::run(overrides, mouse, media, cli.theme.clone(), lang, cli.offline)
        }
        Some(Cmd::ListQari(a)) => runtime().block_on(cmd_list_qari(a, cli.offline)),
        Some(Cmd::ListQuranify(a)) => runtime().block_on(cmd_list_quranify(a, cli.offline)),
        Some(Cmd::Download(a)) => runtime().block_on(cmd_download(a, &settings, cli.offline)),
        Some(Cmd::Text(a)) => runtime().block_on(cmd_text(a, &settings, cli.offline)),
        Some(Cmd::Play(a)) => cmd_play(a, &settings, cli.offline),
        Some(Cmd::PlayQuranify(a)) => cmd_play_quranify(a, cli.offline),
        Some(Cmd::Themes(a)) => cmd_themes(a, cli.theme.as_deref(), &settings),
        Some(Cmd::Catalog(CatalogCommand::Status)) => catalog::status(),
        Some(Cmd::Catalog(CatalogCommand::Refresh)) => runtime().block_on(catalog::refresh(cli.offline)),
        Some(Cmd::Doctor) => catalog::doctor(&settings),
    }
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
        // The flag wins over the env and settings.toml.
        let (lang, src) = crate::text::labels::resolve(c.ui_lang.as_deref(), Some("id"), "id");
        assert_eq!(
            (lang, src),
            (
                crate::text::labels::Lang::En,
                crate::text::labels::LangSource::Flag
            )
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
