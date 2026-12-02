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

### Dari Git (repo privat → butuh akses)

Repo ini privat, jadi `cargo` perlu kredensial GitHub (mis. `gh auth login` + `gh auth setup-git`, atau SSH):

```bash
cargo install --git https://github.com/ohp1x/quranify-rs
# atau lewat SSH
cargo install --git ssh://git@github.com/ohp1x/quranify-rs.git
```

Jika memakai HTTPS dengan helper kredensial git, aktifkan `CARGO_NET_GIT_FETCH_WITH_CLI=true`.

### Build dari sumber

Butuh Rust stabil terbaru (`rustup update stable`).

```bash
git clone https://github.com/ohp1x/quranify-rs
cd quranify-rs
cargo build --release
./target/release/quranify --help
```

Biner rilis (Linux x86_64/aarch64, macOS arm64/x86_64, Windows x86_64) dibuat otomatis saat tag `v*` di-push (lihat *Releases*).

### Persyaratan pemutar

- **mpv** (disarankan, wajib untuk aliran Quranify): kontrol jeda/maju/volume/posisi lewat IPC JSON.
  - Debian/Ubuntu: `sudo apt install mpv` · Fedora: `sudo dnf install mpv` · Arch: `sudo pacman -S mpv`
  - macOS: `brew install mpv` · Windows: `winget install mpv` atau `scoop install mpv`
- Cadangan untuk audio MP3Quran/lokal: `ffplay` (FFmpeg), `mpg123`, atau `vlc` (kontrol terbatas).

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

# Aliran Quranify (pribadi)
quranify play-quranify --reciter yasser --surah 108
quranify play-quranify --collection sleep-mode
quranify play-quranify --story yunus          # cuplikan gratis
```

Unduhan bisa dilanjutkan: berkas ditulis ke `NNN.mp3.part`, diverifikasi dengan `Content-Length`, dicoba ulang, dan berhenti jika ruang disk di bawah `--min-free-gb`. Jalankan perintah yang sama untuk melanjutkan.

Kode keluar: `0` sukses, `1` gagal, `2` argumen salah, `3` konten perlu login/premium Quranify.

Opsi global: `--no-rtl-shaping`, `--arabic-script simple|simple-clean|uthmani`, `--no-harakat`, `--ayah-marker paren|ornament`, `--no-mouse` (atau `QURANIFY_MOUSE=0`), `--version`.

Pengaturan disimpan di `~/.config/quranify-dl/settings.json` (berbagi dengan versi Python); favorit & riwayat di `library.json` (metadata saja, tanpa URL/audio); cache di `~/.cache/quranify-dl/`.

## TUI

Tab: **F1 Quranify · F2 Qari · F3 Surah · F4 Pemutar · F5 Katalog · F6 Teks · F7 Antrian · F8 Pengaturan** (juga `Tab`/`Shift+Tab`). Mini-player selalu tampil di bawah. Tata letak **menyesuaikan lebar/tinggi terminal** (peristiwa `Resize` digambar ulang segera).

- **Minimum 40×12**: lebih kecil dari itu, tampil pesan *Perbesar terminal* (bukan UI yang patah).
- **Tab**: label penuh → nama singkat → `F1`…`F8` → jendela bergulir (`‹` `›`) jika masih sempit.
- **Mini-player**: lebar (~120 kolom, tinggi cukup) satu baris (tombol, judul, progres, waktu); sedang dua baris; sempit ikon saja, judul dipotong dengan `…` (lebar Unicode, termasuk Arab). Bilah progres mengisi sisa lebar; label waktu disembunyikan jika tidak muat.
- **Status + petunjuk tombol**: dipotong/disusun ulang menurut prioritas (`? bantuan` pada lebar sangat sempit), tidak patah di tengah kata. `?` menampilkan bantuan lengkap di status.
- **Panel**: di bawah ~100 kolom, tampilan dua kolom (antrean + teks, daftar + detail) ditumpuk vertikal, atau panel sekunder disembunyikan jika tingginya kurang. Tabel menjatuhkan kolom prioritas rendah (Arti, Tempat, Ayat, …). Teks Arab dibungkus ulang saat ukuran berubah. Daerah klik tetikus mengikuti tata letak baru.

| Tombol (global) | Aksi |
| --- | --- |
| `Spasi` | jeda / lanjut |
| `n` / `b` | surah berikutnya / sebelumnya |
| `←` / `→` | mundur / maju 10 detik |
| `+` / `-` | volume |
| `s` | stop |
| `r` | ulangi surah |
| `c` | beruntun (lanjut otomatis) |
| `?` | bantuan pintasan (di status) |
| `q`, `Ctrl+C` | keluar |

**Quranify** (seperti situs web):

| Tombol | Aksi |
| --- | --- |
| `Enter` | buka / putar baris |
| `p` | putar baris · `a` putar semua · `x` acak |
| `f` | favorit / hapus favorit |
| `m` | ganti moshaf (riwayat) di halaman reciter |
| `/` | cari (nama, negara, surah…) |
| `Esc` / `Backspace` | kembali |
| `H` `R` `S` `C` `G` `T` `F` | Beranda, Reciter, Surah, Koleksi, Grup, Cerita, Favorit |
| `g` / `o` / `w` | filter grup / negara / riwayat |
| `L` | bahasa antarmuka Indonesia ↔ English |

Halaman reciter menampilkan riwayat dan daftar surah (Latin, Arab, arti Indonesia, jumlah ayat, Makkiyah/Madaniyah). Halaman surah menampilkan semua reciter yang punya surah itu. Cerita berbayar menampilkan **"requires quranify login/premium"** — tidak ada upaya melewati login/paywall.

**Qari** (MP3Quran): `/` cari, `Spasi` tandai, `l` hanya lengkap, `Enter` pilih → tab Surah, `d` unduh yang ditandai.
**Surah**: `Enter`/`p` putar, `Spasi` tandai, `e` rentang (mis. `1,36,67-114`), `m` moshaf, `d` unduh, `t` buka teks.
**Pemutar**: antrean + teks Arab surah yang diputar beserta terjemahan. **Katalog**: `[` `]` ganti tipe. **Teks**: `[` `]` surah, `↑↓` gulir. **Antrian**: progres unduhan, `x` hentikan. **Pengaturan**: `Enter` ubah (tersimpan otomatis), termasuk opsi tetikus.

### Tetikus

Tangkapan tetikus aktif secara bawaan (bisa dimatikan, lihat di bawah). Yang bisa diklik:

| Klik | Aksi |
| --- | --- |
| Tab (F1–F8) atau logo `quranify` | pindah tab / kembali ke Beranda |
| Baris daftar/tabel | pilih; klik lagi (atau klik ganda) membuka/memutar |
| `[<<]` atau rempah `Beranda › …` | kembali / loncat ke Beranda |
| `[/ Cari…]` | fokus pencarian |
| `[Grup]` `[Negara]` `[Riwayat]` | ganti filter |
| `[ ]` / `[*]` | tambah/hapus favorit |
| Mini-pemutar `[<<]` `[>]`/`[||]` `[>>]` `[#]` `[R]` `[C]` `[-]` `[+]` | sebelumnya, jeda/lanjut, berikutnya, stop, ulang, beruntun, volume |
| Bilah progres | klik atau seret untuk loncat (seek) |
| Roda gulir | gulir daftar atau panel teks Arab |
| Pengaturan | klik kotak centang/pilihan untuk mengubah |

Di **kebanyakan terminal**, **Shift+seret** tetap menyeleksi teks (terminal menahan peristiwa tetikus dari aplikasi). Untuk menyeleksi teks tanpa Shift, matikan tangkapan tetikus:

```bash
quranify --no-mouse
QURANIFY_MOUSE=0 quranify
```

Atau matikan **Tetikus** di tab Pengaturan (disimpan di `settings.json`).

![Reciter](docs/screenshots/reciter.png)
![Pemutar](docs/screenshots/player.png)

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
- `--no-rtl-shaping` / `QURANIFY_RTL=0` — untuk terminal dengan bidi asli (mlterm, Konsole dengan bidi, sebagian VTE).

Font yang disarankan: Noto Naskh Arabic / Noto Sans Arabic / Amiri / Scheherazade New sebagai fallback font mono (Kitty, WezTerm, iTerm2, Windows Terminal).

## Pengembangan

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run --example screenshot -- /tmp/quranify-rs   # PNG dari TestBackend
```

Struktur: `src/cli.rs` (clap), `src/tui/` (ratatui), `src/player/` (mpv IPC, cadangan, playlist, sumber), `src/mp3quran.rs`, `src/download.rs`, `src/tanzil.rs`, `src/textcache.rs`, `src/rtl.rs`, `src/quranify.rs` + `src/qf_pages.rs` (katalog Quranify), `src/mapping.rs` (pemetaan Quranify → MP3Quran).

## Atribusi

- **Kode:** lisensi [MIT](LICENSE).
- **Teks Arab:** [Tanzil Project](https://tanzil.net) — salinan verbatim, teks tidak diubah; pemberitahuan hak cipta disimpan di `text/sources/`.
- **Terjemahan (via Tanzil):** Kementerian Agama RI (id), Saheeh International (en).
- **Audio unduhan:** [MP3Quran](https://mp3quran.net/) API v3 — hormati ketentuan mereka jika menyebarkan audio.
- **Quran.com / Quran Foundation:** referensi metadata surah.
- **Quranify:** konten © Quranify / Media Content Labs, LLC. Hanya metadata publik dan aliran untuk didengar pribadi; bukan bagian dari lisensi MIT alat ini.
