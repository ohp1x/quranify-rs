# Catatan perubahan

Format mengikuti [Keep a Changelog](https://keepachangelog.com/id-ID/1.1.0/); versi mengikuti [SemVer](https://semver.org/lang/id/).

## [0.1.0] — belum dirilis

Rilis pertama versi Rust: satu berkas biner `quranify` (TUI + CLI) untuk Linux (x86_64, aarch64), macOS (Apple Silicon, Intel), dan Windows (x86_64).

### Fitur utama

- **TUI** (ratatui) dengan 6 bagian — Beranda · Reciter · Surah · Koleksi · Pustaka · Setelan — plus layar **Sedang diputar** (teks Arab + terjemahan, ayat aktif diikuti), **laci antrean**, dan **palet perintah** `Ctrl+P` (`>` perintah, `@` reciter, `#` surah, `:` ayat). Tata letak menyesuaikan ukuran terminal (minimum 40×12).
- **Tema**: 6 tema bawaan — Malam Madinah (bawaan), Fajar, Arang, Mushaf, Kontras Tinggi, Laut Malam. `Ctrl+T` berganti dan menyimpan, pemilih Setelan › Tema dengan pratinjau langsung, `--theme` / `QURANIFY_THEME`, opsi ikuti terang/gelap terminal, tema kustom TOML dengan `extends`. Cadangan 256/16 warna, `NO_COLOR`, dan ikon ASCII.
- **Bilah pemutar**: kartu kontrol dengan transport, progres yang bisa diklik/diseret, volume & bisu, chip mode ulang, kecepatan (mpv), timer tidur, lencana sumber, dan posisi antrean; runtuh rapi dari 140 hingga 40 kolom.
- **Kontrol media OS**: Now Playing/Pusat Kontrol macOS (termasuk AirPods), MPRIS di Linux (zbus, tanpa libdbus), SMTC di Windows; tombol media terminal lewat protokol papan ketik kitty. Bisa dimatikan (`--no-media-controls`).
- **Aliran Quranify** untuk didengar pribadi (reciter, koleksi, cuplikan cerita gratis) — hanya aliran, tidak pernah diunduh atau di-cache; tanpa `quranify.pro/api/`; konten login/premium hanya menampilkan pesan.
- **MP3Quran**: daftar reciter & moshaf, **aliran** langsung, dan **unduhan** yang bisa dilanjutkan (`.part`, verifikasi ukuran, coba ulang, batas ruang disk bebas, unduhan paralel).
- **Pemutaran lokal**: berkas unduhan diputar dari disk (`--local`), lewat mpv (IPC JSON) dengan cadangan ffplay / mpg123 / vlc.
- **Teks Al-Qur'an Tanzil** (simple, simple-clean, uthmani) + terjemahan Indonesia (Kemenag) dan Inggris (Saheeh International); tampilan Arab RTL dengan shaping + bidi, harakat opsional, penanda ayat `(١)` / `﴿١﴾`.
- **Tetikus**: klik tab, baris, kartu, chip, tombol pemutar, progres (seek), volume, dan antrean; roda menggulir daftar di bawah penunjuk (seleksi tetap, posisi diingat per daftar). `--no-mouse` untuk seleksi teks terminal biasa.

[0.1.0]: https://github.com/ohp1x/quranify-rs/releases/tag/v0.1.0
