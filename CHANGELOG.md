# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow [SemVer](https://semver.org/).

## [Unreleased]

### Added

- **Interface language setting**: English is the default and Bahasa Indonesia stays available with all its strings. Switch with **Settings › Language**, the `L` key, or the `ID`/`EN` chip (saved to `settings.json` as `ui_lang`). For one session use `--lang en|id` (also `quranify tui --lang id`) or `QURANIFY_LANG=en|id`. Precedence: `--lang` > `QURANIFY_LANG` > `settings.json` > `en`.

### Changed

- **English by default**: the TUI starts in English for new settings; existing `settings.json` files with `"ui_lang": "id"` keep Indonesian. CLI output, `--help`, error messages, docs, and code comments are now English.
- **Theme ids and names are English**: `madinah-night` (Madinah Night, default), `dawn` (Dawn), `charcoal` (Charcoal), `mushaf` (Mushaf), `high-contrast` (High Contrast), `night-sea` (Night Sea). The old ids and names (`malam-madinah`, `fajar`, `arang`, `kontras`, `laut-malam`, "Malam Madinah", …) are migrated when read from `settings.json` (`theme`, `theme_light`, `theme_dark`) and still work with `--theme`, `QURANIFY_THEME`, and `extends`. A custom theme that clashes with a built-in now gets a `-custom` suffix (formerly `-kustom`).
- Repository links point to [upiksaleh/quranify-rs](https://github.com/upiksaleh/quranify-rs).

## [0.1.0] — unreleased

The final release is not out yet. First release candidate: **[v0.1.0-rc.1](https://github.com/upiksaleh/quranify-rs/releases/tag/v0.1.0-rc.1)** (2026-12-09, prerelease).

## [0.1.0-rc.1] — 2026-12-09

Release candidate (prerelease) of 0.1.0. This build's UI is in Indonesian and uses the old Indonesian theme ids.

### Added

- **Reading and listening to a surah are separate**: **Read** (`t`) and **Listen** (`d`) cards on Home; in the Surah detail the *Listen* / *Read* chips, the *Choose reciter* list, and the **Selected reciter** panel with **▶ Play** and **+ Queue**. The **Read** screen is separate from **Now playing**: reading the text does not start or change playback, with no highlighting/following of the playing ayah.
- **Background sounds** (mpv): press `B`, click the *Background sounds* chip in the player bar, or use the palette. Offline Rain, River, and Campfire presets, or a local audio file; a separate volume (15% at first). Follows pause and mute, stops when the queue ends. CLI: `--ambient rain|river|campfire`, `--ambient-file`, `--ambient-volume` for `play` and `play-quranify`.
- A GitHub Actions release workflow for 5 targets (Linux x86_64/aarch64, macOS arm64/x86_64, Windows x86_64); `-rc`/`-beta`/`-alpha` tags are published as prereleases; dry runs through `workflow_dispatch`.

### Changed

- Tidier Home and Surah detail layouts; the player bar shows a single **Nothing playing** row when the queue is empty.

### Main features (since the start of 0.1.0 development)

- **TUI** (ratatui) with 6 sections — Home · Reciter · Surah · Collections · Library · Settings — plus the **Now playing** screen (Arabic text + translation, the active ayah followed), the **Read** screen (text only), the **queue drawer**, and the `Ctrl+P` **command palette** (`>` commands, `@` reciters, `#` surahs, `:` ayahs). The layout adapts to the terminal size (minimum 40×12).
- **Themes**: 6 built-in themes. `Ctrl+T` cycles and saves, the Settings › Theme picker has a live preview, `--theme` / `QURANIFY_THEME`, an option to follow the terminal's light/dark, custom TOML themes with `extends`. 256/16-color, `NO_COLOR`, and ASCII icon fallbacks.
- **Player bar**: a control card with the transport, clickable/draggable progress, volume & mute, repeat-mode chip, speed (mpv), sleep timer, source badge, and queue position; collapses cleanly from 140 down to 40 columns.
- **OS media controls**: macOS Now Playing/Control Center (AirPods included), MPRIS on Linux (zbus, no libdbus), SMTC on Windows; terminal media keys through the kitty keyboard protocol. Can be turned off (`--no-media-controls`).
- **Quranify streams** for personal listening (reciters, collections, free story previews) — streaming only, never downloaded or cached; no `quranify.pro/api/`; login/premium content only shows a message.
- **MP3Quran**: reciter & moshaf lists, direct **streaming**, and resumable **downloads** (`.part`, size verification, retries, a free disk space limit, parallel downloads).
- **Local playback**: downloaded files play from disk (`--local`), through mpv (JSON IPC) with ffplay / mpg123 / vlc fallbacks.
- **Tanzil Quran text** (simple, simple-clean, uthmani) + Indonesian (Kemenag) and English (Saheeh International) translations; RTL Arabic display with shaping + bidi, optional harakat, `(١)` / `﴿١﴾` ayah markers.
- **Mouse**: click tabs, rows, cards, chips, player buttons, progress (seek), volume, and the queue; the wheel scrolls the list under the pointer (the selection stays, the position is remembered per list). `--no-mouse` for normal terminal text selection.

[Unreleased]: https://github.com/upiksaleh/quranify-rs/compare/v0.1.0-rc.1...HEAD
[0.1.0]: https://github.com/upiksaleh/quranify-rs/releases/latest
[0.1.0-rc.1]: https://github.com/upiksaleh/quranify-rs/releases/tag/v0.1.0-rc.1
