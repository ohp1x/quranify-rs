# Usage

Run `quranify` or `quranify tui` to open the interface. Each CLI command has its own help, for example `quranify play --help`.

## Read, listen, and navigate

On **Home**, use **Read** (`t`) for the surah text or **Listen** (`d`) to choose a reciter. In Surah detail, `Enter` plays the selected reciter and `a` queues the selection. **Now playing** (`n`) shows the text and follows the active ayah. The `≈` marker indicates an estimate based on verse length.

The TUI requires at least 40 columns by 12 rows. At 100 columns it can show the list and detail side by side, and at 120 columns it can dock the queue next to Now playing.

| Key | Action |
| --- | --- |
| `1`–`6` or `F1`–`F6` | Home, Reciter, Surah, Collections, Library, Settings |
| `↑` / `↓` or `k` / `j` | Move through a list |
| `Tab` / `Shift+Tab` | Switch panels, or sections in a narrow terminal |
| `Enter` / `Esc` | Open or confirm / go back |
| `/` | Filter the current list |
| `Ctrl+P` or `Ctrl+K` | Search the palette with `>` for commands, `@` for reciters, `#` for surahs, or `:` for ayahs (e.g. `:36:12`) |
| `t` / `n` / `q` | Read the selected surah / open Now playing / open the queue |
| `p` / `P` | Play the selected row / play all |
| `a` / `A` | Add the selected row / add all to the queue |
| `f` / `m` | Toggle favorite / change the reciter's moshaf |
| `Space` | Pause or resume |
| `<` / `>` | Previous or next track |
| `←` / `→` or `,` / `.` | Seek 10 seconds, or 30 with Shift |
| `+` / `-` / `M` | Adjust volume / mute |
| `V` / `T` | Cycle playback speed (mpv) / set a 15-, 30-, or 60-minute sleep timer |
| `B` / `r` / `s` / `S` | Background sounds (mpv) / repeat mode / shuffle queue / stop |
| `L` / `Ctrl+T` | Switch language / cycle themes |
| `?` / `Q` | Help / quit |

In the reading views, switch between Arabic, Indonesian, and English with the language chips or `t`. Use `[` / `]` to move between ayahs and `{` / `}` to move between surahs. Use `f` in Now playing to toggle following the active ayah. In Collections or Library, `[` / `]` switches subtabs.

Mouse mode lets you click tabs, list rows, and player controls, drag the progress bar, and scroll the list under the pointer. Use `Shift` and drag to select text in terminals that support it, or start with `quranify --no-mouse`.

## Play and download MP3Quran recitations

```sh
quranify list-qari alafasy --complete
quranify list-qari sudais --json --lang ar
quranify play --reciter alafasy --surah 1,36,67-114
quranify download --reciter alafasy --surah 1,36 --out ./quran-data
quranify play --reciter alafasy --surah 1,36 --local ./quran-data --repeat
```

`--complete` filters for reciters with a complete 114-surah moshaf. `--reciter` accepts a name or ID and can be repeated, and `--moshaf` selects a specific edition. See `quranify download --help` for parallelism, disk space, and moshaf options.

Downloads are retried and use `NNN.mp3.part` while in progress. Rerun the download command to resume. Completed audio and edition metadata are stored at `<out>/audio/<reciter>_<moshaf>_<slug>/NNN.mp3` and `meta.json`. Keep the metadata alongside the audio for lookup by reciter and surah. Playback checks the local library before trying a stream.

mpv is the recommended backend. For local or MP3Quran audio, the available fallbacks are `ffplay`, `mpg123`, and `vlc`, with basic transport controls. You can choose a backend with `play --backend`. `quranify doctor` shows the detected backend.

### Background sounds and desktop controls

With mpv, press `B` or choose **Background sounds** in the palette. Choose Rain, River, Campfire, or a local audio file, and set its volume separately. The loop follows pause and mute and stops when the queue ends. [Recording credits](ATTRIBUTIONS.md)

```sh
quranify play --reciter alafasy --surah 36 --ambient rain --ambient-volume 15
quranify play --reciter alafasy --surah 36 --ambient-file ./rain.ogg
```

The TUI supports desktop media controls through Linux MPRIS, macOS Now Playing, and Windows SMTC. Terminals with kitty keyboard protocol support can also forward media keys. The help and Settings screens show the status. Start with `--no-media-controls` to turn desktop integration off for a session.

## Download text and use offline mode

```sh
quranify text --out ./quran-data
quranify text --translation id.indonesian --translation en.sahih
quranify --offline
quranify --offline play --reciter alafasy --surah 1 --local ./quran-data
```

`text` saves the original Tanzil sources under `<out>/text/sources/` and generates `ayahs.json`, `surahs.json`, `quran.json`, and `by-surah/NNN.json` under `<out>/text/`. The default translations are Indonesian and English. You can also fetch text with `download --text`.

`--offline` disables network access for the session. It uses local downloads and available cached data, and reports a miss when a requested resource needs the network. Use the same download folder for the TUI (under Settings) and CLI (`--local` for playback).

## Optional Quranify feeds

The Quranify listing and streaming commands use the project catalog from GitHub by default. They support reciters, collections, and story previews when present in the feed. You can choose a local catalog file or another HTTPS feed. [Feed setup and playback](QURANIFY_DATA.md)

## Files and settings

Favorites and history are stored as metadata in `library.json` in the configuration directory. Text and provider catalog caches are kept separately from downloads. [Paths and settings](CONFIGURATION.md)
