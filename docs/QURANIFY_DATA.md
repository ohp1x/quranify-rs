# Quranify public data (quranify.pro)

This document summarizes the **data types visible on the public Quranify site**, how that data was found, and how `quranify-dl` refers to it. It is **not** official Quranify API documentation, and this tool is **not affiliated** with Quranify.

Rechecked on **15 November 2026 (WITA / Asia/Makassar, UTC+8)** from the public HTML pages, the sitemaps for every language, and the group, collection, and 7,365 EN recording pages. Requests were rate-limited and for metadata only. Quranify audio is **only streamed**, never saved.

## Limits kept on purpose

- **No media downloads** from `media.quranify.pro`, `media-gateway.quranify.pro`, `hls.quranify.pro`, or Quranify's `*.r2.dev`: no audio, images, or `*.json.gz` transcripts.
- Quranify's `robots.txt` contains `Disallow: /api/` and `Disallow: /api$` for `User-Agent: *`. This tool **never calls** `https://quranify.pro/api/`.
- Other hosts that appear in the Content-Security-Policy (`api-web.quranify.pro`, `api-new.quranify.pro`) are **not used** for downloads or mirroring.
- Reciter photos and collection covers are only kept as **text URLs** (not downloaded).
- For each catalog item, this tool looks for an **open-source equivalent** (mainly [MP3Quran](https://mp3quran.net/api/v3/reciters?language=eng)). When there is none, the item is marked *quranify only, view on quranify.pro* plus a link.

Metadata sources: the sitemaps and the Next.js prerendered HTML (`self.__next_f` / *flight data*) of public pages.

## Site languages (8)

From the `hreflang` links and the sitemaps:

| Code | Language | URL |
|------|----------|-----|
| ar | العربية (RTL) | https://quranify.pro/ar |
| de | Deutsch | https://quranify.pro/de |
| en | English | https://quranify.pro/en |
| es | Español | https://quranify.pro/es |
| fr | Français | https://quranify.pro/fr |
| id | Bahasa Indonesia | https://quranify.pro/id |
| ms | Bahasa Melayu | https://quranify.pro/ms |
| ru | Русский | https://quranify.pro/ru |

## Reciters / qari

- **72 reciters** in the main `/en/reciters` and `/en/reciters/all` indexes (still 72 unique slugs in the sitemap; 576 URLs = 72 × 8 languages). All 72 pages have exactly **one public moshaf** (server + `surah_list`): 69 Hafs A'n Assem, 2 Warsh, 1 Aldori A'n Abi Amr.
- **89 identities** are visible overall (72 + 17 extra ids from groups/collections/JSON-LD, not new reciter pages). **75 are playable**: 72 moshaf streams + 3 collection-only (Saud Al-Jumaa 999, Ibrahim ash-Shishani 1013, Umair Shamim 1030). **14 have no public audio**: Ismail Annuri (1040), Omar Bn DiaaAldeen (21198), plus 12 placeholders (`1009`, `1034–1039`, `1041–1045`) — no reciter page and no collection `audio_URL` (probably app/premium only). CDN URLs are never guessed.
- Metadata fields (from `initialReciters` / the reciter pages): `id`, `name`, `name_other_languages`, `country_code`, `country_name`, `photo_url` (text), `is_new`, `hls_done`. The detail pages add `bio`, `letter`, `social_links`, and `moshaf` + `surah_list` (the available surah numbers).
- Many classic ids match [MP3Quran](https://mp3quran.net/) ids (e.g. 123 Mishary Alafasy, 54 Sudais, 92 Yasser Al-Dosari, 51 Abdul Basit, 118 Al-Husary). The mapping still checks name similarity so new ids are not mixed up.
- Page URLs: `/{lang}/reciters/{slug}`, e.g. `/en/reciters/yasser-al-dosari-sa`.
- Photos (not downloaded): `https://media.quranify.pro/images/reciters/{id}/photo.jpg` or `white_avatar.jpg`.

Countries seen in the index: AE, DZ, EG, GB, GH, IN, IQ, KW, KZ, MA, OM, RU-CE, SA, SD, SO, SY, TJ, US, UZ, YE, and a few more among the collection reciters.

## Surahs (114)

Index pages: `/{lang}/surah` and `/{lang}/surah/{slug}`.

Fields: `id` (1–114), `nameArabic`, `transliteration`, `translation` (English on `/en`), `revelationType` (`meccan` / `medinan`), `totalVerses`.

Surah sitemap: 912 URLs = 114 × 8 languages.

## Reciter × surah recordings

The `recordings-{lang}.xml` sitemaps list `/{lang}/reciters/{slug}/{surah-slug}` pages.

Roughly **7,365 English pages** (the count differs slightly between locales, 7,362–7,368). This is recording availability on the Quranify site, **not** files this tool downloads. Open equivalents: per-surah audio from MP3Quran, or per-ayah audio from Quran.com if needed.

## Surah collections / playlists (11)

Pages: `/{lang}/collections/{slug}`.

| Slug | Title (EN) | Kind | Tracks (when checked) |
|------|------------|------|-----------------------|
| focus-work | Focus & Work | thematic | 8 |
| most-beautiful-recitations | Most Beautiful Recitations | thematic | 23 |
| sleep-mode | Sleep Mode | thematic | 4 |
| duaa-ruqia | Duaa & Ruqia | thematic | 9 |
| emotional-recitations | Emotional Recitations | thematic | 9 |
| muhammad-al-luhaidan | Muhammad Al-Luhaidan | special set | 16 |
| yasser-al-dosari | Yasser Al-Dosari | special set | 9 |
| abdul-rahman-mossad | Abdul Rahman Mossad | special set | 8 |
| umair-shamim | Umair Shamim | special set | 29 |
| mahdi-ash-shishani | Mahdi ash-Shishani | special set | 31 |
| ibrahim-ash-shishani | Ibrahim ash-Shishani | special set | 13 |

**159 tracks** in total. Each track has a `title` (sometimes an ayah range such as “Al-Baqarah 257-274”, an “in salah version”, or “Ayatul Kursi”), a `surah_number`, and a reciter. Quranify audio URLs are **not stored for downloading**.

Mapping:

- A **full surah** track + a matching reciter on MP3Quran → can be downloaded from MP3Quran.
- A **clip / ayah range / special version** track → *quranify only, view on quranify.pro* (the closest open equivalent is only the full surah, not the same clip).

## Reciter collections / groupings (9)

Pages: `/{lang}/reciters/collections/{slug}`.

| Slug | Title | Reciters (when checked) |
|------|-------|-------------------------|
| top-reciters | Top Reciters | 13 |
| new-reciters | New reciters | 1 |
| from-kz | From Kazakhstan | 3 |
| from-sa | From Saudi Arabia | 37 |
| from-eg | From Egypt | 14 |
| from-uz | From Uzbekistan | 4 |
| from-ru | From Russia | 3 |
| tajwid | Best for Tajwid | 7 |
| other | Other reciters | 22 |

“Your favourites” (`my-favourites`) appears on the home page as a per-user slot and has no fixed public membership.

## Prophet stories / Audio Stories (5)

Not in the sitemap. They appear on the home page (`audioStories`). When checked:

1. Idris (A.S.)
2. Lut (A.S.)
3. Ayyub (A.S.)
4. Yunus (A.S.) — the only one that is `is_free` / a preview, with episodes and en/ar/ru languages
5. Salih (A.S.)

The audio, the `.json.gz` transcripts, and the covers are **proprietary Quranify content**. This tool only shows the title, the description, and a link to https://quranify.pro/en with the *quranify only* status. There is no equivalent open source.

## Text, translations, and tafsir

The web UI mentions an ayah reader, translations, and tafsir (`chooseTafsir`, ayah sync). Quranify's tafsir content is not fetched (and `/api/` is not called).

Open equivalents used by this tool:

- Uthmani Arabic text + surah metadata: [Tanzil](https://tanzil.net/)
- Indonesian (Kemenag) and English (Saheeh International, plus other options on Tanzil) translations
- Per-ayah recitation / timing (if used): [Quran.com API v4](https://api.quran.com/api/v4/)

## Other pages (not core player data)

- Help: 48 `/en/help/…` pages (plus categories), including the official downloads, features, and Audio Stories.
- Blog: 11 English posts (app comparisons, Ramadan plans, reciter biographies, etc.).
- Static pages: `/about`, `/premium`, `/for-reciters`, `/influencers`, `/download`, `/landing`.
- Product features mentioned in the help center that are not a catalog that can be listed in full from public pages: sleep timer, background sounds, memorization mode, listening stats, Premium/offline in the mobile apps. Not mirrored.

## Sitemaps

Index: https://quranify.pro/sitemap.xml

- `pages.xml`, `reciters.xml`, `collections.xml`, `surahs.xml`, `help.xml`, `recitations.xml`
- `recordings-{ar,de,en,es,fr,id,ms,ru}.xml`

## Mapping to open sources (design summary)

| Quranify type | Open equivalent | When there is none |
|---------------|-----------------|--------------------|
| Reciter | MP3Quran reciter (by name, sometimes the same id) | link to the Quranify reciter page |
| Full surah recording | MP3Quran `{server}NNN.mp3` | link to the recording on quranify.pro |
| Collection track (full surah) | the mapped reciter's MP3Quran surah | link to the collection |
| Clip / special version track | — | *quranify only, view on quranify.pro* |
| Prophet story | — | *quranify only, view on quranify.pro* |
| Text / translation / tafsir | Tanzil, Quran.com | — |
| Site UI languages | the 8 locales above (informational) | — |

The catalog snapshot (without Quranify audio URLs) is bundled at `data/quranify_catalog.json` (in the Python version: `src/quranify_dl/data/quranify_catalog.json`) so the TUI/CLI can show the data offline.
