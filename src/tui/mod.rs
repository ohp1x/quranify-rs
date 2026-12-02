//! TUI ratatui: jelajah ala quranify.pro + tab MP3Quran/teks/unduhan.

pub mod app;
pub mod qf;
pub mod ui;

use std::io;
use std::time::Duration;

use ratatui::crossterm::event::{self, Event, KeyEventKind};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::prelude::CrosstermBackend;
use ratatui::Terminal;

use crate::paths::Settings;
use crate::rtl::RtlOverrides;
use app::App;

pub fn run(overrides: RtlOverrides) -> i32 {
    let rt = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("runtime: {e}");
            return 1;
        }
    };
    let mut app = App::new(
        Settings::load(),
        overrides,
        App::default_library_path(),
        Some(rt.handle().clone()),
    );
    app.load_mp3();
    if let Err(e) = enable_raw_mode() {
        eprintln!("Terminal tidak mendukung mode TUI: {e}");
        return 1;
    }
    let mut stdout = io::stdout();
    let _ = execute!(stdout, EnterAlternateScreen);
    let result = (|| -> io::Result<()> {
        let mut term = Terminal::new(CrosstermBackend::new(io::stdout()))?;
        term.clear()?;
        while !app.quit {
            app.tick();
            term.draw(|f| ui::draw(f, &app))?;
            if event::poll(Duration::from_millis(120))? {
                if let Event::Key(k) = event::read()? {
                    if k.kind == KeyEventKind::Press {
                        app.on_key(k);
                    }
                }
            }
        }
        Ok(())
    })();
    app.close();
    let _ = disable_raw_mode();
    let _ = execute!(io::stdout(), LeaveAlternateScreen);
    drop(rt);
    match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("Kesalahan TUI: {e}");
            1
        }
    }
}
