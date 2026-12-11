# Development

Install stable Rust, then build and test from the repository root.

```sh
cargo build --release --locked
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked --all-targets
```

The executable is under `target/release/`. Run it with `--help` to see its CLI.

## Source layout

- `src/main.rs` starts the CLI. `src/lib.rs` exposes the crate modules.
- `src/cli/` parses arguments, dispatches commands, formats output, and returns exit codes.
- `src/tui/` manages terminal input, state, and rendering. `terminal.rs` runs the event loop, `screens/` draws the screens and overlays, and `widgets/` contains shared interface components.
- `src/catalog/` defines Quranify catalog data and handles loading, validation, and caching.
- `src/providers/` implements the Quranify, MP3Quran, and Tanzil adapters and their shared HTTP transport.
- `src/player/` handles playback backends, the queue, local audio lookup, and system media controls.
- `src/text/` handles Quran text, translations, localization, and right-to-left rendering.
- `src/download.rs`, `src/library.rs`, and `src/paths.rs` handle downloads, the local library, and settings and data paths.

The English and Indonesian interface strings live in `data/locales/`. The six built-in themes live in `data/themes/`. Both use TOML.

## Screenshot

The README screenshot is rendered by the TUI with sample playback state. The example uses DejaVu Sans Mono and Noto Sans Arabic. Set `QURANIFY_FONT_MONO` and `QURANIFY_FONT_ARABIC` to the corresponding font paths on your system.

```sh
cargo run --locked --example screenshot -- target/screenshots/
cp target/screenshots/narrow-now-playing.png docs/screenshot.png
```

## Releases

The **Release** workflow builds five targets across Linux, macOS, and Windows. Use **Actions → Release → Run workflow** to build archives and a checksum manifest as artifacts. Pushing a `v*` tag that matches the crate version publishes the archives and `SHA256SUMS` to GitHub Releases. Prerelease tags such as `v0.1.0-rc.2` publish as prereleases. [Supported platforms](../README.md#install)

Each archive includes the executable, README, changelog, MIT license, and guides with third-party attributions. The background sounds are embedded in the executable.

Compare the checksum for the downloaded archive with its line in `SHA256SUMS`. Use `sha256sum <archive>` on Linux, `shasum -a 256 <archive>` on macOS, or `Get-FileHash <archive> -Algorithm SHA256` in PowerShell.
