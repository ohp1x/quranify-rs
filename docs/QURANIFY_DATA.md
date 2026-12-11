# Quranify catalogs

The app loads `data/quranify_catalog.json` from the project's `main` branch on GitHub and keeps a local cache of validated metadata. Publishing a new version of the file to `main` updates the default catalog for existing installations. Home offers surah shortcuts and loads MP3Quran reciters when the Quranify catalog is unavailable. [Default catalog JSON](https://github.com/upiksaleh/quranify-rs/blob/main/data/quranify_catalog.json)

The Quranify web player offers free recitations and may prompt for sign-in during listening. Quranify's terms restrict automated access and collection of its content. Use a feed and recordings you have permission to access. [First listen](https://quranify.pro/en/help/first-listen) · [Quranify Terms of Use](https://quranify.pro/en/terms)

## Override the default source

Set either environment variable before starting the CLI or TUI.

| Variable | Source |
| --- | --- |
| `QURANIFY_CATALOG_FILE` | Path to a local JSON catalog |
| `QURANIFY_CATALOG_URL` | Direct HTTPS URL for an authorized feed served as JSON |

The local file takes precedence, followed by the custom HTTPS URL and the default GitHub feed. Use a direct HTTPS URL without credentials, a query, or a fragment. The response can use a JSON media type such as `application/json`, or `text/plain` for a URL ending in `.json`. Catalogs can be up to 8 MiB.

```sh
export QURANIFY_CATALOG_FILE="$PWD/authorized-catalog.json"
quranify catalog status
quranify catalog refresh
quranify list-quranify reciters
```

On PowerShell set `$env:QURANIFY_CATALOG_FILE = "C:\path\to\authorized-catalog.json"` before running the commands.

## Cache and updates

`catalog status` reports the source and cache state. The app validates local files on load. When you open the TUI or run a command that loads the catalog online, the app checks the default feed if the cache is at least five minutes old. Custom HTTPS feeds use a 24-hour refresh interval. `catalog refresh` checks for an update immediately. When the server provides an ETag or Last-Modified header, the app sends it to reuse the saved content until the source changes.

A validated copy of the catalog is cached per source under `quranify-meta/` in the cache directory. The TUI can show the saved catalog while it checks for updates in the background. After a transient fetch or validation error, browsing can continue with the last usable copy from the same source. With `--offline` you can browse a local file or an available cached catalog. Feeds served with `Cache-Control: no-store` are kept in memory for the current session. [Cache paths](CONFIGURATION.md#configuration)

## Feed format

Use a JSON object with at least one section. This example describes one reciter and one recording using placeholder data.

```json
{
  "reciters": [
    {
      "id": 1,
      "name": "Example Reciter",
      "moshafs": [
        {
          "id": 1,
          "name": "Hafs",
          "server": "https://audio.example.org/reciter",
          "surah_list": [
            { "surah_id": 1, "surah_number": 1 }
          ]
        }
      ]
    }
  ]
}
```

A moshaf's stream is located at `<server>/<surah_id>.mp3`. `surah_number` identifies the Quran surah (1–114) and `surah_id` is the positive ID used in the media path. Stream references use stable HTTPS URLs without credentials, query strings, or fragments.

Other sections may include `surahs`, `surah_collections`, `reciter_collections`, `audio_stories`, `site_languages`, `help_pages_en`, and `blog_posts_en`. Use unique reciter, surah, and story IDs and unique collection slugs. Collection tracks can provide an authorized `audio_URL`. For excerpts, set `"is_clip_or_special": true` and omit `surah_number` when it does not apply. Audio story previews use `free_audio_urls` keyed by language.

## Play or find a downloadable equivalent

Once you have a feed with the relevant items, use `play-quranify` with one of these selectors.

```sh
quranify play-quranify --reciter 1 --surah 1
quranify play-quranify --collection example-collection
quranify play-quranify --story example-story --lang en
```

Quranify audio is streamed for personal listening through mpv with memory-only buffering. You can list potential MP3Quran matches with `quranify list-quranify reciters --map`. `quranify download --collection <slug>` downloads eligible full-surah matches from MP3Quran. [MP3Quran download options](USAGE.md#play-and-download-mp3quran-recitations)
