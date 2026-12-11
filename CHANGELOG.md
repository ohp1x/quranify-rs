# Changelog

This changelog follows the Keep a Changelog format and Semantic Versioning. [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) · [SemVer](https://semver.org/)

## [0.1.0] — 2026-12-11

### Added

- The Ratatui interface offers six sections, a queue drawer, and a `Ctrl+P` command palette. The layout fits terminals down to 40 columns by 12 rows.
- Separate **Read** (`t`) and **Listen** (`d`) actions let you read a surah, choose a reciter, play it, or add it to the queue. The Read screen keeps its place independently of playback, while Now playing follows the active ayah.
- Tanzil Quran text includes simple, simple-clean, and uthmani variants with Indonesian (Kemenag) and English (Saheeh International) translations. Arabic uses right-to-left shaping, optional harakat, and ayah markers.
- Quranify recitations, collections, and free story previews stream through mpv with in-memory buffering. MP3Quran supplies reciter and moshaf lists, streaming, and resumable parallel downloads with size verification, retries, and free-space checks.
- `--offline` uses local recitations and cached Quran text. Downloaded recitations can be found by reciter and surah using their saved metadata. Local playback supports mpv with ffplay, mpg123, and VLC fallbacks.
- The player bar offers seek, volume, mute, repeat, speed with mpv, a sleep timer, and queue position. The mouse can select items, scroll lists, and control playback. Use `--no-mouse` for normal terminal text selection.
- System media controls support macOS Now Playing, Linux MPRIS, and Windows SMTC. Terminal media keys use the Kitty keyboard protocol. Use `--no-media-controls` to turn them off.
- Rain, River, and Campfire work offline with mpv, with separate volume and controls available from `B`, the player bar, or the command palette. The CLI accepts `--ambient` and `--ambient-file` for background sounds.
- Six built-in themes support live previews, `Ctrl+T` cycling, and the terminal's light or dark appearance. Custom TOML themes support `extends`. The interface supports 256-color and 16-color terminals, `NO_COLOR`, and ASCII icon fallbacks.
- `quranify doctor` reports local paths, catalog state, and the detected playback backend.
- A one-line installer for Linux and macOS detects the platform, shows download progress, verifies SHA-256, and installs `quranify` to `~/.local/bin` without `sudo`.
- GitHub release archives cover Linux x86-64 and ARM64, macOS Intel and Apple Silicon, and Windows x86-64. They include guides and attribution notices and ship alongside `SHA256SUMS`.

### Changed

- The default Quranify catalog loads from the project's `main` branch on GitHub and updates its local cache. Use `quranify catalog status` to inspect it or `quranify catalog refresh` to check for updates immediately. A local file or HTTPS feed can override the default.
- Home shows surah shortcuts from the Tanzil index and loads MP3Quran reciters when a Quranify catalog is unavailable.
- The player bar shows **Nothing playing** when the queue is empty.
- English is the default interface language. Switch to Bahasa Indonesia with **Settings → Language**, `L`, or `--lang id`.
- Settings are saved to `settings.toml` with fallback support for existing `settings.json` files. Built-in theme IDs use English names and retain their previous aliases.
- The Rust project groups the CLI, TUI, catalog, providers, player, and Quran text into dedicated modules.
- The README uses a screenshot rendered offline.

### Removed

- Automated retrieval from the Quranify website.

[0.1.0]: https://github.com/upiksaleh/quranify-rs/releases/tag/v0.1.0
