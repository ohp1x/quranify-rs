# Catatan perubahan

Format mengikuti [Keep a Changelog](https://keepachangelog.com/id-ID/1.1.0/); versi mengikuti [SemVer](https://semver.org/lang/id/).

## [0.1.0] — belum dirilis

Rilis final belum terbit. Kandidat rilis pertama: **[v0.1.0-rc.1](https://github.com/upiksaleh/quranify-rs/releases/tag/v0.1.0-rc.1)** (2026-12-09, prerilis).

## [0.1.0-rc.1] — 2026-12-09

Kandidat rilis (prerilis) dari 0.1.0.

### Ditambahkan

- **Membaca vs mendengarkan surah dipisahkan**: kartu **Baca** (`t`) dan **Dengarkan** (`d`) di Beranda; di detail Surah chip *Dengarkan* / *Baca*, daftar *Pilih qari*, dan panel **Qari pilihan** dengan **▶ Putar** dan **+ Antrean**. Layar **Baca** terpisah dari **Sedang diputar**: membaca teks tidak memulai atau mengubah pemutaran, tanpa sorotan/ikuti ayat yang diputar.
- **Suara latar** (mpv): tekan `B`, klik chip *Suara latar* di bilah pemutar, atau lewat palet. Preset offline Hujan, Sungai, Api unggun, atau berkas audio lokal; volume terpisah (awal 15%). Ikut jeda dan bisu, berhenti saat antrean selesai. CLI: `--ambient rain|river|campfire`, `--ambient-file`, `--ambient-volume` untuk `play` dan `play-quranify`.
- Alur rilis GitHub Actions untuk 5 target (Linux x86_64/aarch64, macOS arm64/x86_64, Windows x86_64); tag `-rc`/`-beta`/`-alpha` diterbitkan sebagai prerilis; uji kering lewat `workflow_dispatch`.

### Diubah

- Tata letak Beranda dan detail Surah dirapikan; bilah pemutar menampilkan satu baris **Belum ada yang diputar** saat antrean kosong.

### Fitur utama (sejak awal pengembangan 0.1.0)

- **TUI** (ratatui) dengan 6 bagian — Beranda · Reciter · Surah · Koleksi · Pustaka · Setelan — plus layar **Sedang diputar** (teks Arab + terjemahan, ayat aktif diikuti) dan layar **Baca** (teks saja), **laci antrean**, dan **palet perintah** `Ctrl+P` (`>` perintah, `@` reciter, `#` surah, `:` ayat). Tata letak menyesuaikan ukuran terminal (minimum 40×12).
- **Tema**: 6 tema bawaan — Malam Madinah (bawaan), Fajar, Arang, Mushaf, Kontras Tinggi, Laut Malam. `Ctrl+T` berganti dan menyimpan, pemilih Setelan › Tema dengan pratinjau langsung, `--theme` / `QURANIFY_THEME`, opsi ikuti terang/gelap terminal, tema kustom TOML dengan `extends`. Cadangan 256/16 warna, `NO_COLOR`, dan ikon ASCII.
- **Bilah pemutar**: kartu kontrol dengan transport, progres yang bisa diklik/diseret, volume & bisu, chip mode ulang, kecepatan (mpv), timer tidur, lencana sumber, dan posisi antrean; runtuh rapi dari 140 hingga 40 kolom.
- **Kontrol media OS**: Now Playing/Pusat Kontrol macOS (termasuk AirPods), MPRIS di Linux (zbus, tanpa libdbus), SMTC di Windows; tombol media terminal lewat protokol papan ketik kitty. Bisa dimatikan (`--no-media-controls`).
- **Aliran Quranify** untuk didengar pribadi (reciter, koleksi, cuplikan cerita gratis) — hanya aliran, tidak pernah diunduh atau di-cache; tanpa `quranify.pro/api/`; konten login/premium hanya menampilkan pesan.
- **MP3Quran**: daftar reciter & moshaf, **aliran** langsung, dan **unduhan** yang bisa dilanjutkan (`.part`, verifikasi ukuran, coba ulang, batas ruang disk bebas, unduhan paralel).
- **Pemutaran lokal**: berkas unduhan diputar dari disk (`--local`), lewat mpv (IPC JSON) dengan cadangan ffplay / mpg123 / vlc.
- **Teks Al-Qur'an Tanzil** (simple, simple-clean, uthmani) + terjemahan Indonesia (Kemenag) dan Inggris (Saheeh International); tampilan Arab RTL dengan shaping + bidi, harakat opsional, penanda ayat `(١)` / `﴿١﴾`.
- **Tetikus**: klik tab, baris, kartu, chip, tombol pemutar, progres (seek), volume, dan antrean; roda menggulir daftar di bawah penunjuk (seleksi tetap, posisi diingat per daftar). `--no-mouse` untuk seleksi teks terminal biasa.

[0.1.0]: https://github.com/upiksaleh/quranify-rs/releases/latest
[0.1.0-rc.1]: https://github.com/upiksaleh/quranify-rs/releases/tag/v0.1.0-rc.1
