//! Command-line playback and transport controls.

use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};

use super::{runtime, AmbientArgs, PlayArgs, PlayQuranifyArgs};
use crate::catalog::{find_reciter, find_story};
use crate::paths::Settings;
use crate::player::ambient::Source as AmbientSource;
use crate::player::backends::{detect_backend, install_hints};
use crate::player::engine::{Engine, PlayState};
use crate::player::local_audio::LocalAudio;
use crate::player::playlist::Controller;
use crate::player::sources::{resolve_track, Origin, Track};
use crate::player::{fmt_time, progress_bar};
use crate::providers::http::client;
use crate::providers::mp3quran::{self, match_reciters, select_moshafs, Moshaf, Mp3Catalog, Mp3Reciter};
use crate::providers::quranify::{self, ResStatus, GATED_MESSAGE};
use crate::text::names::parse_surah_spec;
use crate::text::surah;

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

fn select_recording<'a>(catalog: &'a Mp3Catalog, args: &PlayArgs) -> Result<(&'a Mp3Reciter, &'a Moshaf)> {
    let (reciters, errors) = match_reciters(catalog, &args.reciter);
    let reciter = reciters.first().copied().with_context(|| errors.join("\n"))?;
    let (selected, note) = select_moshafs(reciter, &args.moshaf, false);
    let moshaf = match selected.first() {
        Some(moshaf) => *moshaf,
        None if !args.moshaf.is_empty() => bail!("{}", note.unwrap_or_else(|| "Moshaf not found.".into())),
        None => reciter
            .moshafs
            .iter()
            .find(|moshaf| moshaf.complete)
            .or(reciter.moshafs.first())
            .context("The reciter has no moshaf.")?,
    };
    Ok((reciter, moshaf))
}

fn prepare_tracks(args: &PlayArgs, wanted: &[u32], root: &Path, offline: bool) -> Result<Vec<Track>> {
    let local = LocalAudio::scan(root);
    let local_tracks: Vec<_> = match select_recording(&local.catalog, args) {
        Ok((reciter, moshaf)) => wanted
            .iter()
            .filter_map(|&number| local.track(reciter, moshaf, number))
            .collect(),
        Err(_) => Vec::new(),
    };
    if local_tracks.len() == wanted.len() {
        return Ok(local_tracks);
    }

    let load = runtime().block_on(mp3quran::load_catalog_for(&client(), "eng", offline));
    let catalog = match load {
        Ok(catalog) => catalog,
        Err(error) if local_tracks.is_empty() => {
            return Err(error).context("Failed to load the MP3Quran catalog")
        }
        Err(_) => return Ok(local_tracks),
    };
    let (reciter, moshaf) = match select_recording(&catalog, args) {
        Ok(recording) => recording,
        Err(error) if local_tracks.is_empty() => return Err(error),
        Err(_) => return Ok(local_tracks),
    };
    let mut tracks = Vec::new();
    for &number in wanted.iter().filter(|number| moshaf.surah_list.contains(number)) {
        let (name, arabic) = surah::names(number);
        let track = match local.track(reciter, moshaf, number) {
            Some(track) => track,
            None => resolve_track(reciter, moshaf, number, Some(root), name, arabic)?,
        };
        if !offline || track.origin == Origin::Local {
            tracks.push(track);
        }
    }
    Ok(tracks)
}

pub(super) fn cmd_play(a: PlayArgs, settings: &Settings, offline: bool) -> i32 {
    let local = a.local.clone().unwrap_or_else(|| settings.out_path());
    if a.reciter.is_empty() {
        eprintln!("Required: --reciter (name or id, e.g. alafasy).");
        return 2;
    }
    let wanted = match parse_surah_spec(&a.surah) {
        Ok(numbers) => numbers,
        Err(error) => {
            eprintln!("Invalid surah list: {error}");
            return 2;
        }
    };
    let tracks = match prepare_tracks(&a, &wanted, &local, offline) {
        Ok(tracks) if tracks.is_empty() => {
            eprintln!("No playable surahs for this reciter and moshaf.");
            return 1;
        }
        Ok(tracks) => tracks,
        Err(error) => {
            eprintln!("{error:#}");
            return 1;
        }
    };
    let missing: Vec<_> = wanted
        .iter()
        .filter(|number| !tracks.iter().any(|track| track.surah == **number))
        .collect();
    if !missing.is_empty() {
        eprintln!("Surahs unavailable for playback: {missing:?}");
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
    if tracks.iter().all(|track| track.origin == Origin::Local) {
        println!("Source: local files.");
    } else {
        println!("Source: local files and MP3Quran streams.");
    }
    let n = tracks.len();
    let mut ctrl = Controller::new(engine);
    ctrl.load(tracks, 0, a.repeat, !a.repeat || n > 1);
    interactive_loop(ctrl, a.ambient, a.max_seconds, a.no_input)
}

pub(super) fn cmd_play_quranify(a: PlayQuranifyArgs, offline: bool) -> i32 {
    let modes = [a.reciter.is_some(), a.collection.is_some(), a.story.is_some()];
    if modes.iter().filter(|mode| **mode).count() != 1 {
        eprintln!("Choose exactly one: --reciter ... --surah N  or  --collection SLUG  or  --story NAME.");
        return 2;
    }
    let wanted = if a.reciter.is_some() {
        let Some(spec) = &a.surah else {
            eprintln!("Required: --surah (e.g. \"1\" or \"108\") together with --reciter.");
            return 2;
        };
        match parse_surah_spec(spec) {
            Ok(numbers) => Some(numbers),
            Err(error) => {
                eprintln!("Invalid surah list: {error}");
                return 2;
            }
        }
    } else {
        None
    };
    if offline {
        eprintln!("Streaming Quranify audio requires a network connection.");
        return 1;
    }
    let snapshot = match runtime().block_on(super::catalog::load(false)) {
        Ok(snapshot) => snapshot,
        Err(error) => {
            eprintln!("Quranify catalog: {error}");
            return 1;
        }
    };
    let catalog = &snapshot.catalog;
    let res = if let Some(query) = &a.reciter {
        let Some(reciter) = find_reciter(query, catalog) else {
            eprintln!("Quranify reciter not found: {query:?}");
            return 1;
        };
        quranify::resolve_reciter_offline(reciter, wanted.as_deref(), None, catalog)
    } else if let Some(slug) = &a.collection {
        let Some(collection) = catalog.collection(slug) else {
            eprintln!("Quranify collection not found: {slug:?}");
            return 1;
        };
        quranify::resolve_collection_offline(collection, catalog)
    } else {
        let query = a.story.as_deref().unwrap_or_default();
        let Some(story) = find_story(query, &catalog.audio_stories) else {
            eprintln!("Quranify story not found: {query:?}");
            return 1;
        };
        quranify::resolve_story_offline(story, &a.lang)
    };
    if res.status == ResStatus::Gated {
        eprintln!("{}", res.message.as_deref().unwrap_or(GATED_MESSAGE));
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
    println!("Source: configured Quranify stream. Audio is buffered in memory by mpv.");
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
                    println!("Finished.");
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
