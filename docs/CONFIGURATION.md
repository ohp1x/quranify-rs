# Configuration

Quranify reads `settings.toml` from its configuration directory. Changes in the TUI's Settings are saved there, preserving comments and other keys. Run `quranify doctor` to find the paths on your machine.

| Platform | Configuration | Cache |
| --- | --- | --- |
| Linux | `~/.config/quranify-dl/` | `~/.cache/quranify-dl/` |
| macOS | `~/Library/Application Support/quranify-dl/` | `~/Library/Caches/quranify-dl/` |
| Windows | `%APPDATA%\quranify-dl\` | `%LOCALAPPDATA%\quranify-dl\` |

`XDG_CONFIG_HOME` and `XDG_CACHE_HOME` override the base directories. Quranify appends `quranify-dl` to each base. The default download directory is `quran-data` under your working directory. To change it, set `out_dir` or select the download folder in Settings.

Copy the example into the configuration directory as `settings.toml` and edit the entries you need. Unspecified keys use defaults. If Quranify cannot read a valid `settings.toml`, it reads the previous `settings.json` when available. The next successful save writes TOML and preserves the legacy JSON file. [Example settings](examples/settings.toml)

## Language and session overrides

The TUI uses English (`en`) by default and supports Bahasa Indonesia (`id`). Press `L`, click the language chip, or use **Settings → Language** to save a preference. For one session, pass `--lang id` or set `QURANIFY_LANG=id`. The flag takes priority over the environment, then `ui_lang` from the settings file.

| Setting | Flag | Environment |
| --- | --- | --- |
| `ui_lang` | `--lang en\|id` | `QURANIFY_LANG` |
| `theme` | `--theme <id-or-path>` | `QURANIFY_THEME` |
| `mouse` | `--no-mouse` | `QURANIFY_MOUSE=0` |
| `media_controls` | `--no-media-controls` | `QURANIFY_MEDIA_CONTROLS=0` |
| `rtl_mode` | `--no-rtl-shaping` | `QURANIFY_RTL=shape\|auto\|off` |
| `arabic_script` | `--arabic-script simple\|simple-clean\|uthmani` | `QURANIFY_ARABIC_SCRIPT` |
| `show_harakat` | `--no-harakat` | `QURANIFY_HARAKAT=0` |
| `ayah_marker` | `--ayah-marker paren\|ornament` | `QURANIFY_AYAH_MARKER` |

These settings follow flag → environment → settings file → default. Set `QURANIFY_KEYBOARD_PROTOCOL=0` to disable terminal media-key forwarding.

## Arabic display

- **Script.** `simple` is the default terminal-friendly display. `simple-clean` omits vowel marks. Choose `uthmani` for the full script. `ayah_marker = "ornament"` displays `﴿١﴾` in place of the default `(١)`.
- **Direction.** `rtl_mode = "shape"` lets Quranify shape and reorder right-to-left text. Choose `"off"` for a terminal that handles bidi itself. `"auto"` detects native bidi support, with `QURANIFY_TERM_BIDI=1` or `0` to override detection.
- **Fonts.** Set an Arabic fallback such as Noto Naskh Arabic, Noto Sans Arabic, Amiri, or Scheherazade New if your terminal font is missing glyphs.

## Themes

| ID | Theme |
| --- | --- |
| `madinah-night` | Madinah Night (default) |
| `dawn` | Dawn |
| `charcoal` | Charcoal |
| `mushaf` | Mushaf |
| `high-contrast` | High Contrast |
| `night-sea` | Night Sea |

Press `Ctrl+T` or `Ctrl+Shift+T` to cycle themes, or preview them in **Settings → Theme**. Use `quranify themes` to list themes and warnings, and `quranify themes <id>` for a theme's colors. Older Indonesian theme IDs remain valid.

To follow the terminal's background color, enable the corresponding option in Settings or set `theme_auto = true`. Choose the two variants with `theme_light` and `theme_dark`. A session theme override takes priority.

### Custom themes

Put TOML files in `themes/` next to `settings.toml`. The file stem is the theme ID. Use `--theme path/to/theme.toml` to try a theme from another directory, and `>theme reload` in the palette to reload installed themes. [Example theme](examples/violet-dawn.toml)

The bundled themes are also written in TOML. You can copy a palette to your theme directory and adjust it with the same syntax. [Built-in palettes](https://github.com/upiksaleh/quranify-rs/tree/main/data/themes)

Set `[meta].extends` to inherit an existing theme and put overrides in `[colors]`. Colors accept hex, another token's name, or a table with `rgb` and optional `ansi256` and `ansi16` values. Quote tokens containing a dot or use a nested table such as `[colors.bar]`. Invalid or unknown values produce warnings in the picker and the CLI. A custom ID that matches a built-in gets a `-custom` suffix unless `[meta].override = true`.

Quranify detects true color, 256 colors, and 16 colors. It honors `NO_COLOR`. Use `QURANIFY_COLORS=truecolor|256|16|mono` to set the profile explicitly, or `QURANIFY_ICONS=ascii` for ASCII symbols.
