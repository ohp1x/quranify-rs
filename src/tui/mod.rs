//! TUI ratatui: desain "Malam Madinah" — enam bagian (Beranda, Reciter, Surah,
//! Koleksi, Pustaka, Setelan), layar Sedang diputar, laci antrean, dan palet Ctrl+P.

pub mod app;
mod input;
pub mod layout;
pub mod mouse;
pub mod palette;
pub mod player_bar;
pub mod qf;
pub mod theme;
pub mod ui;
mod ui2;

use std::io;
use std::time::Duration;

use ratatui::crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::prelude::CrosstermBackend;
use ratatui::Terminal;

use crate::paths::Settings;
use crate::rtl::RtlOverrides;
use app::App;

/// Menjamin raw mode, layar alternatif, dan tangkapan tetikus dikembalikan
/// saat keluar — termasuk jika terjadi panik.
struct TerminalGuard {
    mouse: bool,
    alt: bool,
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

pub fn run(overrides: RtlOverrides, mouse: bool) -> i32 {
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
    if let Err(e) = enable_raw_mode() {
        eprintln!("Terminal tidak mendukung mode TUI: {e}");
        return 1;
    }
    let mut guard = TerminalGuard {
        mouse: false,
        alt: false,
    };
    let result = (|| -> io::Result<()> {
        execute!(io::stdout(), EnterAlternateScreen)?;
        guard.alt = true;
        if app.mouse {
            execute!(io::stdout(), EnableMouseCapture)?;
            guard.mouse = true;
        }
        let mut term = Terminal::new(CrosstermBackend::new(io::stdout()))?;
        term.clear()?;
        while !app.quit {
            app.tick();
            let _ = guard.set_mouse(app.mouse);
            term.draw(|f| ui::draw(f, &mut app))?;
            if event::poll(Duration::from_millis(120))? {
                match event::read()? {
                    Event::Key(k) if k.kind == KeyEventKind::Press => app.on_key(k),
                    Event::Mouse(m) => app.on_mouse(m),
                    // Langsung gambar ulang di iterasi berikutnya (tanpa menunggu 120 md lagi
                    // karena poll sudah kembali begitu CSI resize tiba).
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
    app.close();
    drop(guard);
    drop(rt);
    match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("Kesalahan TUI: {e}");
            1
        }
    }
}
