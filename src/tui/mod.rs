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
pub mod qf;
pub mod render;
mod screens;
mod terminal;
pub mod theme;
mod theme_app;
mod theme_builtin;
pub mod theme_file;
pub mod widgets;

pub use terminal::run;

#[doc(hidden)]
pub use render as ui;
#[doc(hidden)]
pub use widgets::player_bar;
