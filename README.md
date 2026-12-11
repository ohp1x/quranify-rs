# Quranify

Read and listen to the Quran in your terminal. Browse surahs, read right-to-left Arabic with English or Indonesian translations, and build a queue of recitations. Stream or download MP3Quran audio, then take your downloaded audio and Tanzil text offline.

![Quranify terminal showing Al-Fatihah in Arabic and the player](docs/screenshot.png)

## Install

### Linux and macOS

```sh
bash -o pipefail -c 'curl -fsSL https://raw.githubusercontent.com/upiksaleh/quranify-rs/main/install.sh | bash'
```

The installer detects your platform, shows download progress, and verifies the archive against `SHA256SUMS` before installing `quranify` to `~/.local/bin`. It runs without `sudo` and prints a command to update your `PATH` when needed. It picks the latest stable release if available, or the newest published prerelease. Run the same command to update.

Prefix the command with `QURANIFY_INSTALL_DIR="$HOME/bin"` to choose another directory or `QURANIFY_VERSION=v0.1.0-rc.2` to pin a release that includes `SHA256SUMS`.

### Manual install (including Windows)

Download and extract the archive for your platform. Put the executable (`quranify.exe` on Windows) on your `PATH`. Each release includes a README for that version. [GitHub Releases](https://github.com/upiksaleh/quranify-rs/releases)

| Platform | Archive suffix |
| --- | --- |
| Linux x86-64 | `x86_64-unknown-linux-gnu.tar.gz` |
| Linux ARM64 | `aarch64-unknown-linux-gnu.tar.gz` |
| macOS Apple Silicon | `aarch64-apple-darwin.tar.gz` |
| macOS Intel | `x86_64-apple-darwin.tar.gz` |
| Windows x86-64 | `x86_64-pc-windows-msvc.zip` |

### Audio playback

Install **mpv** and make it available on your `PATH` for Quranify streams, playback controls, and background sounds. You can use `sudo apt install mpv` on Debian or Ubuntu, `brew install mpv` on macOS, or the Windows packages in the mpv installation guide. [mpv installation guide](https://mpv.io/installation/)

### Build from source

For the features on `main`, build the current source with stable Rust.

```sh
cargo install --locked --git https://github.com/upiksaleh/quranify-rs
```

## Quick start

```sh
quranify                       # Open the terminal interface
quranify --lang id             # Open it in Bahasa Indonesia
quranify doctor                # Check paths, catalog, and audio players
```

English is the default. Switch languages with `L` or in **Settings → Language**. On Home, press `t` to read or `d` to choose a reciter. Use `n` to open Now playing, `Ctrl+P` to search, and `?` for keyboard help.

Home loads the project’s Quranify catalog from GitHub and saves it for future sessions. If the catalog is unavailable, Home offers surah shortcuts and loads MP3Quran reciters. [Catalog setup](docs/QURANIFY_DATA.md)

### Take it offline

Download a recitation and the text while connected, then play from the same folder.

```sh
quranify download --reciter alafasy --surah 1 --out ./quran-data
quranify text --out ./quran-data
quranify --offline play --reciter alafasy --surah 1 --local ./quran-data
```

Start the interface with `quranify --offline` to use downloaded media and cached text. Rain, River, and Campfire ship with the program and work offline with mpv.

## More

- Playback, keybindings, downloads, and local storage. [Usage](docs/USAGE.md)
- Settings, Arabic display, and custom themes. [Configuration](docs/CONFIGURATION.md)
- Build, test, reproduce the screenshot, and package releases. [Development](docs/DEVELOPMENT.md)

This independent project has no official affiliation with Quranify. You can choose a local catalog file or an authorized HTTPS feed. Quranify streams play through mpv with memory-only buffering. MP3Quran supplies the downloadable recitations. [Quranify catalogs](docs/QURANIFY_DATA.md)

The code is MIT-licensed. Credits and licenses for the audio and text sources are available with each release. [License](LICENSE) · [Attributions](docs/ATTRIBUTIONS.md)
