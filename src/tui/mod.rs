//! ratatui TUI: the "Madinah Night" design — six sections (Home, Reciters, Surahs,
//! Collections, Library, Settings), a Now Playing screen, the queue drawer, and the Ctrl+P palette.

mod ambient;
pub mod app;
mod catalog_app;
mod input;
pub mod layout;
mod media_app;
pub mod mouse;
pub mod palette;
pub mod player_bar;
pub mod qf;
pub mod theme;
mod theme_app;
mod theme_builtin;
pub mod theme_file;
pub mod ui;

use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind, KeyboardEnhancementFlags,
    PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, supports_keyboard_enhancement, EnterAlternateScreen,
    LeaveAlternateScreen,
};
use ratatui::prelude::CrosstermBackend;
use ratatui::Terminal;

use crate::media::Bridge;
use crate::paths::{env_flag, Settings};
use crate::rtl::RtlOverrides;
use app::App;

/// Guarantees raw mode, the alternate screen, and mouse capture are restored
/// on exit — including after a panic.
struct TerminalGuard {
    mouse: bool,
    alt: bool,
    /// The kitty keyboard protocol flags were pushed.
    kb: bool,
}

impl TerminalGuard {
    fn set_mouse(&mut self, on: bool) -> io::Result<()> {
        if on == self.mouse {
            return Ok(());
        }
        if on {
            execute!(io::stdout(), EnableMouseCapture)?;
        } else {
            execute!(io::stdout(), DisableMouseCapture)?;
        }
        self.mouse = on;
        Ok(())
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        if self.kb {
            let _ = execute!(io::stdout(), PopKeyboardEnhancementFlags);
            self.kb = false;
        }
        if self.mouse {
            let _ = execute!(io::stdout(), DisableMouseCapture);
            self.mouse = false;
        }
        if self.alt {
            let _ = execute!(io::stdout(), LeaveAlternateScreen);
            self.alt = false;
        }
        let _ = disable_raw_mode();
    }
}

/// `QURANIFY_KEYBOARD_PROTOCOL=0` disables terminal media keys.
fn keyboard_protocol_wanted() -> bool {
    env_flag("QURANIFY_KEYBOARD_PROTOCOL").unwrap_or(true)
}

/// While the TUI is active, panics on background threads (e.g. the media-control D-Bus
/// thread) must not write to the alternate screen. Messages are kept and printed after exit.
type PanicHook = dyn Fn(&std::panic::PanicHookInfo<'_>) + Send + Sync;

struct BackgroundPanicHook {
    seen: Arc<Mutex<Vec<String>>>,
    prev: Arc<PanicHook>,
}

impl BackgroundPanicHook {
    fn install() -> Self {
        let seen: Arc<Mutex<Vec<String>>> = Arc::default();
        let sink = seen.clone();
        let prev: Arc<PanicHook> = Arc::from(std::panic::take_hook());
        let chained = prev.clone();
        let main_id = std::thread::current().id();
        std::panic::set_hook(Box::new(move |info| {
            if std::thread::current().id() == main_id {
                chained(info);
                return;
            }
            let name = std::thread::current().name().unwrap_or("background").to_string();
            if let Ok(mut v) = sink.lock() {
                if v.len() < 8 {
                    v.push(format!("{name}: {info}"));
                }
            }
        }));
        Self { seen, prev }
    }

    fn finish(self) {
        // restore the previous hook (e.g. the broken-pipe handling in cli)
        let prev = self.prev;
        std::panic::set_hook(Box::new(move |info| prev(info)));
        if let Ok(v) = self.seen.lock() {
            for m in v.iter() {
                eprintln!("note: background thread stopped ({m})");
            }
        }
    }
}

/// `theme_flag` = value of `--theme` (a name or a TOML file path).
/// `lang_flag` = value of `--lang` (`en` / `id`).
pub fn run(
    overrides: RtlOverrides,
    mouse: bool,
    media_controls: bool,
    theme_flag: Option<String>,
    lang_flag: Option<String>,
    offline: bool,
) -> i32 {
    let rt = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("runtime: {e}");
            return 1;
        }
    };
    theme::init_from_env();
    let mut app = App::new(
        Settings::load(),
        overrides,
        App::default_library_path(),
        Some(rt.handle().clone()),
    );
    app.mouse = mouse;
    app.media_controls = media_controls;
    app.start_catalog(offline);
    {
        let (lang, source) = crate::labels::resolve_from_env(lang_flag.as_deref(), &app.settings.ui_lang);
        let session = matches!(
            source,
            crate::labels::LangSource::Flag | crate::labels::LangSource::Env
        );
        if session {
            app.set_lang_override(Some(lang));
        }
    }
    if let Err(e) = enable_raw_mode() {
        eprintln!("Terminal does not support TUI mode: {e}");
        return 1;
    }
    {
        let env = std::env::var("QURANIFY_THEME")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let wants_auto = app.settings.theme_auto || app.settings.theme.trim().eq_ignore_ascii_case("auto");
        let detected = if wants_auto && theme_flag.is_none() && env.is_none() {
            theme_file::detect_terminal_kind()
        } else {
            None
        };
        let r = theme_file::resolve(
            theme_flag.as_deref(),
            env.as_deref(),
            &app.settings,
            detected,
            &app.themes,
        );
        app.apply_resolved(r);
    }
    let mut guard = TerminalGuard {
        mouse: false,
        alt: false,
        kb: false,
    };
    let panic_hook = BackgroundPanicHook::install();
    let mut bridge = Bridge::off();
    let mut bridge_on = false;
    let result = (|| -> io::Result<()> {
        execute!(io::stdout(), EnterAlternateScreen)?;
        guard.alt = true;
        // Only DISAMBIGUATE_ESCAPE_CODES: enough for media keys without
        // changing how Shift+letter / Enter / Tab are reported.
        if keyboard_protocol_wanted() && matches!(supports_keyboard_enhancement(), Ok(true)) {
            let flags = KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES;
            if execute!(io::stdout(), PushKeyboardEnhancementFlags(flags)).is_ok() {
                guard.kb = true;
                app.kb_media = true;
            }
        }
        if app.mouse {
            execute!(io::stdout(), EnableMouseCapture)?;
            guard.mouse = true;
        }
        let mut term = Terminal::new(CrosstermBackend::new(io::stdout()))?;
        term.clear()?;
        while !app.quit {
            if app.media_controls != bridge_on {
                // Switch to `off` first so the old registration is released before the new one.
                bridge = Bridge::off();
                if app.media_controls {
                    bridge = Bridge::start();
                }
                bridge_on = app.media_controls;
                app.media_status = bridge.status().clone();
            }
            bridge.pump();
            for cmd in bridge.drain() {
                app.media_cmd(cmd);
            }
            app.tick();
            if bridge_on {
                bridge.publish(&app.now_playing());
                if bridge.status() != &app.media_status {
                    app.media_status = bridge.status().clone();
                }
            }
            let _ = guard.set_mouse(app.mouse);
            term.draw(|f| ui::draw(f, &mut app))?;
            if event::poll(Duration::from_millis(120))? {
                match event::read()? {
                    Event::Key(k) if k.kind == KeyEventKind::Press => app.on_key(k),
                    Event::Mouse(m) => app.on_mouse(m),
                    // Redraw right away on the next iteration (no extra 120 ms wait,
                    // since poll already returned when the CSI resize arrived).
                    Event::Resize(_, _) => {
                        while event::poll(Duration::from_millis(0))? {
                            match event::read()? {
                                Event::Key(k) if k.kind == KeyEventKind::Press => app.on_key(k),
                                Event::Mouse(m) => app.on_mouse(m),
                                Event::Resize(_, _) => {}
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    })();
    drop(bridge);
    app.close();
    drop(guard);
    panic_hook.finish();
    drop(rt);
    match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("TUI error: {e}");
            1
        }
    }
}
