# quranify-rs

Versi **Rust** dari `quranify`: satu berkas biner `quranify` berisi TUI (ratatui) dan CLI untuk

- menjelajah katalog **Quranify** seperti di situs web (beranda, reciter, surah, koleksi, cerita nabi, grup),
- **mengalirkan** (streaming) tilawah Quranify untuk didengar pribadi — **tidak pernah diunduh/disimpan**,
- mendaftar & **mengunduh** audio tilawah dari sumber terbuka [MP3Quran](https://mp3quran.net/) (API v3),
- mengunduh **teks Al-Qur'an** (Tanzil: uthmani, simple, simple-clean) + terjemahan Indonesia & Inggris,
- memutar audio lokal/aliran lewat **mpv** (IPC JSON) dengan cadangan ffplay / mpg123 / vlc,
- menampilkan **teks Arab RTL** dengan benar di terminal (shaping + bidi, bungkus per kata, rata kanan).

> Alat ini **tidak berafiliasi** dengan Quranify (quranify.pro). Konten Quranify © Quranify / Media Content Labs, LLC — hanya untuk didengar pribadi lewat aliran, seperti pemutar web mereka.

![Beranda](docs/screenshots/home.png)

## Instalasi

### Biner siap pakai (GitHub Releases)

Unduh arsip untuk platform Anda dari halaman **[Releases](https://github.com/upiksaleh/quranify-rs/releases)**. Saat ini tersedia **[v0.1.0-rc.1](https://github.com/upiksaleh/quranify-rs/releases/tag/v0.1.0-rc.1)** (kandidat rilis / prerilis).

| Platform | Arsip |
| --- | --- |
| Linux x86_64 | `quranify-<versi>-x86_64-unknown-linux-gnu.tar.gz` |
| Linux aarch64 | `quranify-<versi>-aarch64-unknown-linux-gnu.tar.gz` |
| macOS Apple Silicon | `quranify-<versi>-aarch64-apple-darwin.tar.gz` |
| macOS Intel | `quranify-<versi>-x86_64-apple-darwin.tar.gz` |
| Windows x86_64 | `quranify-<versi>-x86_64-pc-windows-msvc.zip` |

```bash
# Linux / macOS: ekstrak lalu jalankan
tar -xzf quranify-v0.1.0-rc.1-x86_64-unknown-linux-gnu.tar.gz
./quranify-v0.1.0-rc.1-x86_64-unknown-linux-gnu/quranify
```

Setiap arsip berisi biner, `README.md`, `CHANGELOG.md`, dan lisensi.

### Dari Git

```bash
cargo install --git https://github.com/upiksaleh/quranify-rs              # main terbaru
cargo install --git https://github.com/upiksaleh/quranify-rs --tag v0.1.0-rc.1
```

### Build dari sumber

Butuh Rust stabil terbaru (`rustup update stable`).

```bash
git clone https://github.com/upiksaleh/quranify-rs
cd quranify-rs
cargo build --release
./target/release/quranify --help
```

### Persyaratan pemutar

- **mpv** (disarankan, wajib untuk aliran Quranify): kontrol jeda/maju/volume/posisi lewat IPC JSON.
  - Debian/Ubuntu: `sudo apt install mpv` · Fedora: `sudo dnf install mpv` · Arch: `sudo pacman -S mpv`
  - macOS: `brew install mpv` · Windows: `winget install mpv` atau `scoop install mpv`
- Cadangan untuk audio MP3Quran/lokal: `ffplay` (FFmpeg), `mpg123`, atau `vlc` (kontrol terbatas).

**Suara latar (mpv).** Tekan `B`, klik **Suara latar** di bilah pemutar lebar, atau cari **Suara latar** di palet perintah. Pilih Hujan, Sungai, Api unggun, atau berkas audio lokal. Preset dari rekaman asli tersedia offline dan dipilih satu per satu. Volume latar diatur terpisah, mulai dari 15% saat dipilih, dengan ←/→ atau tombol −/+. Pilihan awal **Mati**. Suara latar berulang saat tilawah berjalan, ikut jeda dan bisu, dan berhenti saat antrean selesai. Opsi `--ambient`, `--ambient-file`, dan `--ambient-volume` tersedia untuk `play` dan `play-quranify`.

Sumber preset suara latar:

| Preset | Rekaman | Lisensi |
| --- | --- | --- |
| Hujan | [rain ambience](https://freesound.org/people/alex36917/sounds/524605/) oleh alex36917, versi suntingan Porrumentzio dari [Blanket](https://github.com/rafaelmardojai/blanket/blob/master/SOUNDS_LICENSING.md) | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| Sungai | [stream2.wav](https://freesound.org/people/gluckose/sounds/333987/) oleh gluckose, dari [Blanket](https://github.com/rafaelmardojai/blanket/blob/master/SOUNDS_LICENSING.md) | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) |
| Api unggun | [Fireplace.wav](https://freesound.org/people/inchadney/sounds/132534/) oleh inchadney, dari [AmbientSounds](https://github.com/Muges/ambientsounds) | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) |

Ketiga rekaman dipotong, disambung dengan crossfade dua detik, diseimbangkan levelnya, dan dikodekan sebagai loop Opus stereo berdurasi 56 detik.

Aliran Quranify selalu memakai mpv dengan cache **di memori saja**: `--cache-on-disk=no`, `--stream-record=` kosong, tanpa simpan posisi.

## Pemakaian

```bash
quranify                       # buka TUI (sama dengan `quranify tui`)

# MP3Quran
quranify list-qari                     # semua reciter + moshaf
quranify list-qari alafasy --complete  # cari; hanya yang lengkap 114 surah
quranify list-qari sudais --json --lang ar

# Katalog Quranify (metadata, tanpa media)
quranify list-quranify                 # ringkasan
quranify list-quranify reciters --map  # + pemetaan ke MP3Quran (butuh jaringan)
quranify list-quranify collections
quranify list-quranify stories --json

# Unduh audio MP3Quran: <out>/audio/<reciter>_<moshaf>_<slug>/NNN.mp3 + meta.json
quranify download --reciter alafasy --reciter sudais --out ./quran-data
quranify download --reciter alafasy --surah 1,36,67-114 --workers 6
quranify download --reciter 123 --moshaf 123 --all-moshafs --min-free-gb 5
quranify download --collection focus-work --out ./quran-data   # hanya track yang terpetakan ke MP3Quran
quranify download --text --out ./quran-data

# Teks Tanzil → <out>/text/{ayahs,surahs,quran}.json + by-surah/NNN.json
quranify text --out ./quran-data
quranify text --translation id.indonesian --translation en.sahih

# Putar (lokal jika ada di --local, selain itu aliran MP3Quran)
quranify play --reciter alafasy --surah 1
quranify play --reciter sudais --surah 1,2-5 --local ./quran-data --repeat
quranify play --reciter alafasy --surah 108 --backend ffplay
quranify play --reciter alafasy --surah 36 --ambient rain --ambient-volume 15
quranify play --reciter alafasy --surah 36 --ambient-file ./hujan.ogg

# Aliran Quranify (pribadi)
quranify play-quranify --reciter yasser --surah 108
quranify play-quranify --collection sleep-mode
quranify play-quranify --story yunus          # cuplikan gratis
```

Unduhan bisa dilanjutkan: berkas ditulis ke `NNN.mp3.part`, diverifikasi dengan `Content-Length`, dicoba ulang, dan berhenti jika ruang disk di bawah `--min-free-gb`. Jalankan perintah yang sama untuk melanjutkan.

Kode keluar: `0` sukses, `1` gagal, `2` argumen salah, `3` konten perlu login/premium Quranify.

Opsi global: `--theme <nama|path>` (atau `QURANIFY_THEME`, lihat [Tema](#tema)), `--no-rtl-shaping`, `--arabic-script simple|simple-clean|uthmani`, `--no-harakat`, `--ayah-marker paren|ornament`, `--no-mouse` (atau `QURANIFY_MOUSE=0`), `--no-media-controls` (atau `QURANIFY_MEDIA_CONTROLS=0`), `--version`.

Pengaturan disimpan di `~/.config/quranify-dl/settings.json` (berbagi dengan versi Python); favorit & riwayat di `library.json` (metadata saja, tanpa URL/audio); cache di `~/.cache/quranify-dl/`.

## TUI

Desain **"Malam Madinah"** (hijau-emas di latar gelap) — plus lima tema lain, lihat [Tema](#tema). Enam bagian: **Beranda · Reciter · Surah · Koleksi · Pustaka · Setelan**, ditambah layar **Sedang diputar** (`n`, teks surah yang diputar dengan ayat aktif diikuti) dan layar **Baca** terpisah (`t`, hanya membaca teks), **laci antrean**, dan **palet perintah** `Ctrl+P`. Bilah pemutar selalu tampil di bawah. Diuji terutama di **Ghostty** dan **iTerm2**.

Tata letak **menyesuaikan ukuran terminal** (peristiwa `Resize` digambar ulang segera):

- **Minimum 40×12** — lebih kecil dari itu tampil pesan *Perbesar terminal*.
- **≥ 100 kolom**: tab bagian di baris atas, tampilan **daftar + detail** berdampingan (master–detail). **≥ 120 kolom**: antrean ikut tertempel di samping layar Sedang diputar.
- **< 100 kolom**: satu panel sekaligus (`Enter` buka detail, `Esc` kembali), navigasi bagian di bawah.
- **Tinggi** menentukan pemutar: kartu **6 baris** (tinggi ≥ 24), kartu ringkas **5 baris** (16–23), **1 baris** tanpa bingkai (< 16).
- Tabel menjatuhkan kolom prioritas rendah (Arti, Tempat, Arab, …); judul dipotong dengan `…` menurut lebar Unicode (termasuk Arab). Teks Arab dibungkus ulang saat ukuran berubah. Daerah klik tetikus mengikuti tata letak.
- Baris petunjuk di bawah berubah sesuai konteks; `?` membuka bantuan lengkap.

| Tombol (global) | Aksi |
| --- | --- |
| `1`–`6` / `F1`–`F6` | Beranda, Reciter, Surah, Koleksi, Pustaka, Setelan |
| `Tab` / `Shift+Tab` | pindah panel daftar ↔ detail (layar sempit: pindah bagian) |
| `Ctrl+P` (atau `Ctrl+K`) | palet: cari apa saja — `>` perintah, `@` reciter, `#` surah, `:` ayat (mis. `:36:12`) |
| `n` | layar **Sedang diputar** |
| `q` | **laci antrean** (buka/tutup) |
| `Spasi` | putar / jeda |
| `<` / `>` | trek sebelumnya / berikutnya |
| `←` / `→` (atau `,` / `.`) | mundur / maju 10 detik (`Shift`: 30 detik) |
| `+` / `-` | volume |
| `M` | bisu / suarakan |
| `V` | kecepatan putar **1.0× → 1.25× → 1.5× → 0.75×** (hanya backend `mpv`) |
| `B` | pilih suara latar dan atur volumenya (mpv) |
| `T` | timer tidur: **mati → 15 → 30 → 60 menit** (lalu pemutaran dijeda) |
| `r` | mode: **Beruntun → Ulang 1 → Mati** |
| `s` / `S` | acak antrean berikutnya / stop |
| `L` | bahasa antarmuka Indonesia ↔ English |
| `Ctrl+T` / `Ctrl+Shift+T` | tema berikutnya / sebelumnya (langsung disimpan) |
| `?` | bantuan pintasan |
| `Q`, `Ctrl+Q`, `Ctrl+C` | keluar |

**Daftar** (Reciter, Surah, Koleksi, Pustaka):

| Tombol | Aksi |
| --- | --- |
| `↑` `↓` / `j` `k`, `PgUp` `PgDn`, `Home` `End` | pilih |
| `Enter` | buka detail / putar baris |
| `p` / `P` | putar baris / putar semua |
| `x` | putar acak |
| `a` / `A` | tambah baris / semua ke antrean |
| `f` | favorit / hapus favorit |
| `m` | ganti riwayat (moshaf) di halaman reciter |
| `/` | filter daftar ini (`Esc` menghapus filter) |
| chip `Semua` `Grup` `Negara` `Riwayat` (`g` `o` `w`) | filter reciter |
| `t` | baca surah (teks Arab + terjemahan) di layar **Baca**, tanpa memutar |
| `Esc` / `Backspace` | kembali |

### Membaca vs mendengarkan surah

Dua hal dipisahkan: **membaca** teks surah dan **mendengarkan** tilawah.

- **Beranda** menampilkan dua kartu di atas: **Baca** (`t`) membuka teks surah yang dipilih (awalnya Al-Fatihah) di layar **Baca**, dan **Dengarkan** (`d`) membuka detail surah itu di bagian Surah untuk memilih qari. Kedua kartu bisa diklik. Di bawahnya ada kartu *Reciter teratas*, *Grup*, dan pintasan ke daftar Reciter/Surah.

![Beranda dengan kartu Baca dan Dengarkan](docs/screenshots/home.png)

- **Detail Surah** punya chip **Dengarkan** (aktif) dan **Baca t**. Pilih nama qari di daftar **Pilih qari**; panel **Qari pilihan** di samping menampilkan qari yang akan diputar beserta tombol **▶ Putar** dan **+ Antrean**, serta cuplikan ayat 1 dengan terjemahannya. Di layar sempit panel ini berada di atas daftar.
  - **▶ Putar** (`Enter` / `p`) — dengarkan surah dengan qari terpilih.
  - **+ Antrean** (`a`) — tambahkan ke antrean.
  - `P` — putar surah dengan semua qari.
  - **Baca** (`t` atau klik chip) — buka teks surah di layar **Baca**. Membaca tidak memulai, mengganti, atau menghentikan pemutaran; `Esc` kembali ke detail Surah.

![Pilihan qari dalam detail Surah](docs/screenshots/surah-listen.png)
![Detail Surah di layar sempit](docs/screenshots/narrow-surah-listen.png)

- **Layar Baca** memakai tampilan teks yang sama dengan Sedang diputar (chip `عربي` `ID` `EN`, `j`/`k` gulir, `[` `]` ayat, `{` `}` surah lain), tetapi tanpa chip `≈ Ikuti` dan tanpa sorotan ayat yang diputar — memilih ayat hanya mengubah posisi bacaan. `n` tetap membuka **Sedang diputar**, yang mengikuti trek aktif.

[Prototipe interaktif Al-Fatihah](docs/prototypes/surah.html)

Pintasan huruf lama `H R S C G T F` dan tab `F7`/`F8` dihapus — gunakan angka/`F1`–`F6`, chip filter, atau palet `Ctrl+P`.

**Koleksi** — sub-tab `[` `]`: Koleksi · Grup · Cerita Audio · MP3Quran · Katalog. Cerita berbayar menampilkan **"requires quranify login/premium"** — tidak ada upaya melewati login/paywall.
**MP3Quran**: `/` cari, `l` hanya yang lengkap, `Spasi` tandai, `Enter` pilih qari → daftar surah, `e` rentang (mis. `1,36,67-114`), `m` moshaf, `p` putar, `d` unduh (yang ditandai / terpilih), `t` baca. **Katalog**: `{` `}` ganti jenis.
**Pustaka** — sub-tab `[` `]`: Favorit & Riwayat · **Antrean** (`Enter` putar, `x`/`Delete` hapus, `K`/`J` geser naik/turun, `C` kosongkan berikutnya) · Unduhan (progres, `x` hentikan).
**Setelan**: `Enter` ubah (tersimpan otomatis) — bahasa, **tema** (pemilih dengan pratinjau), ikuti terang/gelap terminal, tetikus, mode teks Arab (RTL), naskah, harakat, penanda ayat, folder & paralel unduhan.

### Bilah pemutar

Saat antrean kosong, satu baris menampilkan **Belum ada yang diputar** dan tombol antrean. Saat ada trek, tampil kartu berbingkai bulat di bawah layar, dengan **judul status pendek** di garis bingkai atas, padding 2 kolom, dan semua detail **di dalam** kartu. Bingkai tidak memuat identitas atau waktu.

- **Judul bingkai** (aksen): `▶ Sedang diputar` · `❚❚ Dijeda` · `◌ Memuat` · `✕ Galat` · `Siap`; pada kartu sempit (< 52 kolom) `▶ Diputar` / `❚❚ Jeda`.
- **6 baris** (tinggi ≥ 24): (1) identitas `1 Al-Fatihah` + nama Arab di kiri, chip `Beruntun` `1.0×` `tidur` dan volume di kanan; (2) transport `⇄` `‹‹` `❚❚`/`▶` `››` `↻` **tepat di tengah kartu**; (3) progres penuh lebar (sub-sel) dengan waktu berlebar tetap (`0:21` … `−0:34`); (4) meta (arti · tempat · jumlah ayat · `≈ ayat 4/7` · reciter · riwayat), lencana `☁ aliran Quranify · tidak diunduh` (teks informasi, bukan tombol unduh) dan posisi antrean `≡ 1/5`.
- **Runtuh**: 100 kolom sama; 64 kolom tanpa chip, volume tanpa jalur, meta pendek, lencana `☁ aliran`; 40 kolom transport ringkas `‹‹` `❚❚` `››`, tanpa volume, lencana pendek + `≡ 1/5`. Bagian meta berprioritas rendah dijatuhkan utuh, tidak dipotong di tengah.
- **5 baris** (tinggi 16–23): identitas + lencana pendek + antrean; transport di tengah (volume/chip di kanan bila longgar); progres. **1 baris** (< 16): judul, transport ringkas, antrean.
- **Keadaan**: memutar, jeda (judul bingkai `❚❚ Dijeda`, `▶` menonjol), memuat aliran (bilah tak tentu + `◌ memuat aliran…`), siap (trek telah dimuat), galat (bingkai merah, penyebab, pil `coba lagi`), bisu (`⨯ bisu`).
- Chip `1.0×` hanya tampil bila backend `mpv` (kecepatan tidak didukung pemutar cadangan).

Warna bilah lewat token tema semantik yang sama dengan seluruh UI (`bar.*`), jadi mengikuti [tema](#tema) aktif, termasuk tema kustom dan cadangan 256/16 warna / `NO_COLOR`.

![Bilah pemutar 140 kolom](docs/screenshots/player-bar-140.png)
![Bilah pemutar 64 kolom](docs/screenshots/player-bar-64.png)
![Bilah pemutar 100 kolom](docs/screenshots/player-bar-100.png)
![Bilah pemutar 40 kolom](docs/screenshots/player-bar-40.png)
![Kartu ringkas 5 baris](docs/screenshots/player-bar-compact.png)
![Keadaan bilah pemutar](docs/screenshots/player-bar-states.png)

**Sedang diputar** (bacaan): ayat aktif disorot emas dan diikuti otomatis. Posisinya **perkiraan** (`≈`, dari panjang teks tiap ayat — audio tidak punya penanda waktu ayat). `j` `k` / `PgUp` `PgDn` gulir, `[` `]` ayat sebelumnya/berikutnya (meloncat ke perkiraan waktu jika surah itu sedang diputar), `{` `}` surah lain (teks), `t` tampilan Arab · ID · EN, `f` ikuti ayat, `Esc` kembali.

![Sedang diputar](docs/screenshots/now-playing.png)

### Tetikus

Tangkapan tetikus aktif secara bawaan. Yang bisa diklik:

| Klik | Aksi |
| --- | --- |
| Tab bagian (atas/bawah) atau logo `☾ quranify` | pindah bagian / Beranda |
| Kotak `/ Cari reciter, surah, ayat…` | buka palet |
| Chip `ID`/`EN` | ganti bahasa |
| Baris daftar/tabel/kartu | pilih; klik lagi (atau klik ganda) membuka/memutar |
| Chip filter, sub-tab, chip riwayat | ganti filter / sub-tab / moshaf |
| Tombol `▶ Putar semua` `⇄ Acak` `+ Antrean` `☆ Favorit` `‹ Kembali` `Lihat semua ›` | sesuai label |
| Pemutar `⇄` `‹‹` `▶`/`❚❚` `››` `↻`, `≡` antrean | acak, sebelumnya, putar/jeda, berikutnya, mode ulang, laci antrean |
| Volume: `−`, jalur, angka/`bisu` (`⨯`) | turunkan, set tingkat, bisu/suarakan |
| Chip `Beruntun` / `1.0×` / `tidur` | mode ulang, kecepatan, timer tidur |
| Pil `coba lagi` (saat galat) | deteksi ulang pemutar lalu putar lagi |
| Judul status di bingkai atau identitas trek di pemutar | buka Sedang diputar |
| Bilah progres | klik atau seret untuk loncat (seek) |
| Antrean `↑` `↓` `✕`, chip mode | geser / hapus trek, Beruntun · Ulang 1 · Mati |
| Ayat di layar bacaan | pilih / loncat ke ayat |
| Roda gulir | gulir tampilan daftar di bawah penunjuk — termasuk halaman Beranda (3 baris per takik); seleksi tidak ikut berpindah — tombol panah membawa tampilan kembali ke seleksi. Posisi gulir diingat per daftar. Di atas bilah pemutar: tidak ada efek |
| Di luar laci/palet | menutupnya |

Di kebanyakan terminal, **Shift+seret** tetap menyeleksi teks. Untuk menyeleksi tanpa Shift, matikan tangkapan tetikus:

```bash
quranify --no-mouse
QURANIFY_MOUSE=0 quranify
```

Atau matikan **Tetikus** di Setelan (disimpan di `settings.json`).

### Tombol media & kontrol media OS

Quranify bisa dikendalikan dari luar terminal — tombol media papan ketik, Pusat Kontrol/Now Playing macOS, AirPods (ketuk/tekan), widget media desktop Linux, dan panel media Windows.

**Rancangan singkat**

| Lapisan | Cara kerja | Platform |
|---|---|---|
| Kontrol media OS (utama) | crate [`souvlaki`](https://crates.io/crates/souvlaki): mendaftarkan Quranify sebagai pemutar dan menerbitkan *now playing* | macOS `MPNowPlayingInfoCenter` + `MPRemoteCommandCenter`; Linux **MPRIS** (D-Bus, zbus murni Rust — tanpa libdbus); Windows **SMTC** |
| Tombol media terminal (cadangan) | protokol papan ketik kitty (`DISAMBIGUATE_ESCAPE_CODES`) bila terminal mendukung → `KeyCode::Media(..)` | Ghostty, kitty, WezTerm, foot, … |

- **Perintah** yang diterima: putar, jeda, putar/jeda, berikutnya, sebelumnya, stop, maju/mundur (±10 dtk atau jumlah dari OS), atur posisi, dan volume (MPRIS; tombol volume terminal ±5, bisu).
- **Metadata** yang diterbitkan: judul `nomor · nama Latin · nama Arab`, artis = qari, album = riwayat/mushaf (atau asal aliran), durasi, posisi, dan keadaan putar. Diperbarui saat trek/keadaan berubah, saat loncat (selisih > 2 dtk), dan tiap 10 dtk selama memutar. **Tanpa URL media atau sampul** — aturan aliran-saja tetap berlaku.
- **macOS dari terminal**: perintah dari Pusat Kontrol dikirim lewat antrean utama, jadi Quranify membuat `NSApplication` (kebijakan *Accessory*: tanpa ikon Dock, tidak merebut fokus) dan memompa run loop utas utama di setiap putaran TUI. mpv dijalankan dengan `--input-media-keys=no` agar tidak berebut.
- **Windows**: SMTC butuh HWND → dibuat jendela tersembunyi (tidak pernah ditampilkan) dan pesan-pesannya dipompa di loop TUI.
- **Gagal dengan lunak**: tanpa D-Bus sesi (SSH, kontainer), HWND gagal, dsb. → status *tidak tersedia*, TUI tetap jalan. Bendera protokol kitty selalu dilepas saat keluar maupun panik.

**Mematikan**

```bash
quranify --no-media-controls          # sekali jalan
QURANIFY_MEDIA_CONTROLS=0 quranify    # lewat lingkungan
QURANIFY_KEYBOARD_PROTOCOL=0 quranify # jangan aktifkan protokol papan ketik kitty
```

Atau matikan **Kontrol media OS** di Setelan (disimpan di `settings.json`). Setelan dan layar bantuan (`?`) menampilkan statusnya: `aktif · Now Playing/MPRIS/SMTC`, `mati`, atau `tidak tersedia (alasan)`, serta apakah tombol media terminal aktif.

> Di macOS, tombol media fisik ditangkap sistem (bukan terminal), jadi jalurnya lewat Now Playing; protokol kitty terutama berguna di Linux/terminal yang meneruskan tombol media.

### Tema

Enam tema bawaan (urutan `Ctrl+T`):

| id | Nama | Jenis | Ciri |
| --- | --- | --- | --- |
| `malam-madinah` | Malam Madinah *(bawaan)* | ☾ gelap | hijau tua, aksen zamrud & emas |
| `fajar` | Fajar | ☀ terang | kertas putih hangat, tinta hijau tua |
| `arang` | Arang | ☾ gelap | grafit netral, aksen teal redup |
| `mushaf` | Mushaf | ☀ terang | kertas sepia, tinta cokelat, hijau & merah iluminasi |
| `kontras` | Kontras Tinggi | ☾ gelap | hitam pekat, teks putih — semua teks ≥ 7:1 |
| `laut-malam` | Laut Malam | ☾ gelap | biru malam tenang, biru langit & pasir |

![Enam tema](docs/screenshots/themes-contact-sheet.png)

Cara memilih:

- **`Ctrl+T`** — tema berikutnya, langsung disimpan ke `settings.json` (`Ctrl+Shift+T` mundur). Ditangkap sebelum `t` biasa, jadi `t` (baca surah / ganti tampilan teks) tidak berubah.
- **Setelan › Tema** (`Enter`) — pemilih dengan **pratinjau langsung**: `↑`/`↓` mencoba, `Enter` menyimpan, `Esc` membatalkan (kembali ke tema semula). Panel kanan menampilkan kontras teks terhadap latar dan peringatan berkas kustom.
- **Palet** `Ctrl+P` → `>tema` (pemilih, berikutnya, sebelumnya, muat ulang berkas kustom) atau `>tema fajar` untuk langsung memakai satu tema.
- **`--theme <nama|path>`** atau **`QURANIFY_THEME=<nama|path>`** — untuk satu sesi (nama, id, atau path berkas `.toml`).
- `quranify themes` — daftar tema (`*` = aktif) beserta peringatan; `quranify themes <nama>` — rincian token.

**Prioritas:** `--theme` > `QURANIFY_THEME` > `settings.json` > `malam-madinah`. Tema yang tidak ditemukan tidak pernah menggagalkan start: dipakai Malam Madinah dengan pemberitahuan.

**Ikuti terang/gelap terminal** (Setelan, **bawaan mati**): saat start — hanya bila tidak ada `--theme`/`QURANIFY_THEME` — Quranify menanyakan warna latar terminal (OSC 11, ±200 ms; cadangan `COLORFGBG`) lalu memakai `theme_light` (bawaan `fajar`) atau `theme_dark` (bawaan `malam-madinah`) dari `settings.json`. Memilih tema secara manual mematikan opsi ini.

#### Tema kustom (TOML)

Taruh berkas `.toml` di folder `themes/` di samping `settings.json` (Linux `~/.config/quranify-dl/themes/`, macOS `~/Library/Application Support/quranify-dl/themes/`, Windows `%APPDATA%\quranify-dl\themes\`). Id = nama berkas. Tema kustom muncul setelah tema bawaan di `Ctrl+T`, pemilih, dan palet; `>tema muat ulang` membaca ulang tanpa restart.

```toml
# ~/.config/quranify-dl/themes/subuh-ungu.toml
[meta]
name = "Subuh Ungu"            # nama tampilan (bawaan: nama berkas)
extends = "laut-malam"         # tema dasar (bawaan: malam-madinah); boleh tema kustom lain
kind = "dark"                  # dark | light (bawaan: dari tema dasar)

[colors]                       # hanya token yang ditimpa; sisanya dari tema dasar
"bg.app"   = "#120f1c"
"bg.card"  = "#1b1630"
accent     = "#b48cf0"
"accent.on" = "#140c22"
gold       = "#f0c987"
"sel.bg"   = { rgb = "#2e2450", ansi256 = 54 }   # bentuk lengkap: indeks 256 dipaksa
"text.dim" = { rgb = "#8a80a6", ansi16 = "dark-gray" }

[colors.bar]                   # tabel bersarang = awalan "bar."
border = "#7d6fa8"
"progress.track" = "#3a3158"

[hue]                          # opsional: warna monogram
list = ["accent", "gold", "info", "#e88fb0", "warn"]   # token atau hex
```

- **Token**: `bg.app` `bg.panel` `bg.card` `bg.chip` `sel.bg` `sel.fg` `border` `border.focus` `text` `text.secondary` `text.dim` `accent` `accent.soft` `accent.on` `gold` `gold.soft` `info` `warn` `danger` `danger.on` `prem` `quran.arabic` `quran.active.bg` dan bilah pemutar `bar.bg` `bar.border` `bar.shadow` `bar.pill.bg` `bar.pill.fg` `bar.pill.hover` `bar.pill.pressed` `bar.progress.fill` `bar.progress.track` `bar.badge.stream.fg` `bar.badge.stream.bg` `bar.badge.queue.fg` `bar.badge.queue.bg`. Semua UI — termasuk bilah pemutar — membaca token yang sama.
- **Nilai**: `"#rrggbb"`, `"#rgb"`, nama token lain (alias), atau `{ rgb, ansi256, ansi16 }`. Tanpa `ansi256` → indeks xterm terdekat; tanpa `ansi16` → dari tema dasar.
- **Turunan** dihitung setelah penimpaan: mengganti `accent` ikut mengganti `border.focus`, `bar.progress.fill`, dan warna monogram pertama, kecuali ditulis sendiri.
- **`extends`** rekursif (maks. 4 tingkat). Id yang sama dengan tema bawaan menjadi `<id>-kustom`, kecuali `[meta] override = true`.
- **Validasi** — tidak pernah gagal start: warna tidak valid → nilai tema dasar + peringatan; token/kunci tak dikenal → diabaikan + peringatan; `extends` tak dikenal/berputar → Malam Madinah; TOML rusak → tema ditandai `⚠`, memakai Malam Madinah; berkas tidak ada → Malam Madinah. Kontras teks < 4.5:1 diberi peringatan. Peringatan tampil di pemilih, di toast saat start, dan di `quranify themes`.

### Warna & ikon

Profil warna dideteksi otomatis: **true color** (Ghostty, iTerm2, WezTerm, Kitty, Windows Terminal, `COLORTERM=truecolor`), **256 warna** (`TERM=*256color`), **16 warna** (tanpa latar, pilihan memakai video terbalik), dan **monokrom** bila `NO_COLOR` diset.

- `QURANIFY_COLORS=truecolor|256|16|mono` — paksa profil.
- Setiap tema punya padanan 256 dan 16 warna. Di **16 warna** latar milik terminal dan teks memakai warna bawaan terminal (`Reset`), jadi tema terang/gelap tetap terbaca di terminal terang maupun gelap. `NO_COLOR` mengabaikan tema.
- `QURANIFY_ICONS=ascii` — ikon ASCII (`>` `||` `<<` …) untuk font tanpa simbol Unicode.

![Palet perintah](docs/screenshots/palette.png)

Layar sempit (64 kolom):

![Reciter 64 kolom](docs/screenshots/narrow-reciter.png)
![Sedang diputar 64 kolom](docs/screenshots/narrow-now-playing.png)

## Aliran Quranify — batasan

- Hanya **aliran** seperti pemutar web (server moshaf + `surah_id.mp3`, `audio_URL` koleksi, `free_audio_url` cerita). Tidak ada unduhan, rekaman, atau cache media ke disk.
- Semua jalur unduhan **menolak** host media Quranify.
- Tidak memanggil `quranify.pro/api/`. Metadata berasal dari snapshot katalog yang dibundel (`data/quranify_catalog.json`) dan, bila perlu, dari HTML publik secara malas (dibatasi laju, di-cache 24 jam di `~/.cache/quranify-dl/quranify-meta`).
- Konten yang butuh login/premium hanya menampilkan pesan, tanpa bypass.

## Tampilan Arab (RTL)

Kebanyakan terminal tidak melakukan bidi/shaping, jadi huruf Arab tampak terbalik dan terpisah. quranify mereshape (bentuk presentasi Arab, ligatur lam-alif) dan menyusun ulang tiap baris (Unicode bidi), lalu rata kanan. Ayat panjang dibungkus per kata pada teks logis **sebelum** bidi, menurut lebar sel setelah shaping.

| Mode (`--arabic-script` / `QURANIFY_ARABIC_SCRIPT`) | Isi |
| --- | --- |
| `simple` (bawaan) | Tanzil simple dengan harakat, tanpa tanda mushaf (U+06D6–U+06ED dibuang, alif wasla → alif) |
| `simple-clean` | tanpa harakat |
| `uthmani` | naskah Uthmani lengkap (butuh font mushaf) |

- `--no-harakat` / `QURANIFY_HARAKAT=0` — sembunyikan harakat.
- `--ayah-marker ornament` / `QURANIFY_AYAH_MARKER=ornament` — penanda ﴿١﴾ (bawaan `(١)`).
- **Mode RTL** (Setelan › *Teks Arab (RTL)*, `rtl_mode` di `settings.json`, atau `QURANIFY_RTL`):
  - **Bentuk** (bawaan, `QURANIFY_RTL=1`) — quranify selalu mereshape + menyusun bidi sendiri. Cocok untuk Ghostty dan iTerm2: di layar alternatif TUI keduanya tidak menyusun bidi sendiri.
  - **Otomatis** (`QURANIFY_RTL=auto`) — deteksi terminal: Ghostty/iTerm2/umum → dibentuk; Konsole/mlterm → bidi terminal. Paksa hasil deteksi dengan `QURANIFY_TERM_BIDI=1` (terminal punya bidi asli) atau `QURANIFY_TERM_BIDI=0`. Setelan menampilkan hasil deteksinya.
  - **Mati** (`--no-rtl-shaping` / `QURANIFY_RTL=0`) — untuk terminal dengan bidi asli (mlterm, Konsole dengan bidi, sebagian VTE).
- Teks berukuran ganda Kitty (OSC 66) belum dipakai (eksperimental, tidak aktif).

Font yang disarankan: Noto Naskh Arabic / Noto Sans Arabic / Amiri / Scheherazade New sebagai fallback font mono (Kitty, WezTerm, iTerm2, Windows Terminal).

## Pengembangan

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run --example screenshot -- /tmp/quranify-rs   # PNG dari TestBackend
```

**Rilis** (`.github/workflows/release.yml`): mendorong tag `v*` membangun 5 target (Linux x86_64/aarch64, macOS arm64/x86_64, Windows x86_64) lalu menerbitkan GitHub Release; tag dengan `-rc`, `-beta`, atau `-alpha` diterbitkan sebagai prerilis. *Actions › Release › Run workflow* (`workflow_dispatch`) = uji kering: semua target dibangun dan dikemas sebagai artifact, tanpa rilis. Lihat [CHANGELOG.md](CHANGELOG.md).

Struktur: `src/cli.rs` (clap), `src/tui/` (ratatui), `src/player/` (mpv IPC, cadangan, playlist, sumber), `src/mp3quran.rs`, `src/download.rs`, `src/tanzil.rs`, `src/textcache.rs`, `src/rtl.rs`, `src/quranify.rs` + `src/qf_pages.rs` (katalog Quranify), `src/mapping.rs` (pemetaan Quranify → MP3Quran).

## Atribusi

- **Kode:** lisensi [MIT](LICENSE).
- **Teks Arab:** [Tanzil Project](https://tanzil.net) — salinan verbatim, teks tidak diubah; pemberitahuan hak cipta disimpan di `text/sources/`.
- **Terjemahan (via Tanzil):** Kementerian Agama RI (id), Saheeh International (en).
- **Audio unduhan:** [MP3Quran](https://mp3quran.net/) API v3 — hormati ketentuan mereka jika menyebarkan audio.
- **Quran.com / Quran Foundation:** referensi metadata surah.
- **Quranify:** konten © Quranify / Media Content Labs, LLC. Hanya metadata publik dan aliran untuk didengar pribadi; bukan bagian dari lisensi MIT alat ini.
