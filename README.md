# quranify-rs

The **Rust** version of `quranify`: a single `quranify` binary with a TUI (ratatui) and a CLI to

- browse the **Quranify** catalog like the website does (home, reciters, surahs, collections, prophet stories, groups),
- **stream** Quranify recitations for personal listening — **never downloaded or saved**,
- list and **download** recitation audio from the open [MP3Quran](https://mp3quran.net/) source (API v3),
- download the **Quran text** (Tanzil: uthmani, simple, simple-clean) + Indonesian and English translations,
- play local files or streams through **mpv** (JSON IPC) with ffplay / mpg123 / vlc fallbacks,
- show **RTL Arabic text** correctly in the terminal (shaping + bidi, word wrapping, right-aligned).

The interface is in **English** by default; **Bahasa Indonesia** is available (see [Language](#language)).

> This tool is **not affiliated** with Quranify (quranify.pro). Quranify content © Quranify / Media Content Labs, LLC — for personal listening by streaming only, like their web player.

![Home](docs/screenshots/home.png)

## Installation

### Prebuilt binaries (GitHub Releases)

Download the archive for your platform from the **[Releases](https://github.com/upiksaleh/quranify-rs/releases)** page. The current release is **[v0.1.0-rc.1](https://github.com/upiksaleh/quranify-rs/releases/tag/v0.1.0-rc.1)** (release candidate / prerelease).

| Platform | Archive |
| --- | --- |
| Linux x86_64 | `quranify-<version>-x86_64-unknown-linux-gnu.tar.gz` |
| Linux aarch64 | `quranify-<version>-aarch64-unknown-linux-gnu.tar.gz` |
| macOS Apple Silicon | `quranify-<version>-aarch64-apple-darwin.tar.gz` |
| macOS Intel | `quranify-<version>-x86_64-apple-darwin.tar.gz` |
| Windows x86_64 | `quranify-<version>-x86_64-pc-windows-msvc.zip` |

```bash
# Linux / macOS: extract and run
tar -xzf quranify-v0.1.0-rc.1-x86_64-unknown-linux-gnu.tar.gz
./quranify-v0.1.0-rc.1-x86_64-unknown-linux-gnu/quranify
```

Each archive contains the binary, `README.md`, `CHANGELOG.md`, and the license.

> The v0.1.0-rc.1 binaries predate the English UI: they start in Indonesian and use the old theme ids. Builds from `main` default to English.

### From Git

```bash
cargo install --git https://github.com/upiksaleh/quranify-rs              # latest main
cargo install --git https://github.com/upiksaleh/quranify-rs --tag v0.1.0-rc.1
```

### Build from source

Requires the latest stable Rust (`rustup update stable`).

```bash
git clone https://github.com/upiksaleh/quranify-rs
cd quranify-rs
cargo build --release
./target/release/quranify --help
```

### Player requirements

- **mpv** (recommended, required for Quranify streams): pause/seek/volume/position control over JSON IPC.
  - Debian/Ubuntu: `sudo apt install mpv` · Fedora: `sudo dnf install mpv` · Arch: `sudo pacman -S mpv`
  - macOS: `brew install mpv` · Windows: `winget install mpv` or `scoop install mpv`
- Fallbacks for MP3Quran/local audio: `ffplay` (FFmpeg), `mpg123`, or `vlc` (limited control).

**Background sounds (mpv).** Press `B`, click **Background sounds** in the wide player bar, or search for **Background sounds** in the command palette. Pick Rain, River, Campfire, or a local audio file. The presets come from real recordings, work offline, and are picked one at a time. The background volume is set separately, starting at 15% when picked, with ←/→ or the −/+ buttons. The default is **Off**. The background sound loops while a recitation plays, follows pause and mute, and stops when the queue ends. The `--ambient`, `--ambient-file`, and `--ambient-volume` options are available for `play` and `play-quranify`.

Background sound preset sources:

| Preset | Recording | License |
| --- | --- | --- |
| Rain | [rain ambience](https://freesound.org/people/alex36917/sounds/524605/) by alex36917, edited version by Porrumentzio from [Blanket](https://github.com/rafaelmardojai/blanket/blob/master/SOUNDS_LICENSING.md) | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| River | [stream2.wav](https://freesound.org/people/gluckose/sounds/333987/) by gluckose, from [Blanket](https://github.com/rafaelmardojai/blanket/blob/master/SOUNDS_LICENSING.md) | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) |
| Campfire | [Fireplace.wav](https://freesound.org/people/inchadney/sounds/132534/) by inchadney, from [AmbientSounds](https://github.com/Muges/ambientsounds) | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) |

All three recordings were trimmed, joined with a two-second crossfade, level-matched, and encoded as 56-second stereo Opus loops.

Quranify streams always use mpv with an **in-memory only** cache: `--cache-on-disk=no`, an empty `--stream-record=`, and no saved position.

## Usage

```bash
quranify                       # open the TUI (same as `quranify tui`)
quranify --lang id             # open the TUI in Bahasa Indonesia

# MP3Quran
quranify list-qari                     # all reciters + moshafs
quranify list-qari alafasy --complete  # search; only complete 114-surah sets
quranify list-qari sudais --json --lang ar

# Quranify catalog (metadata, no media)
quranify list-quranify                 # summary
quranify list-quranify reciters --map  # + mapping to MP3Quran (needs the network)
quranify list-quranify collections
quranify list-quranify stories --json

# Download MP3Quran audio: <out>/audio/<reciter>_<moshaf>_<slug>/NNN.mp3 + meta.json
quranify download --reciter alafasy --reciter sudais --out ./quran-data
quranify download --reciter alafasy --surah 1,36,67-114 --workers 6
quranify download --reciter 123 --moshaf 123 --all-moshafs --min-free-gb 5
quranify download --collection focus-work --out ./quran-data   # only tracks that map to MP3Quran
quranify download --text --out ./quran-data

# Tanzil text → <out>/text/{ayahs,surahs,quran}.json + by-surah/NNN.json
quranify text --out ./quran-data
quranify text --translation id.indonesian --translation en.sahih

# Play (local when found in --local, otherwise an MP3Quran stream)
quranify play --reciter alafasy --surah 1
quranify play --reciter sudais --surah 1,2-5 --local ./quran-data --repeat
quranify play --reciter alafasy --surah 108 --backend ffplay
quranify play --reciter alafasy --surah 36 --ambient rain --ambient-volume 15
quranify play --reciter alafasy --surah 36 --ambient-file ./rain.ogg

# Quranify stream (personal)
quranify play-quranify --reciter yasser --surah 108
quranify play-quranify --collection sleep-mode
quranify play-quranify --story yunus          # free preview
```

Downloads can be resumed: files are written to `NNN.mp3.part`, verified against `Content-Length`, retried, and stopped when free disk space drops below `--min-free-gb`. Run the same command again to resume.

Exit codes: `0` success, `1` failure, `2` bad arguments, `3` the content needs a Quranify login/premium.

Global options: `--theme <name|path>` (or `QURANIFY_THEME`, see [Themes](#themes)), `--no-rtl-shaping`, `--arabic-script simple|simple-clean|uthmani`, `--no-harakat`, `--ayah-marker paren|ornament`, `--no-mouse` (or `QURANIFY_MOUSE=0`), `--no-media-controls` (or `QURANIFY_MEDIA_CONTROLS=0`), `--version`. The TUI also takes `--lang en|id` (or `QURANIFY_LANG`, see [Language](#language)).

Settings are stored in `~/.config/quranify-dl/settings.json` (shared with the Python version); favorites and history in `library.json` (metadata only, no URLs or audio); the cache in `~/.cache/quranify-dl/`.

## TUI

The **"Madinah Night"** design (green and gold on a dark background) — plus five other themes, see [Themes](#themes). Six sections: **Home · Reciter · Surah · Collections · Library · Settings**, plus the **Now playing** screen (`n`, the text of the playing surah with the active ayah followed) and a separate **Read** screen (`t`, reading the text only), the **queue drawer**, and the `Ctrl+P` **command palette**. The player bar is always shown at the bottom. Tested mainly in **Ghostty** and **iTerm2**.

The layout **adapts to the terminal size** (`Resize` events are redrawn right away):

- **Minimum 40×12** — anything smaller shows a *Make the terminal larger* message.
- **≥ 100 columns**: section tabs on the top row, **list + detail** side by side (master–detail). **≥ 120 columns**: the queue is also docked next to the Now playing screen.
- **< 100 columns**: one panel at a time (`Enter` opens the detail, `Esc` goes back), section navigation at the bottom.
- **Height** decides the player: a **6-row** card (height ≥ 24), a compact **5-row** card (16–23), a borderless **1-row** bar (< 16).
- Tables drop low-priority columns (Meaning, Place, Arabic, …); titles are cut with `…` by Unicode width (Arabic included). Arabic text is rewrapped when the size changes. Mouse click areas follow the layout.
- The hint row at the bottom changes with the context; `?` opens the full help.

| Key (global) | Action |
| --- | --- |
| `1`–`6` / `F1`–`F6` | Home, Reciter, Surah, Collections, Library, Settings |
| `Tab` / `Shift+Tab` | move between the list ↔ detail panels (narrow screens: switch sections) |
| `Ctrl+P` (or `Ctrl+K`) | palette: search anything — `>` commands, `@` reciters, `#` surahs, `:` ayahs (e.g. `:36:12`) |
| `n` | **Now playing** screen |
| `q` | **queue drawer** (open/close) |
| `Space` | play / pause |
| `<` / `>` | previous / next track |
| `←` / `→` (or `,` / `.`) | back / forward 10 seconds (`Shift`: 30 seconds) |
| `+` / `-` | volume |
| `M` | mute / unmute |
| `V` | playback speed **1.0× → 1.25× → 1.5× → 0.75×** (`mpv` backend only) |
| `B` | pick a background sound and set its volume (mpv) |
| `T` | sleep timer: **off → 15 → 30 → 60 minutes** (then playback pauses) |
| `r` | mode: **Continuous → Repeat 1 → Off** |
| `s` / `S` | shuffle the upcoming queue / stop |
| `L` | interface language English ↔ Bahasa Indonesia (saved) |
| `Ctrl+T` / `Ctrl+Shift+T` | next / previous theme (saved right away) |
| `?` | keyboard help |
| `Q`, `Ctrl+Q`, `Ctrl+C` | quit |

**Lists** (Reciter, Surah, Collections, Library):

| Key | Action |
| --- | --- |
| `↑` `↓` / `j` `k`, `PgUp` `PgDn`, `Home` `End` | select |
| `Enter` | open the detail / play the row |
| `p` / `P` | play the row / play all |
| `x` | shuffle play |
| `a` / `A` | add the row / all rows to the queue |
| `f` | favorite / unfavorite |
| `m` | change the riwayah (moshaf) on a reciter page |
| `/` | filter this list (`Esc` clears the filter) |
| chips `All` `Group` `Country` `Riwayah` (`g` `o` `w`) | reciter filters |
| `t` | read the surah (Arabic text + translation) on the **Read** screen, without playing |
| `Esc` / `Backspace` | back |

### Reading vs listening to a surah

Two things are kept apart: **reading** the surah text and **listening** to a recitation.

- **Home** shows two cards at the top: **Read** (`t`) opens the text of the selected surah (Al-Fatihah at first) on the **Read** screen, and **Listen** (`d`) opens that surah's detail in the Surah section to pick a reciter. Both cards can be clicked. Below them are the *Top reciters* and *Groups* cards and shortcuts to the Reciter/Surah lists.

- **Surah detail** has a **Listen** chip (active) and **Read t**. Pick a reciter name in the **Choose reciter** list; the **Selected reciter** panel beside it shows the reciter that will play with **▶ Play** and **+ Queue** buttons, plus a preview of ayah 1 with its translation. On narrow screens this panel sits above the list.
  - **▶ Play** (`Enter` / `p`) — listen to the surah with the selected reciter.
  - **+ Queue** (`a`) — add it to the queue.
  - `P` — play the surah with every reciter.
  - **Read** (`t` or click the chip) — open the surah text on the **Read** screen. Reading does not start, change, or stop playback; `Esc` goes back to the Surah detail.

![Reciter choice in the Surah detail](docs/screenshots/surah-listen.png)
![Surah detail on a narrow screen](docs/screenshots/narrow-surah-listen.png)

- **The Read screen** uses the same text view as Now playing (chips `عربي` `ID` `EN`, `j`/`k` scroll, `[` `]` ayahs, `{` `}` other surahs), but without the `≈ Follow` chip and without highlighting the playing ayah — selecting an ayah only moves the reading position. `n` still opens **Now playing**, which follows the active track.

[Interactive Al-Fatihah prototype](docs/prototypes/surah.html) (an early design mockup)

The old letter shortcuts `H R S C G T F` and the `F7`/`F8` tabs were removed — use the numbers/`F1`–`F6`, the filter chips, or the `Ctrl+P` palette.

**Collections** — sub-tabs `[` `]`: Collections · Groups · Audio Stories · MP3Quran · Catalog. Paid stories show **"requires quranify login/premium"** — there is no attempt to get around the login/paywall.
**MP3Quran**: `/` search, `l` complete sets only, `Space` mark, `Enter` pick a reciter → surah list, `e` range (e.g. `1,36,67-114`), `m` moshaf, `p` play, `d` download (marked / selected), `t` read. **Catalog**: `{` `}` change the kind.
**Library** — sub-tabs `[` `]`: Favorites & History · **Queue** (`Enter` play, `x`/`Delete` remove, `K`/`J` move up/down, `C` clear upcoming) · Downloads (progress, `x` stop).
**Settings**: `Enter` changes a value (saved automatically) — language, **theme** (picker with preview), follow terminal light/dark, mouse, Arabic text mode (RTL), script, harakat, ayah marker, download folder and parallel downloads.

### Language

The interface is in **English** by default, with **Bahasa Indonesia** as the second language. Surah names, Arabic text, and catalog data are shown as they are in both.

- **Settings › Language** (`Enter`), the `L` key, or the `ID`/`EN` chip switch the language and save it to `settings.json` (`"ui_lang": "en"` or `"id"`).
- **`--lang en|id`** (`quranify --lang id` or `quranify tui --lang id`) or **`QURANIFY_LANG=en|id`** — for one session; nothing is saved until you pick a language in the TUI.

**Precedence:** `--lang` > `QURANIFY_LANG` > `settings.json` > `en`. An unknown value is skipped (the next level is used). Existing `settings.json` files that already contain `"ui_lang": "id"` keep Indonesian.

CLI output (non-TUI commands, help, and errors) is in English.

### Player bar

When the queue is empty, a single row shows **Nothing playing** and the queue button. With a track, a rounded card is shown at the bottom of the screen, with a **short status title** on the top border, 2 columns of padding, and every detail **inside** the card. The border carries no identity or time.

- **Border title** (accent): `▶ Now playing` · `❚❚ Paused` · `◌ Loading` · `✕ Error` · `Ready`; on narrow cards (< 52 columns) `▶ Playing` / `❚❚ Paused`.
- **6 rows** (height ≥ 24): (1) identity `1 Al-Fatihah` + the Arabic name on the left, the `Continuous` `1.0×` `sleep` chips and the volume on the right; (2) the `⇄` `‹‹` `❚❚`/`▶` `››` `↻` transport **centered on the card**; (3) full-width progress (sub-cell) with fixed-width times (`0:21` … `−0:34`); (4) meta (meaning · place · ayah count · `≈ ayah 4/7` · reciter · riwayah), the `☁ Quranify stream · not downloaded` badge (information, not a download button), and the queue position `≡ 1/5`.
- **Collapsing**: 100 columns is the same; 64 columns has no chips, a volume without a track, a short meta, and a `☁ stream` badge; 40 columns has a compact `‹‹` `❚❚` `››` transport, no volume, a short badge + `≡ 1/5`. Low-priority meta parts are dropped whole, not cut in the middle.
- **5 rows** (height 16–23): identity + short badge + queue; the transport in the middle (volume/chips on the right when there is room); progress. **1 row** (< 16): title, compact transport, queue.
- **States**: playing, paused (border title `❚❚ Paused`, `▶` stands out), loading a stream (an indeterminate bar + `◌ loading stream…`), ready (a track is loaded), error (red border, the cause, a `retry` pill), muted (`⨯ muted`).
- The `1.0×` chip is only shown with the `mpv` backend (the fallback players do not support speed).

The bar colors use the same semantic theme tokens as the rest of the UI (`bar.*`), so they follow the active [theme](#themes), including custom themes and the 256/16-color / `NO_COLOR` fallbacks.

![Player bar at 140 columns](docs/screenshots/player-bar-140.png)
![Player bar at 64 columns](docs/screenshots/player-bar-64.png)
![Player bar at 100 columns](docs/screenshots/player-bar-100.png)
![Player bar at 40 columns](docs/screenshots/player-bar-40.png)
![Compact 5-row card](docs/screenshots/player-bar-compact.png)
![Player bar states](docs/screenshots/player-bar-states.png)

**Now playing** (reading): the active ayah is highlighted in gold and followed automatically. Its position is an **estimate** (`≈`, from the text length of each ayah — the audio has no ayah timestamps). `j` `k` / `PgUp` `PgDn` scroll, `[` `]` previous/next ayah (jumps to the estimated time if that surah is playing), `{` `}` other surahs (text), `t` Arabic · ID · EN view, `f` follow the ayah, `Esc` back.

![Now playing](docs/screenshots/now-playing.png)

### Mouse

Mouse capture is on by default. What can be clicked:

| Click | Action |
| --- | --- |
| Section tabs (top/bottom) or the `☾ quranify` logo | switch section / Home |
| The `/ Search reciter, surah, ayah…` box | open the palette |
| The `ID`/`EN` chip | switch the language |
| List/table/card rows | select; click again (or double-click) to open/play |
| Filter chips, sub-tabs, riwayah chips | change the filter / sub-tab / moshaf |
| The `▶ Play all` `⇄ Shuffle` `+ Queue` `☆ Favorite` `‹ Back` `See all ›` buttons | as labeled |
| Player `⇄` `‹‹` `▶`/`❚❚` `››` `↻`, `≡` queue | shuffle, previous, play/pause, next, repeat mode, queue drawer |
| Volume: `−`, the track, the number/`muted` (`⨯`) | lower, set the level, mute/unmute |
| The `Continuous` / `1.0×` / `sleep` chips | repeat mode, speed, sleep timer |
| The `retry` pill (on error) | detect the player again and play again |
| The status title on the top border or the track identity in the player | open Now playing |
| Progress bar | click or drag to seek |
| Queue `↑` `↓` `✕`, mode chip | move / remove a track, Continuous · Repeat 1 · Off |
| Ayahs on the reading screen | select / jump to the ayah |
| Scroll wheel | scrolls the list under the pointer — including the Home page (3 rows per notch); the selection does not move — the arrow keys bring the view back to the selection. The scroll position is remembered per list. Over the player bar: no effect |
| Outside the drawer/palette | closes it |

In most terminals, **Shift+drag** still selects text. To select without Shift, turn mouse capture off:

```bash
quranify --no-mouse
QURANIFY_MOUSE=0 quranify
```

Or turn **Mouse** off in Settings (saved in `settings.json`).

### Media keys & OS media controls

Quranify can be controlled from outside the terminal — keyboard media keys, macOS Control Center/Now Playing, AirPods (tap/press), Linux desktop media widgets, and the Windows media flyout.

**Design summary**

| Layer | How it works | Platform |
|---|---|---|
| OS media controls (main) | the [`souvlaki`](https://crates.io/crates/souvlaki) crate: registers Quranify as a player and publishes *now playing* | macOS `MPNowPlayingInfoCenter` + `MPRemoteCommandCenter`; Linux **MPRIS** (D-Bus, pure-Rust zbus — no libdbus); Windows **SMTC** |
| Terminal media keys (fallback) | the kitty keyboard protocol (`DISAMBIGUATE_ESCAPE_CODES`) when the terminal supports it → `KeyCode::Media(..)` | Ghostty, kitty, WezTerm, foot, … |

- **Commands** accepted: play, pause, play/pause, next, previous, stop, seek forward/back (±10 s or the amount from the OS), set position, and volume (MPRIS; terminal volume keys ±5, mute).
- **Metadata** published: title `number · Latin name · Arabic name`, artist = reciter, album = riwayah/mushaf (or the stream origin), duration, position, and play state. Updated when the track/state changes, on seeks (a difference > 2 s), and every 10 s while playing. **No media URLs or artwork** — the stream-only rule still applies.
- **macOS from a terminal**: Control Center commands are delivered through the main queue, so Quranify creates an `NSApplication` (the *Accessory* policy: no Dock icon, does not steal focus) and pumps the main-thread run loop on every TUI iteration. mpv runs with `--input-media-keys=no` so they do not compete.
- **Windows**: SMTC needs an HWND → a hidden window is created (never shown) and its messages are pumped in the TUI loop.
- **Fails gracefully**: no session D-Bus (SSH, containers), a failed HWND, etc. → the status is *unavailable* and the TUI keeps running. The kitty protocol flags are always popped on exit and on panic.

**Turning it off**

```bash
quranify --no-media-controls          # for one run
QURANIFY_MEDIA_CONTROLS=0 quranify    # through the environment
QURANIFY_KEYBOARD_PROTOCOL=0 quranify # do not enable the kitty keyboard protocol
```

Or turn **OS media controls** off in Settings (saved in `settings.json`). Settings and the help screen (`?`) show the status: `active · Now Playing/MPRIS/SMTC`, `off`, or `unavailable (reason)`, and whether terminal media keys are active.

> On macOS the physical media keys are captured by the system (not the terminal), so they go through Now Playing; the kitty protocol is mostly useful on Linux/terminals that forward media keys.

### Themes

Six built-in themes (in `Ctrl+T` order):

| id | Name | Kind | Character |
| --- | --- | --- | --- |
| `madinah-night` | Madinah Night *(default)* | ☾ dark | deep green, emerald & gold accents |
| `dawn` | Dawn | ☀ light | warm white paper, deep green ink |
| `charcoal` | Charcoal | ☾ dark | neutral graphite, muted teal accent |
| `mushaf` | Mushaf | ☀ light | sepia paper, brown ink, illuminated green & red |
| `high-contrast` | High Contrast | ☾ dark | pure black, white text — all text ≥ 7:1 |
| `night-sea` | Night Sea | ☾ dark | calm night blue, sky-blue & sand |

**Renamed ids.** The theme ids used to be Indonesian (`malam-madinah`, `fajar`, `arang`, `kontras`, `laut-malam`). The old ids and names still work everywhere — `settings.json` (`theme`, `theme_light`, `theme_dark`), `--theme`, `QURANIFY_THEME`, and `extends` in custom themes — and are read as the new ids. A custom theme that clashed with a built-in now gets a `-custom` suffix (formerly `-kustom`).

![Six themes](docs/screenshots/themes-contact-sheet.png)

How to pick one:

- **`Ctrl+T`** — the next theme, saved right away to `settings.json` (`Ctrl+Shift+T` goes back). It is handled before a plain `t`, so `t` (read the surah / change the text view) is unchanged.
- **Settings › Theme** (`Enter`) — a picker with **live preview**: `↑`/`↓` try, `Enter` saves, `Esc` cancels (back to the original theme). The right panel shows the text contrast against the background and warnings from custom files.
- **Palette** `Ctrl+P` → `>theme` (picker, next, previous, reload custom files) or `>theme dawn` to use one theme directly.
- **`--theme <name|path>`** or **`QURANIFY_THEME=<name|path>`** — for one session (name, id, or a `.toml` file path).
- `quranify themes` — the theme list (`*` = active) with warnings; `quranify themes <name>` — token details.

**Precedence:** `--theme` > `QURANIFY_THEME` > `settings.json` > `madinah-night`. A theme that cannot be found never stops the start: Madinah Night is used with a notice.

**Follow terminal light/dark** (Settings, **off by default**): on start — only when there is no `--theme`/`QURANIFY_THEME` — Quranify asks the terminal for its background color (OSC 11, ±200 ms; `COLORFGBG` fallback) and uses `theme_light` (default `dawn`) or `theme_dark` (default `madinah-night`) from `settings.json`. Picking a theme manually turns this option off.

#### Custom themes (TOML)

Put `.toml` files in a `themes/` folder next to `settings.json` (Linux `~/.config/quranify-dl/themes/`, macOS `~/Library/Application Support/quranify-dl/themes/`, Windows `%APPDATA%\quranify-dl\themes\`). The id is the file name. Custom themes come after the built-in ones in `Ctrl+T`, the picker, and the palette; `>theme reload` reads them again without a restart.

```toml
# ~/.config/quranify-dl/themes/violet-dawn.toml
[meta]
name = "Violet Dawn"           # display name (default: the file name)
extends = "night-sea"          # base theme (default: madinah-night); may be another custom theme
kind = "dark"                  # dark | light (default: from the base theme)

[colors]                       # only the tokens you override; the rest come from the base theme
"bg.app"   = "#120f1c"
"bg.card"  = "#1b1630"
accent     = "#b48cf0"
"accent.on" = "#140c22"
gold       = "#f0c987"
"sel.bg"   = { rgb = "#2e2450", ansi256 = 54 }   # full form: forces the 256-color index
"text.dim" = { rgb = "#8a80a6", ansi16 = "dark-gray" }

[colors.bar]                   # nested table = "bar." prefix
border = "#7d6fa8"
"progress.track" = "#3a3158"

[hue]                          # optional: monogram colors
list = ["accent", "gold", "info", "#e88fb0", "warn"]   # tokens or hex
```

- **Tokens**: `bg.app` `bg.panel` `bg.card` `bg.chip` `sel.bg` `sel.fg` `border` `border.focus` `text` `text.secondary` `text.dim` `accent` `accent.soft` `accent.on` `gold` `gold.soft` `info` `warn` `danger` `danger.on` `prem` `quran.arabic` `quran.active.bg` and the player bar `bar.bg` `bar.border` `bar.shadow` `bar.pill.bg` `bar.pill.fg` `bar.pill.hover` `bar.pill.pressed` `bar.progress.fill` `bar.progress.track` `bar.badge.stream.fg` `bar.badge.stream.bg` `bar.badge.queue.fg` `bar.badge.queue.bg`. The whole UI — the player bar included — reads the same tokens.
- **Values**: `"#rrggbb"`, `"#rgb"`, another token name (alias), or `{ rgb, ansi256, ansi16 }`. Without `ansi256` → the nearest xterm index; without `ansi16` → from the base theme.
- **Derived colors** are computed after the overrides: changing `accent` also changes `border.focus`, `bar.progress.fill`, and the first monogram color, unless they are set explicitly.
- **`extends`** is recursive (at most 4 levels). An id equal to a built-in theme becomes `<id>-custom`, unless `[meta] override = true`.
- **Validation** — never fails the start: an invalid color → the base theme value + a warning; an unknown token/key → ignored + a warning; an unknown/cyclic `extends` → Madinah Night; broken TOML → the theme is marked `⚠` and uses Madinah Night; a missing file → Madinah Night. Text contrast below 4.5:1 gets a warning. Warnings are shown in the picker, in a toast on start, and in `quranify themes`.

### Colors & icons

The color profile is detected automatically: **true color** (Ghostty, iTerm2, WezTerm, Kitty, Windows Terminal, `COLORTERM=truecolor`), **256 colors** (`TERM=*256color`), **16 colors** (no backgrounds, the selection uses reverse video), and **monochrome** when `NO_COLOR` is set.

- `QURANIFY_COLORS=truecolor|256|16|mono` — force a profile.
- Every theme has 256- and 16-color equivalents. With **16 colors** the background belongs to the terminal and text uses the terminal's default color (`Reset`), so light and dark themes stay readable in light and dark terminals. `NO_COLOR` ignores the theme.
- `QURANIFY_ICONS=ascii` — ASCII icons (`>` `||` `<<` …) for fonts without Unicode symbols.

![Command palette](docs/screenshots/palette.png)

Narrow screens (64 columns):

![Reciter at 64 columns](docs/screenshots/narrow-reciter.png)
![Now playing at 64 columns](docs/screenshots/narrow-now-playing.png)

## Quranify streams — limits

- **Streaming only**, like the web player (the moshaf server + `surah_id.mp3`, a collection's `audio_URL`, a story's `free_audio_url`). No downloads, recordings, or media cache on disk.
- Every download path **refuses** Quranify media hosts.
- `quranify.pro/api/` is never called. Metadata comes from the bundled catalog snapshot (`data/quranify_catalog.json`) and, when needed, lazily from public HTML (rate-limited, cached for 24 hours in `~/.cache/quranify-dl/quranify-meta`).
- Content that needs a login/premium only shows a message, with no bypass.

## Arabic display (RTL)

Most terminals do no bidi/shaping, so Arabic letters look reversed and disconnected. quranify reshapes them (Arabic presentation forms, lam-alef ligatures) and reorders each line (Unicode bidi), then aligns it right. Long ayahs are word-wrapped on the logical text **before** bidi, by cell width after shaping.

| Mode (`--arabic-script` / `QURANIFY_ARABIC_SCRIPT`) | Contents |
| --- | --- |
| `simple` (default) | Tanzil simple with harakat, without mushaf marks (U+06D6–U+06ED removed, alef wasla → alef) |
| `simple-clean` | without harakat |
| `uthmani` | full Uthmani script (needs a mushaf font) |

- `--no-harakat` / `QURANIFY_HARAKAT=0` — hide harakat.
- `--ayah-marker ornament` / `QURANIFY_AYAH_MARKER=ornament` — the ﴿١﴾ marker (default `(١)`).
- **RTL mode** (Settings › *Arabic text (RTL)*, `rtl_mode` in `settings.json`, or `QURANIFY_RTL`):
  - **Shape** (default, `QURANIFY_RTL=1`) — quranify always reshapes + reorders bidi itself. Right for Ghostty and iTerm2: in the TUI's alternate screen neither of them does bidi itself.
  - **Auto** (`QURANIFY_RTL=auto`) — detect the terminal: Ghostty/iTerm2/others → shaped; Konsole/mlterm → terminal bidi. Force the detection result with `QURANIFY_TERM_BIDI=1` (the terminal has native bidi) or `QURANIFY_TERM_BIDI=0`. Settings shows the detection result.
  - **Off** (`--no-rtl-shaping` / `QURANIFY_RTL=0`) — for terminals with native bidi (mlterm, Konsole with bidi, some VTE terminals).
- Kitty double-size text (OSC 66) is not used yet (experimental, off).

Recommended fonts: Noto Naskh Arabic / Noto Sans Arabic / Amiri / Scheherazade New as a fallback for the mono font (Kitty, WezTerm, iTerm2, Windows Terminal).

## Development

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run --example screenshot -- /tmp/quranify-rs   # PNGs from the TestBackend
```

**Releases** (`.github/workflows/release.yml`): pushing a `v*` tag builds 5 targets (Linux x86_64/aarch64, macOS arm64/x86_64, Windows x86_64) and publishes a GitHub Release; tags with `-rc`, `-beta`, or `-alpha` are published as prereleases. *Actions › Release › Run workflow* (`workflow_dispatch`) = a dry run: every target is built and packaged as an artifact, with no release. See [CHANGELOG.md](CHANGELOG.md).

Layout: `src/cli.rs` (clap), `src/tui/` (ratatui), `src/labels.rs` (UI strings and language selection), `src/player/` (mpv IPC, fallbacks, playlist, sources), `src/mp3quran.rs`, `src/download.rs`, `src/tanzil.rs`, `src/textcache.rs`, `src/rtl.rs`, `src/quranify.rs` + `src/qf_pages.rs` (Quranify catalog), `src/mapping.rs` (Quranify → MP3Quran mapping).

## Attribution

- **Code:** [MIT](LICENSE) license.
- **Arabic text:** [Tanzil Project](https://tanzil.net) — verbatim copy, the text is not modified; the copyright notice is kept in `text/sources/`.
- **Translations (via Tanzil):** Ministry of Religious Affairs of Indonesia / Kementerian Agama RI (id), Saheeh International (en).
- **Downloaded audio:** [MP3Quran](https://mp3quran.net/) API v3 — respect their terms if you redistribute audio.
- **Quran.com / Quran Foundation:** surah metadata reference.
- **Quranify:** content © Quranify / Media Content Labs, LLC. Only public metadata and streaming for personal listening; not part of this tool's MIT license.
