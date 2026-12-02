# Data publik Quranify (quranify.pro)

Dokumen ini merangkum **tipe data yang terlihat di situs publik Quranify**, cara data itu ditemukan, dan bagaimana `quranify-dl` merujuknya. Ini **bukan** dokumentasi API resmi Quranify, dan alat ini **tidak berafiliasi** dengan Quranify.

Diperiksa ulang pada **15 November 2026 (WITA / Asia/Makassar, UTC+8)** dari halaman HTML publik, sitemap semua bahasa, halaman grup, koleksi, dan 7.365 halaman rekaman EN. Permintaan dibatasi dan hanya untuk metadata. Audio Quranify **hanya dialirkan**, tidak disimpan.

## Batas yang sengaja dijaga

- **Tidak mengunduh media** dari `media.quranify.pro`, `media-gateway.quranify.pro`, `hls.quranify.pro`, atau `*.r2.dev` Quranify: tidak ada audio, gambar, atau transkrip `*.json.gz`.
- `robots.txt` Quranify memuat `Disallow: /api/` dan `Disallow: /api$` untuk `User-Agent: *`. Alat ini **tidak memanggil** `https://quranify.pro/api/`.
- Host lain yang muncul di Content-Security-Policy (`api-web.quranify.pro`, `api-new.quranify.pro`) **tidak dipakai** untuk unduhan atau pencerminan.
- Foto reciter dan sampul koleksi hanya disimpan sebagai **URL teks** (tidak diunduh).
- Untuk setiap item katalog, alat ini mencari **padanan sumber terbuka** (terutama [MP3Quran](https://mp3quran.net/api/v3/reciters?language=eng)). Jika tidak ada, item ditandai *quranify only, view on quranify.pro* plus tautan.

Sumber metadata: sitemap, HTML prerender Next.js (`self.__next_f` / *flight data*) pada halaman publik.

## Bahasa situs (8)

Tautan `hreflang` dan sitemap:

| Kode | Bahasa | URL |
|------|--------|-----|
| ar | العربية (RTL) | https://quranify.pro/ar |
| de | Deutsch | https://quranify.pro/de |
| en | English | https://quranify.pro/en |
| es | Español | https://quranify.pro/es |
| fr | Français | https://quranify.pro/fr |
| id | Bahasa Indonesia | https://quranify.pro/id |
| ms | Bahasa Melayu | https://quranify.pro/ms |
| ru | Русский | https://quranify.pro/ru |

## Reciter / qari

- **72 reciter** di indeks utama `/en/reciters` dan `/en/reciters/all` (tetap 72 slug unik di sitemap; 576 URL = 72 × 8 bahasa). Semua 72 halaman punya tepat **satu moshaf publik** (server + `surah_list`): 69 Hafs A'n Assem, 2 Warsh, 1 Aldori A'n Abi Amr.
- **89 identitas** terlihat secara keseluruhan (72 + 17 ID tambahan dari grup/koleksi/JSON-LD, bukan halaman reciter baru). **75 dapat diputar**: 72 aliran moshaf + 3 hanya koleksi (Saud Al-Jumaa 999, Ibrahim ash-Shishani 1013, Umair Shamim 1030). **14 tanpa audio publik**: Ismail Annuri (1040), Omar Bn DiaaAldeen (21198), plus 12 placeholder (`1009`, `1034–1039`, `1041–1045`) — tidak ada halaman reciter dan tidak ada `audio_URL` koleksi (kemungkinan aplikasi/premium). Tidak ada tebakan URL CDN.
- Field metadata (dari `initialReciters` / halaman reciter): `id`, `name`, `name_other_languages`, `country_code`, `country_name`, `photo_url` (teks), `is_new`, `hls_done`. Halaman detail menambah `bio`, `letter`, `social_links`, dan `moshaf` + `surah_list` (nomor surah yang tersedia).
- Banyak id klasik bertepatan dengan id [MP3Quran](https://mp3quran.net/) (contoh: 123 Mishary Alafasy, 54 Sudais, 92 Yasser Al-Dosari, 51 Abdul Basit, 118 Al-Husary). Pemetaan tetap memeriksa kemiripan nama agar id baru tidak tertukar.
- URL halaman: `/{lang}/reciters/{slug}` misalnya `/en/reciters/yasser-al-dosari-sa`.
- Foto (tidak diunduh): `https://media.quranify.pro/images/reciters/{id}/photo.jpg` atau `white_avatar.jpg`.

Negara yang terlihat di indeks: AE, DZ, EG, GB, GH, IN, IQ, KW, KZ, MA, OM, RU-CE, SA, SD, SO, SY, TJ, US, UZ, YE, dan beberapa lainnya pada reciter koleksi.

## Surah (114)

Halaman indeks: `/{lang}/surah` dan `/{lang}/surah/{slug}`.

Field: `id` (1–114), `nameArabic`, `transliteration`, `translation` (Inggris pada `/en`), `revelationType` (`meccan` / `medinan`), `totalVerses`.

Sitemap surah: 912 URL = 114 × 8 bahasa.

## Rekaman reciter × surah

Sitemap `recordings-{lang}.xml` memuat halaman `/{lang}/reciters/{slug}/{surah-slug}`.

Kira-kira **7.365 halaman berbahasa Inggris** (angka sedikit berbeda antar locale, 7.362–7.368). Ini adalah ketersediaan rekaman di situs Quranify, **bukan** berkas yang diunduh alat ini. Padanan terbuka: audio per surah dari MP3Quran, atau per ayat dari Quran.com jika dibutuhkan.

## Koleksi surah / playlist (11)

Halaman: `/{lang}/collections/{slug}`.

| Slug | Judul (EN) | Jenis | Track (saat dicek) |
|------|------------|-------|--------------------|
| focus-work | Focus & Work | tematik | 8 |
| most-beautiful-recitations | Most Beautiful Recitations | tematik | 23 |
| sleep-mode | Sleep Mode | tematik | 4 |
| duaa-ruqia | Duaa & Ruqia | tematik | 9 |
| emotional-recitations | Emotional Recitations | tematik | 9 |
| muhammad-al-luhaidan | Muhammad Al-Luhaidan | special set | 16 |
| yasser-al-dosari | Yasser Al-Dosari | special set | 9 |
| abdul-rahman-mossad | Abdul Rahman Mossad | special set | 8 |
| umair-shamim | Umair Shamim | special set | 29 |
| mahdi-ash-shishani | Mahdi ash-Shishani | special set | 31 |
| ibrahim-ash-shishani | Ibrahim ash-Shishani | special set | 13 |

**159 track** total. Setiap track punya `title` (kadang rentang ayat seperti “Al-Baqarah 257-274”, “in salah version”, atau “Ayatul Kursi”), `surah_number`, dan reciter. URL audio Quranify **tidak disimpan untuk diunduh**.

Pemetaan:

- Track **surah penuh** + qari yang cocok di MP3Quran → dapat diunduh dari MP3Quran.
- Track **klip / rentang ayat / versi khusus** → *quranify only, view on quranify.pro* (padanan terbuka paling dekat hanya surah penuh, bukan klip yang sama).

## Koleksi reciter / pengelompokan (9)

Halaman: `/{lang}/reciters/collections/{slug}`.

| Slug | Judul | Jumlah qari (saat dicek) |
|------|-------|--------------------------|
| top-reciters | Top Reciters | 13 |
| new-reciters | New reciters | 1 |
| from-kz | From Kazakhstan | 3 |
| from-sa | From Saudi Arabia | 37 |
| from-eg | From Egypt | 14 |
| from-uz | From Uzbekistan | 4 |
| from-ru | From Russia | 3 |
| tajwid | Best for Tajwid | 7 |
| other | Other reciters | 22 |

“Your favourites” (`my-favourites`) muncul di beranda sebagai slot pengguna dan tidak punya keanggotaan publik tetap.

## Cerita nabi / Audio Stories (5)

Tidak ada di sitemap. Muncul di beranda (`audioStories`). Saat dicek:

1. Idris (A.S.)
2. Lut (A.S.)
3. Ayyub (A.S.)
4. Yunus (A.S.) — satu-satunya yang `is_free` / preview, dengan episode dan bahasa en/ar/ru
5. Salih (A.S.)

Audio, transkrip `.json.gz`, dan sampul adalah **konten proprietary Quranify**. Alat ini hanya menampilkan judul, deskripsi, dan tautan ke https://quranify.pro/en dengan status *quranify only*. Tidak ada padanan sumber terbuka yang setara.

## Teks, terjemahan, dan tafsir

UI web menyebutkan pembaca ayat, terjemahan, dan tafsir (`chooseTafsir`, sinkronisasi ayat). Isi tafsir Quranify tidak diambil (dan `/api/` tidak dipanggil).

Padanan terbuka yang dipakai alat ini:

- Teks Arab Uthmani + metadata surah: [Tanzil](https://tanzil.net/)
- Terjemahan Indonesia (Kemenag) dan Inggris (Saheeh International, plus opsi lain di Tanzil)
- Tilawah per ayat / timing (jika dipakai): [Quran.com API v4](https://api.quran.com/api/v4/)

## Laman lain (bukan “data inti” pemutar)

- Bantuan: 48 laman `/en/help/…` (plus kategori), termasuk unduhan resmi, fitur, dan Audio Stories.
- Blog: 11 tulisan bahasa Inggris (perbandingan aplikasi, rencana Ramadan, biografi qari, dll.).
- Laman statis: `/about`, `/premium`, `/for-reciters`, `/influencers`, `/download`, `/landing`.
- Fitur produk yang disebut di pusat bantuan tetapi bukan katalog yang bisa di-list secara lengkap dari halaman publik: sleep timer, background sounds, mode hafalan, statistik dengar, Premium/offline di aplikasi seluler. Tidak dicerminkan.

## Sitemap

Indeks: https://quranify.pro/sitemap.xml

- `pages.xml`, `reciters.xml`, `collections.xml`, `surahs.xml`, `help.xml`, `recitations.xml`
- `recordings-{ar,de,en,es,fr,id,ms,ru}.xml`

## Pemetaan ke sumber terbuka (ringkasan desain)

| Tipe Quranify | Padanan terbuka | Jika tidak ada |
|---------------|-----------------|----------------|
| Reciter | Reciter MP3Quran (nama, kadang id yang sama) | tautan ke halaman reciter Quranify |
| Rekaman surah penuh | `{server}NNN.mp3` MP3Quran | tautan rekaman di quranify.pro |
| Track koleksi (surah penuh) | surah MP3Quran qari terpetakan | tautan koleksi |
| Track klip / versi khusus | — | *quranify only, view on quranify.pro* |
| Cerita nabi | — | *quranify only, view on quranify.pro* |
| Teks / terjemahan / tafsir | Tanzil, Quran.com | — |
| Bahasa UI situs | 8 locale di atas (informasional) | — |

Snapshot katalog (tanpa URL audio Quranify) dibundel di `src/quranify_dl/data/quranify_catalog.json` agar TUI/CLI bisa menampilkan data secara luring.
