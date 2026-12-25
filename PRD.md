# Product Requirements Document (PRD)

## Rust TUI Media Converter & Video Compressor

| Atribut | Detail |
| --- | --- |
| **Nama Proyek (Working Title)** | `medtui` *(dapat disesuaikan)* |
| **Versi Dokumen** | 1.15 |
| **Tanggal** | 25 Desember 2026 |
| **Bahasa & Platform** | Rust (Windows, macOS, Linux) |
| **Tipe Aplikasi** | Terminal User Interface (TUI) + CLI Entrypoint |
| **Status** | Draft / Blueprint Pengembangan |

Perubahan dari versi 1.0 ada di Lampiran A, dari versi 1.2 di Lampiran B, dari versi 1.3 di Lampiran C, dari versi 1.4 di Lampiran D, dari versi 1.5 di Lampiran E, dari versi 1.6 di Lampiran F, dari versi 1.7 di Lampiran G, dari versi 1.8 di Lampiran H, dari versi 1.9 di Lampiran I, dari versi 1.10 di Lampiran J, dari versi 1.11 di Lampiran K, dari versi 1.12 di Lampiran L, dan dari versi 1.13 di Lampiran M. Keputusan yang sudah diambil dan yang masih terbuka ada di bagian 9.

## 1. Ringkasan Eksekutif & Tujuan Produk

### 1.1 Latar Belakang

Mengonversi gambar atau mengompres video saat ini sering mengharuskan pengguna membuka aplikasi GUI yang berat (seperti HandBrake), menghafal flag FFmpeg yang rumit, atau mengunggah file pribadi ke konverter web yang punya batas ukuran dan risiko privasi.

### 1.2 Visi Produk

Membangun aplikasi **TUI** berbasis Rust yang cepat, ringan, *keyboard-driven*, dan memproses semua file secara lokal untuk:

1. Mengompres video dengan kualitas terkontrol layaknya **HandBrake** (CRF, codec modern, dan *preset*).
2. Mengonversi **video** lintas container (MP4, MKV, 3GP, WebM, MOV, AVI).
3. Mengonversi **gambar** tanpa program eksternal.

Koneksi internet hanya dipakai untuk mengunduh FFmpeg, dan hanya setelah pengguna menyetujuinya.

### 1.3 Target Pengguna

* **Developer & Power User** yang bekerja di terminal dan ingin mengonversi media langsung dari direktori kerja.
* **Pengguna Umum / Content Creator** yang butuh kompresor video lokal tanpa menghafal sintaks FFmpeg.

### 1.4 Di Luar Cakupan (Non-Goals) v1.0

* Penyuntingan video: potong, gabung, crop, atau watermark.
* Format HEIC/HEIF, AVIF, dan RAW kamera.
* *Tone mapping* HDR ke SDR (lihat 2.3.5).
* Codec `mpeg4`, `h263`, dan VP9 sebagai output.
* Pemrosesan di cloud, akun pengguna, dan telemetri.
* Mode *headless* di luar preset video bawaan (lihat 2.1.1): konversi gambar, pengaturan per opsi, dan output JSON.

### 1.5 Metrik Sukses

Aplikasi tidak memakai telemetri, jadi semua metrik diukur lewat pengujian. Angka di bawah adalah target usulan.

| Metrik | Target |
| --- | --- |
| Tombol yang ditekan dari `medtui video.mp4` sampai encoding dimulai dengan preset default | ≤ 3 |
| File sumber yang berubah atau tertimpa | 0 |
| Proses FFmpeg tertinggal setelah `q`, `Ctrl+C`, atau terminal ditutup | 0 di ketiga OS |
| Kombinasi valid di matriks 2.3.2 yang berhasil pada set media uji | 100% |
| Latensi input keyboard (p95) saat encoding 4K | < 50 ms |

## 2. Ruang Lingkup Fitur (Functional Requirements)

### 2.1 Integrasi CLI & Navigasi File

* **Entrypoint (`clap`):**
  * `medtui` membuka TUI di direktori kerja saat ini.
  * `medtui <folder>` membuka TUI di folder tersebut.
  * `medtui <file1> [file2...]` memuat file ke antrean dan membuka panel konfigurasi.
  * Path yang tidak ada atau tidak didukung menghasilkan pesan error yang jelas. File valid lainnya tetap dimuat, dan pesannya tampil di panel Pengaturan sampai pengguna mengubah tanda file.
  * Jika tidak ada path yang valid, TUI tidak dibuka: pesan untuk setiap path ditulis ke `stderr`, dan program keluar dengan kode 1.
  * Folder hanya bisa dibuka sendirian. Jika dicampur dengan path lain, folder dilewati dengan pesan.
* **File Explorer & Batch Selection:**
  * Navigasi dengan panah atau `j`/`k`.
  * Filter tampilan: Gambar, Video, atau Semua. Folder selalu tampil.
  * Yang tampil hanya folder, gambar (2.2), dan video berekstensi `mp4`, `m4v`, `mkv`, `webm`, `mov`, `avi`, `3gp`, `ts`, `mts`, `m2ts`, `mpg`, `mpeg`, `wmv`, `flv`, `ogv`, atau `vob`. Nama yang diawali titik disembunyikan.
  * Seleksi banyak file untuk *batch processing*. File tetap tertandai saat pindah folder, dan jumlah di border menghitung semua file yang ditandai.
  * Metadata ringkas: ukuran, ekstensi, resolusi, dan durasi video.
* **Pemuatan metadata:** resolusi dan durasi dibaca di latar belakang hanya untuk file yang terlihat, lalu di-cache. Jika FFmpeg belum tersedia, kolom metadata video menampilkan `–` tanpa memunculkan modal unduhan.
  * Ukuran file dibaca bersama isi folder, jadi langsung tampil.
  * Paling banyak 4 file dibaca bersamaan, mulai dari yang disorot. File yang sudah tidak terlihat dan belum mulai dibaca dilewati.
  * File yang tidak terbaca, atau belum selesai dibaca setelah 15 detik, menampilkan `–`, dan alasannya tampil di baris detail.
  * Cache dikosongkan setiap kali folder dibuka, karena isi file bisa berubah.

#### 2.1.1 Mode Headless Minimal

```text
medtui --preset <nama> [--output-dir <folder>] <file1> [file2...]
```

* Memproses video tanpa membuka TUI, memakai antrean, builder argumen, dan aturan output yang sama dengan TUI.
* Nama preset: `fast-1080p`, `hq-1080p`, `max-compress`, `web-chat`, `mobile-3gp`.
* Progress, peringatan, dan error ditulis ke `stderr`. Path hasil ditulis ke `stdout`, satu per baris.
* Tidak pernah meminta input. Jika FFmpeg tidak ditemukan, program berhenti dengan pesan cara memasangnya dan tidak mengunduh apa pun.
* File gambar ditolak dengan pesan bahwa mode ini hanya untuk video.
* Dengan beberapa file, setiap job diawali baris `[2/5] nama.mp4`, dan baris terakhir berisi ringkasan, misalnya `2 berhasil, 1 peringatan, 1 gagal`. Penyebab kegagalan ditulis saat job itu gagal. Sinyal berhenti menghentikan seluruh sisa antrean.

| Exit code | Arti |
| --- | --- |
| 0 | Semua job selesai, termasuk yang selesai dengan peringatan |
| 1 | Ada job yang gagal, termasuk file yang tidak ada, rusak, atau bukan video, atau FFmpeg tidak ditemukan |
| 2 | Opsi salah, misalnya nama preset tidak dikenal atau folder `--output-dir` tidak ada |
| 129 | Dihentikan karena terminal ditutup (`SIGHUP`) |
| 130 | Dihentikan dengan `Ctrl+C` |
| 143 | Dihentikan oleh sistem atau program lain (`SIGTERM`) |

**Acceptance criteria**

* [ ] Ketiga bentuk pemanggilan TUI membuka tampilan yang sesuai.
* [ ] Folder berisi 1.000 file tetap bisa dinavigasi selagi metadata dimuat.
* [ ] Seleksi file tidak hilang saat filter diganti.
* [ ] `medtui --preset fast-1080p a.mp4` berjalan tanpa terminal interaktif, misalnya di CI, dan mengembalikan exit code yang sesuai.
* [ ] `stdout` mode headless hanya berisi path hasil.

### 2.2 Modul Konversi Gambar

Modul ini berjalan tanpa FFmpeg dan tanpa program eksternal. Semua kode gambar ditulis dalam Rust, kecuali encoder WebP yang memakai `libwebp` (C) dan di-*link* statis ke binary.

* **Format Input & Output:** `JPG/JPEG`, `PNG`, `WebP`, `ICO`, `GIF`, `BMP`, `TIFF`.
* **ICO multi-resolusi:** menghasilkan `16x16`, `32x32`, `48x48`, dan `256x256` dari satu gambar. Ukuran yang lebih besar dari sumber dilewati, dan gambar non-persegi diberi *padding* transparan.
* **Kualitas:** 1–100 untuk JPG dan WebP lossy (default WebP: 90, default JPG: 85). WebP juga punya opsi lossless.
* **Encoder WebP:** pakai crate `webp` (binding `libwebp`) untuk lossy dan lossless. Pakai `encode_simple` atau `encode_advanced` yang mengembalikan `Result`, bukan `encode()` yang *panic* saat gagal.
* **Decoder WebP:** tetap memakai crate `image` (murni Rust), supaya file dari luar tidak diproses oleh kode C.
* **Resize:** berdasarkan piksel, dengan opsi mempertahankan rasio aspek. Default tidak memperbesar gambar.

**Aturan konversi**

| Kasus | Perilaku |
| --- | --- |
| Sumber transparan ke JPG atau BMP | Transparansi diisi warna latar, default putih |
| Orientasi EXIF | Diterapkan ke piksel sebelum resize dan encode |
| GIF animasi ke GIF | Semua frame dan durasinya dipertahankan |
| GIF atau WebP animasi ke format lain | Hanya frame pertama, dengan peringatan di UI |
| Output WebP lebih dari 16383 piksel per sisi | Ditolak sebelum proses dimulai dengan saran resize, karena format WebP tidak mendukungnya |
| Metadata EXIF | Tidak disalin ke output |
| Profil warna ICC | Dipertahankan jika format tujuan mendukung. Untuk WebP, profil disisipkan dengan `img-parts` karena crate `webp` tidak menulisnya. |

**Acceptance criteria**

* [ ] Setiap pasangan format input dan output menghasilkan file yang bisa dibuka kembali.
* [ ] WebP lossy dengan kualitas 50 lebih kecil daripada kualitas 90 untuk foto yang sama.
* [ ] WebP lossy dari gambar 333x207 tetap 333x207 dan tidak punya garis warna di tepinya.
* [ ] Foto dengan profil warna Display P3 tetap membawa profil itu setelah dikonversi ke WebP.
* [ ] Foto dengan orientasi EXIF 6 tampil tegak setelah dikonversi ke PNG.
* [ ] File `.ico` berisi semua ukuran yang dipilih dan tidak melebihi ukuran sumber.

### 2.3 Modul Konversi & Kompresi Video (FFmpeg Engine)

#### 2.3.1 Parameter Kompresi

| Codec | Kegunaan | Rentang CRF | Default CRF |
| --- | --- | --- | --- |
| `libx264` (H.264) | Kompatibilitas maksimal | 18–28 | 23 |
| `libx265` (H.265 / HEVC) | File lebih kecil pada kualitas setara | 22–30 | 28 |
| `libsvtav1` (AV1) | Kompresi tertinggi untuk arsip dan web modern | 24–38 | 30 |

* **CRF:** slider atau input angka. Semakin kecil nilainya, semakin tinggi kualitasnya.
* **Resolusi:** Original, 1080p, 720p, 480p, 360p (lihat 2.3.4).
* **Audio:** `Copy`, `AAC` (64k / 96k / 128k / 160k / 192k), `Opus` (64k / 96k / 128k), atau `Mute`.
* **Speed preset:** UI memakai satu daftar nama untuk semua codec. `libx264` dan `libx265` menerima nama itu langsung, sedangkan `libsvtav1` hanya menerima angka:

| Nama di UI | `libx264` / `libx265` | `libsvtav1` |
| --- | --- | --- |
| ultrafast | `ultrafast` | `12` |
| superfast | `superfast` | `11` |
| veryfast | `veryfast` | `10` |
| faster | `faster` | `9` |
| fast | `fast` | `8` |
| medium (default) | `medium` | `7` |
| slow | `slow` | `5` |
| slower | `slower` | `4` |
| veryslow | `veryslow` | `3` |

Angka AV1 adalah titik awal dan perlu disesuaikan lewat benchmark di Fase 3.

#### 2.3.2 Matriks Kompatibilitas Container

UI hanya menampilkan kombinasi yang diizinkan. Jika container diganti dan pilihan lama menjadi tidak valid, aplikasi memindahkannya ke nilai default container itu dan memberi tahu pengguna.

| Container | H.264 | H.265 | AV1 | AAC | Opus | Default |
| --- | --- | --- | --- | --- | --- | --- |
| **MP4** | Ya | Ya | Ya | Ya | Ya | H.264 + AAC |
| **MKV** | Ya | Ya | Ya | Ya | Ya | H.264 + AAC |
| **MOV** | Ya | Ya | Tidak | Ya | Tidak | H.264 + AAC |
| **WebM** | Tidak | Tidak | Ya | Tidak | Ya | AV1 + Opus |
| **3GP** | Baseline | Tidak | Tidak | Ya | Tidak | H.264 baseline + AAC |
| **AVI** | Ya | Tidak | Tidak | Ya | Tidak | H.264 + AAC |

AV1 di AVI bisa ditulis FFmpeg, tetapi tidak ditawarkan karena dukungan pemutarnya lemah.

**Audio `Copy`** hanya diizinkan untuk codec sumber berikut. Selain itu, audio di-encode ulang ke default container dan pengguna diberi tahu.

| Container | Codec sumber yang boleh di-copy |
| --- | --- |
| MP4 | AAC, MP3, AC-3, E-AC-3, Opus |
| MKV | Semua |
| MOV | AAC, MP3, AC-3, E-AC-3, PCM |
| WebM | Opus, Vorbis |
| 3GP | AAC |
| AVI | MP3, AC-3, PCM |

#### 2.3.3 Preset Bawaan

| Nama Preset | Container | Video Codec | CRF | Speed Preset | Resolusi Maks | Audio |
| --- | --- | --- | --- | --- | --- | --- |
| **Fast 1080p** (default) | MP4 | `libx264` | 22 | `veryfast` | 1080p | AAC 160k |
| **HQ 1080p (Balanced)** | MP4 | `libx264` | 20 | `medium` | 1080p | AAC 192k |
| **Max Compress (HEVC)** | MKV | `libx265` | 26 | `medium` | Original | Opus 128k |
| **Web / Chat Friendly** | MP4 | `libx264` | 26 | `fast` | 720p | AAC 128k |
| **Mobile Legacy (3GP)** | 3GP | `libx264` baseline | 26 | `fast` | 480p | AAC 64k |

Jika pengguna mengubah salah satu nilai, label preset berubah menjadi **Custom**.

#### 2.3.4 Aturan Resolusi

* "1080p" berarti **sisi pendek** maksimal 1080 piksel, sehingga video portrait 2160x3840 menjadi 1080x1920.
* Video tidak pernah diperbesar.
* Lebar dan tinggi output selalu genap, karena `libx264` dengan `yuv420p` menolak dimensi ganjil.

Filter untuk resolusi maksimal `N`:

```text
scale=w='if(gte(iw,ih),-2,trunc(min(N,iw)/2)*2)':h='if(gte(iw,ih),trunc(min(N,ih)/2)*2,-2)'
```

Filter untuk "Original":

```text
scale=trunc(iw/2)*2:trunc(ih/2)*2
```

#### 2.3.5 Aturan Stream dan Input Khusus

| Kasus | Perilaku |
| --- | --- |
| Beberapa trek audio | MKV membawa semua trek. Container lain membawa trek pertama, dengan peringatan. |
| Subtitle teks | MKV menyalin, kecuali `mov_text` (dari sumber MP4 atau MOV) yang dikonversi ke `srt` karena MKV menolaknya. MP4 dan MOV mengonversi ke `mov_text`. Container lain membuangnya, dengan peringatan. |
| Subtitle gambar (PGS, VobSub) | MKV menyalin. Container lain membuangnya, dengan peringatan. |
| Sampul album (*attached picture*) | Tidak dianggap sebagai trek video (`-map 0:V:0`). |
| Sumber 10-bit | H.264 dikonversi ke `yuv420p` 8-bit. H.265 dan AV1 memakai `yuv420p10le`. |
| Sumber 4:2:2, 4:4:4, atau RGB | Selalu dikonversi ke 4:2:0. Tanpa ini, H.264 dan H.265 memakai profil yang tidak didukung banyak pemutar. |
| Audio surround ke Opus | Layout yang ditolak `libopus`, seperti `5.1(side)` dari AC-3, dipetakan ke layout terdekat yang didukung (lihat 2.3.6). |
| Sumber HDR | H.265 dan AV1 mempertahankan 10-bit. Untuk H.264, tampilkan peringatan bahwa warna bisa berubah. |
| Durasi `N/A` | Progress bar *indeterminate* dengan waktu terproses dan ukuran output. ETA disembunyikan. |
| Tidak ada audio | Tetap diproses (`-map 0:a?`). |

#### 2.3.6 Argumen Wajib FFmpeg

* Semua job: `-nostdin -y -hide_banner -progress pipe:1 -nostats`, dan `-f <muxer>` eksplisit karena file sementara berekstensi `.part`.
* `-y` wajib ada. Tanpa `-y`, FFmpeg menolak menimpa `.part` yang sudah ada tetapi bisa tetap keluar dengan kode 0, sehingga file lama dianggap hasil yang sukses. `-y` hanya berlaku untuk `.part` milik aplikasi (2.5.3), bukan file pengguna.
* Format piksel selalu eksplisit: `-pix_fmt yuv420p` untuk semua output H.264 serta untuk H.265 dan AV1 dari sumber 8-bit, dan `-pix_fmt yuv420p10le` untuk H.265 dan AV1 dari sumber 10-bit atau lebih.
* Encode ke AAC atau Opus: `-af "aformat=channel_layouts=7.1|5.1|stereo|mono"`. Tanpa filter ini, `libopus` menolak `5.1(side)`, dan AAC menghasilkan file dengan layout yang tidak dikenali. Jangan dipakai untuk audio `Copy`.
* MP4 dan MOV: `-movflags +faststart`.
* H.265 di MP4 dan MOV: `-tag:v hvc1` agar dikenali perangkat Apple.
* 3GP: `-profile:v baseline`, dengan `-c:a aac` eksplisit.
* Path file dikirim sebagai argumen terpisah lewat `Command`, tidak pernah lewat shell.

#### 2.3.7 Mode Target Ukuran (Fase 4)

Pengguna memasukkan ukuran maksimal, misalnya 25 MB, dan aplikasi melakukan encoding dua tahap (*two-pass*):

$$
\text{bitrate video} = \frac{\text{target byte} \times 8 \times 0{,}97}{\text{durasi (detik)}} - \text{bitrate audio}
$$

Faktor 0,97 menyisakan ruang untuk *overhead* container. Mode ini membutuhkan durasi yang diketahui. Jika bitrate hasil hitungan terlalu rendah untuk resolusi terpilih, aplikasi menyarankan resolusi yang lebih kecil.

#### 2.3.8 Hardware Acceleration (Fase 4, opsional)

Deteksi `h264_nvenc`, `hevc_nvenc`, `h264_qsv`, dan `h264_videotoolbox`. Encoder GPU tidak memakai CRF, jadi setiap encoder butuh pemetaan kualitas sendiri: `-cq` untuk NVENC, `-global_quality` untuk QSV, dan `-q:v` untuk VideoToolbox. Encoder baru ditawarkan setelah lolos uji encode singkat di mesin pengguna.

**Acceptance criteria**

* [ ] Semua kombinasi bertanda "Ya" di 2.3.2 menghasilkan file yang bisa di-decode tanpa error.
* [ ] Kombinasi bertanda "Tidak" tidak bisa dipilih di UI.
* [ ] Video 640x360 dengan preset Fast 1080p tetap 640x360.
* [ ] Video portrait, video berdimensi ganjil, video 10-bit, dan video 4:4:4 berhasil diproses oleh kelima preset, dan semua output memakai 4:2:0.
* [ ] MP4 dengan subtitle `mov_text` dan video dengan audio AC-3 `5.1(side)` berhasil diproses oleh preset Max Compress.
* [ ] Setiap trek yang dibuang muncul sebagai peringatan sebelum proses dimulai.

### 2.4 Manajemen Ketergantungan FFmpeg (Pola Hybrid)

Pengguna tidak wajib menginstal FFmpeg secara manual.

1. **Urutan pencarian:** `ffmpeg_path` di `config.toml`, lalu `PATH` sistem, lalu folder data aplikasi (`~/.local/share/<app>/bin` di Linux, `%LOCALAPPDATA%` di Windows, `~/Library/Application Support` di macOS).
2. **Pemeriksaan kemampuan:** jalankan `ffmpeg -version` dan `ffmpeg -encoders`. Codec yang tidak tersedia dinonaktifkan di UI beserta alasannya, dan pengguna ditawari mengunduh FFmpeg versi aplikasi.
3. **Unduhan interaktif:** jika FFmpeg tidak ditemukan, tampilkan modal:

   > *"FFmpeg tidak ditemukan di sistem. Unduh versi `<versi>` (`<ukuran>` MB) dari `<sumber>` ke folder aplikasi? [Y/n]"*

   Ukuran disimpan di kode bersama versi dan hash, sehingga tidak ada koneksi jaringan sebelum pengguna menyetujui unduhan.
4. **Verifikasi unduhan:** URL HTTPS, ukuran, dan hash SHA-256 untuk setiap target disimpan di kode aplikasi. Arsip diverifikasi **sebelum** diekstrak. Jika hash tidak cocok, arsip dihapus dan instalasi dibatalkan.
5. **Lokasi instalasi:** pakai `download_ffmpeg_package_with_progress` dan `unpack_ffmpeg` (agar `ffprobe` ikut terpasang jika ada di arsip) dengan folder data aplikasi sebagai tujuan. Jangan memakai `auto_download()`, karena fungsi itu menyimpan binary di folder executable.
6. **Pembacaan metadata:** durasi, resolusi, dan daftar stream dibaca dengan `ffprobe -v error -print_format json -show_format -show_streams <input>`. `ffprobe` dicari di folder yang sama dengan `ffmpeg` yang dipakai, lalu di `PATH`.
7. **Cadangan tanpa `ffprobe`:** jika `ffprobe` tidak ada atau gagal, data yang sama dibaca dari `stderr` perintah `ffmpeg -i <input>`. Perintah ini selalu keluar dengan kode 1 karena tidak ada output, dan itu bukan kegagalan. `ffprobe` yang tidak ada tidak pernah memicu modal unduhan.

**Acceptance criteria**

* [ ] Aplikasi yang dipasang di folder *read-only* tetap bisa mengunduh dan memakai FFmpeg.
* [ ] Arsip dengan hash salah tidak pernah diekstrak atau dijalankan.
* [ ] FFmpeg sistem tanpa `libx265` membuat pilihan H.265 nonaktif, bukan gagal di tengah proses.
* [ ] Fitur gambar tetap berjalan penuh saat pengguna menolak unduhan.
* [ ] Kelima preset tetap berjalan tanpa `ffprobe`, dan kedua cara baca menghasilkan metadata yang sama pada set media uji.

### 2.5 Antrean, Progress & Pembatalan

#### 2.5.1 Perilaku Antrean

* Job video berjalan **satu per satu**, karena encoder sudah memakai banyak core.
* Job gambar berjalan paralel, maksimal 4 atau sejumlah core CPU, mana yang lebih kecil. Batas ini bisa diubah di konfigurasi.
* Status job: Menunggu, Berjalan, Selesai, Gagal, Dibatalkan.
* Job yang gagal tidak menghentikan antrean. Ringkasan akhir menampilkan jumlah berhasil dan gagal beserta penyebabnya.
* `c` membatalkan job yang disorot di panel Queue, atau job video yang berjalan jika fokus ada di panel lain. `C` membatalkan semua job setelah konfirmasi.
* Video bisa ditambahkan selagi antrean berjalan. File yang masih menunggu atau berjalan tidak ditambahkan dua kali.
* Urutan job mengikuti urutan panel File: per folder, lalu nama.

#### 2.5.2 Progress

FFmpeg dijalankan dengan `-progress pipe:1 -nostats`, dan `out_time_us` dibaca secara asinkron:

$$
\text{Progress} = \min\left(\frac{\text{out\_time\_us}}{\text{total\_duration\_us}} \times 100\%,\; 100\%\right)
$$

UI menampilkan persentase, kecepatan (misalnya `2.4x`), ETA, dan ringkasan ukuran setelah selesai (misalnya `120 MB -> 38 MB (-68%)`). Nilai `N/A` pada field progress diabaikan sampai angka valid muncul.

#### 2.5.3 Penulisan File Output

* **Lokasi default:** folder yang sama dengan file sumber, dengan nama `<nama_asli>_converted.<ext>`. Pengguna bisa memilih folder output lain.
* **Penulisan aman:** output ditulis ke file `.part` di folder tujuan, lalu di-*rename* setelah FFmpeg keluar dengan kode 0. File `.part` dihapus saat job gagal atau dibatalkan.
* **Nama file sementara:** `<nama_output>.medtui-<pid>.part`, dengan PID aplikasi, agar tidak bertabrakan dengan file pengguna atau instance lain. Sebelum job dimulai, aplikasi menghapus file berpola ini di folder tujuan jika PID-nya sudah tidak berjalan.
* **Tabrakan nama:** nama output dipesan saat job masuk antrean. Jika sudah dipakai, tambahkan nomor. Contoh: `a.png` dan `a.jpg` ke WebP menjadi `a_converted.webp` dan `a_converted_1.webp`. Nama yang hanya berbeda huruf besar-kecil dianggap sama, karena sebagian sistem file tidak membedakannya.
* **File sumber** tidak pernah ditimpa atau dihapus.
* **Hasil lebih pendek dari sumber:** FFmpeg bisa keluar dengan kode 0 walaupun file sumber terpotong. Sebelum rename, akhir trek video output dibandingkan dengan akhir trek video sumber, keduanya dihitung dari awal file. Durasi trek saja tidak cukup: MKV menghitungnya dari awal file, sedangkan MP4 dari awal trek, sehingga video yang mulai terlambat akan terlihat terpotong. Jika akhir trek salah satunya tidak diketahui, misalnya tanpa `ffprobe`, durasi container keduanya yang dibandingkan. Jika output lebih pendek lebih dari 2% **dan** lebih dari 1 detik, file tetap disimpan dan ditandai peringatan, misalnya `lebih pendek (00:03 dari 00:10), sumber mungkin rusak`. Pemeriksaan dilewati jika durasi sumber `N/A`. Kedua ambang adalah nilai awal.
* **Hasil lebih besar dari sumber:** file tetap disimpan dan ditandai peringatan `lebih besar (+12%)`. Pengguna bisa mengubah perilaku ini menjadi "buang hasil" di konfigurasi.

#### 2.5.4 Penghentian Proses

| Situasi | Penanganan |
| --- | --- |
| Pengguna menekan `c` atau `q` | *Kill* proses FFmpeg, tunggu sampai benar-benar berhenti, hapus `.part` |
| `Ctrl+C` di raw mode | Diterima sebagai *key event*, diperlakukan sama dengan `q` |
| `Ctrl+C` di mode headless | Diterima sebagai `SIGINT` (Unix) atau *console event* (Windows). Hentikan FFmpeg, hapus `.part`, lalu keluar dengan kode 130. |
| Terminal ditutup | Tangani `SIGHUP` dan `SIGTERM` di Unix, serta *console close event* di Windows. Sinyal yang sejak awal diabaikan, misalnya oleh `nohup`, tetap diabaikan. |
| Aplikasi mati paksa | Job Object di Windows dan `PR_SET_PDEATHSIG` di Linux. macOS tidak punya padanannya, jadi sisa proses dicari di daftar proses dan dibersihkan saat aplikasi dibuka lagi. |
| FFmpeg menulis error fatal tetapi tidak keluar | *Kill* setelah 10 detik, tandai Gagal |
| `out_time_us` tidak bertambah **dan** file `.part` tidak berubah | *Kill* setelah 120 detik, tandai Gagal |

**`PR_SET_PDEATHSIG` terikat ke thread, bukan proses.** FFmpeg ikut mati saat thread yang menjalankannya berhenti. Karena itu, FFmpeg harus dijalankan dari thread yang hidup selama aplikasi berjalan, bukan dari `spawn_blocking`.

**Menulis ke terminal bisa tertahan tanpa batas waktu,** misalnya setelah `Ctrl+S`, atau di Console Host Windows selama teks diseleksi. Thread yang menghentikan FFmpeg tidak boleh ikut menulis ke terminal. Kalau ikut, FFmpeg tetap berjalan dan `.part` tertinggal, karena Windows mematikan aplikasi sekitar 5 detik setelah jendelanya ditutup. Karena itu, di TUI permintaan berhenti diterima oleh worker, bukan thread UI. Jika satu detik setelah pembersihan UI masih tertahan, medtui keluar tanpa mengembalikan tampilan terminal.

**Di Windows, file bisa masih terbuka sesaat setelah FFmpeg berhenti,** misalnya jika FFmpeg dijalankan lewat *shim* Chocolatey atau filenya sedang diperiksa antivirus. Selama itu Windows menolak menghapus dan mengganti nama file. Karena itu, keduanya dicoba ulang selama paling lama 2 detik.

**Deteksi macet memakai dua sinyal.** Baris progress saja tidak cukup: FFmpeg tetap mengirimnya saat input macet, dan berhenti mengirimnya saat `+faststart` menulis ulang file di akhir. Selama tahap akhir itu, UI menampilkan status "Menyelesaikan file". Perubahan `.part` dilihat dari ukuran dan waktu modifikasinya. Di Windows, keduanya mungkin terlambat diperbarui selama file masih terbuka, jadi perlu diuji di Fase 1.

Kedua batas dihitung dari jumlah pemeriksaan berkala, bukan dari jam, supaya komputer yang baru bangun dari mode tidur tidak dianggap macet.

**Tahap akhir dan error fatal dikenali dari log FFmpeg,** karena baris progress tidak menyebut keduanya. Tahap akhir ditandai `Starting second pass`. Error fatal ditandai `Terminating thread with return code` (FFmpeg 7 ke atas) atau `Conversion failed!`. Error lain di log, misalnya frame yang rusak, tidak menghentikan FFmpeg.

PID FFmpeg tidak dicatat, karena bisa dipakai ulang oleh sistem. Sisa proses dikenali dari argumennya: argumen yang selalu dipakai medtui, diakhiri file `.part` (2.5.3) yang PID pemiliknya sudah tidak berjalan.

Kedua batas waktu adalah nilai awal dan bisa diubah di konfigurasi.

**Acceptance criteria**

* [ ] Membatalkan job tidak meninggalkan file `.part` maupun proses FFmpeg.
* [ ] Menutup terminal saat encoding menghentikan FFmpeg dalam 5 detik di ketiga OS.
* [ ] File `.part` sisa dari sesi yang mati paksa tidak pernah menjadi hasil akhir.
* [ ] Di Linux, encoding yang berjalan lebih dari 60 detik tidak terhenti karena thread pembuatnya selesai.
* [ ] Job MP4 besar tidak ditandai Gagal selama tahap `+faststart`.
* [ ] Video sumber yang terpotong menghasilkan peringatan durasi, bukan status sukses biasa.
* [ ] Satu file korup di tengah batch tidak menghentikan file lainnya.
* [ ] Dua sumber dengan nama dasar sama menghasilkan dua output berbeda.

## 3. Arsitektur Teknis & Tech Stack

### 3.1 Tech Stack (Rust Crates)

| Lapisan | Crate | Tujuan |
| --- | --- | --- |
| **TUI Rendering** | `ratatui` | Layout, tabel, daftar, modal, dan *gauge*. |
| **Terminal Backend** | `crossterm` | Input keyboard lintas OS dan *raw mode*. |
| **CLI Arguments** | `clap` | Parsing argumen file/folder dan mode headless. |
| **Async Runtime** | `tokio` | Event loop, *channel* (`mpsc`), dan `tokio::process`. |
| **Image Engine** | `image`, `ico`, `fast_image_resize` | Decode, resize, dan encode gambar, termasuk ICO multi-ukuran. |
| **WebP Encoder** | `webp`, `img-parts` | Encode WebP lewat `libwebp`, dan menyisipkan profil warna ICC. |
| **FFmpeg Setup** | `ffmpeg-sidecar`, `directories`, `sha2` | Unduh, verifikasi, dan ekstrak FFmpeg ke folder data pengguna. |
| **Process Control** | `process-wrap` | Process group di Unix dan Job Object di Windows. |
| **Filesystem & Config** | `walkdir`, `serde`, `toml` | Pemindaian folder, preset, dan preferensi. |
| **Error Handling** | `anyhow`, `color-eyre` | Pelaporan error dan pemulihan terminal saat *panic*. |

### 3.2 Desain Arsitektur (Decoupled Async)

* **Main Thread (UI Loop):** hanya me-render `ratatui` (~30–60 FPS atau berbasis event) dan menangkap input. **Dilarang** menjalankan I/O berat atau encoding di thread ini.
* **Message Channel (`tokio::sync::mpsc`):**
  * `CommandTx` (UI $\rightarrow$ Worker): job baru, sinyal batal, atau pemicu unduhan FFmpeg.
  * `EventTx` (Worker $\rightarrow$ UI): status unduhan, progress, *speed*, log, dan hasil akhir.
* **Worker Gambar:** berjalan di `tokio::task::spawn_blocking` dengan `Semaphore` sebagai pembatas. Task ini tidak bisa dihentikan dari luar, jadi setiap job memeriksa flag pembatalan (`AtomicBool`) di antara tahap decode, resize, dan encode.
* **Worker Video:** berjalan lewat `tokio::process::Command` dengan stdin `null`. `stdout` (progress) dan `stderr` (log) dibaca **bersamaan**, karena pipe yang penuh bisa membuat FFmpeg macet. Proses dijalankan dari thread berumur panjang (lihat 2.5.4).
* **Log:** simpan 500 baris `stderr` terakhir per job untuk panel log.

### 3.3 Kebutuhan Non-Fungsional (NFR)

* **Responsivitas UI:** latensi input keyboard $< 50\text{ ms}$ (p95) saat encoding 4K. Proses FFmpeg dijalankan dengan prioritas lebih rendah (`nice` di Unix, `BELOW_NORMAL_PRIORITY_CLASS` di Windows).
* **Keamanan Terminal:** pasang *panic hook* (`std::panic::set_hook`) untuk memulihkan *raw mode* dan kursor saat crash.
* **Input Windows:** proses hanya `KeyEventKind::Press`, karena `crossterm` di Windows juga mengirim event saat tombol dilepas.
* **Ukuran terminal:** minimal 80x24. Di bawah itu, tampilkan pesan agar jendela diperbesar.
* **Lisensi:** FFmpeg dijalankan sebagai proses terpisah dan tidak di-*link* ke aplikasi, sehingga kode aplikasi berlisensi MIT atau Apache-2.0, sesuai pilihan pengguna. Modal unduhan menampilkan lisensi dan sumber FFmpeg. `libwebp` (BSD-3-Clause) di-*link* ke aplikasi, jadi teks lisensinya disertakan dalam rilis. Hal ini perlu dikonfirmasi ke ahli hukum sebelum rilis komersial.
* **Antivirus:** jangan menanam binary FFmpeg ke executable dengan `include_bytes!`.
* **Privasi:** tidak ada telemetri dan tidak ada koneksi jaringan selain unduhan FFmpeg.

## 4. Desain Antarmuka (TUI Wireframe & Keybindings)

### 4.1 Tata Letak Utama

Rancangan lengkap ada di [`docs/wireframe.figcraft`](docs/wireframe.figcraft). File itu menjadi acuan tampilan, dan dua sketsa di bawah hanya ringkasannya.

**Video siap diproses (80x24, fokus di Pengaturan)**

```text
 medtui  ~/Videos/raw                                            ✓ FFmpeg 8.1.4
╭ File ────────────────────────────────╮┏ Pengaturan ━━━━━━━━━━━━━━━━ 2 video ━┓
│      ../                             │┃ Preset      ‹ Fast 1080p ›           ┃
│      ekspor/                         │┃                                      ┃
│  [ ] animasi.gif        1,4 MB     – │┃ Format        MP4                    ┃
│  [x] demo_produk.mp4     85 MB 03:20 │┃ Codec         H.264                  ┃
│  [ ] foto_tim.jpg       3,8 MB     – │┃ Kualitas      CRF 22  ━━━━●──────    ┃
│ ▸[x] liburan_4k.mkv     412 MB 12:04 │┃ Kecepatan     veryfast               ┃
│  [ ] logo_brand.png     2,1 MB     – │┃ Resolusi      Maks 1080p             ┃
│  [ ] rekaman_lama.avi   230 MB 09:47 │┃ Audio         AAC 160k               ┃
│  [ ] wawancara.mov      1,2 GB 48:11 │┃ Simpan ke     Folder asal            ┃
│                                      │┃                                      ┃
│ ──────────────────────────────────── │┃ ! Dibuang: 1 trek audio, 1 subtitle  ┃
│ 3840×2160 · HEVC 10-bit HDR · 24 fps │┃ ! HDR ke H.264: warna bisa berubah   ┃
│ AC-3 5.1 +1 trek · 1 subtitle PGS    │┃ Enter  Mulai 2 video                 ┃
╰ Filter: semua ────────── 2 ditandai ─╯┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
╭ Antrean ─────────────────────────────────────────────────────────────────────╮
│ Antrean kosong.                                                              │
│                                                                              │
│ Hasil disimpan di folder file asal dengan akhiran _converted.                │
│ File asal tidak pernah diubah.                                               │
│                                                                              │
╰──────────────────────────────────────────────────────────────────────────────╯
 ↑ ↓ opsi  ← → ubah  Enter mulai  Tab panel  ? bantuan  q keluar
```

**Proses berjalan (80x24, fokus di Antrean)**

```text
 medtui  ~/Videos/raw                                            ✓ FFmpeg 8.1.4
╭ File ────────────────────────────────╮╭ Pengaturan ────── 2 video, 3 gambar ─╮
│  [x] animasi.gif        1,4 MB     – ││ Atur          Video 2    Gambar 3 !  │
│  [x] demo_produk.mp4     85 MB 03:20 ││ Preset        Fast 1080p             │
│  [x] foto_tim.jpg       3,8 MB     – ││ Format        MP4                    │
│  [x] liburan_4k.mkv     412 MB 12:04 ││ Codec         H.264                  │
│  [x] logo_brand.png     2,1 MB     – ││ Kualitas      CRF 22  ━━━━●──────    │
╰ Filter: semua ────────── 5 ditandai ─╯╰──────────────────────────────────────╯
┏ Antrean ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 3 dari 5 selesai ━┓
┃  ✓ foto_tim.jpg       WebP   3,8 MB →  1,9 MB   −50%                         ┃
┃  ✓ logo_brand.png     WebP   2,1 MB →  340 KB   −84%                         ┃
┃  ! animasi.gif        WebP   1,4 MB →   96 KB   −93%  hanya frame pertama    ┃
┃ ▸● liburan_4k.mkv     MP4   ━━━━━━━━━━──────────  52%  2,4×  sisa 02:25      ┃
┃  · demo_produk.mp4    MP4   menunggu                                         ┃
┃                                                                              ┃
┃                                                                              ┃
┃                                                                              ┃
┃                                                                              ┃
┃ ──────────────────────────────────────────────────────────────────────────── ┃
┃ liburan_4k.mkv → liburan_4k_converted.mp4                                    ┃
┃ Fast 1080p · CRF 22 · AAC 160k · 06:16 dari 12:04 · 61 MB ditulis            ┃
┃ ! Dibuang: 1 trek audio, 1 subtitle   HDR ke H.264: warna bisa berubah       ┃
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
 ↑ ↓ job  c batal  C batal semua  L log  Tab panel  ? bantuan  q keluar
```

**Aturan tampilan**

* **Fokus:** panel aktif memakai border tebal dan warna aksen, sehingga tetap terlihat tanpa warna. Judul panel tidak diberi nomor, karena angka dipakai untuk mengisi nilai.
* **Panel File:** dua baris terbawah menampilkan detail file yang disorot. Baris ini disembunyikan saat panel mengecil. Filter gambar mengganti kolom durasi dengan dimensi.
* **Detail file:** resolusi ditulis setelah rotasi video dan orientasi EXIF diterapkan. Format gambar ditentukan dari isinya, bukan ekstensinya. Gambar tanpa profil warna ditulis sRGB, dan "transparan" berarti gambar punya kanal alfa. Untuk GIF keterangan itu tidak ditampilkan, karena baru diketahui setelah gambar di-decode.
* **Panel Pengaturan:** tanda `‹ ›` hanya muncul di opsi yang disorot. Nilai angka, seperti CRF dan lebar gambar, juga bisa diketik langsung. Peringatan tampil di atas baris "Mulai".
* **Seleksi campuran:** jika video dan gambar ditandai bersamaan, baris "Atur" muncul paling atas untuk berpindah antara opsi Video dan Gambar dengan `←` / `→`. Tanda `!` di samping sebuah jenis berarti ada peringatan di sana. Satu `Enter` menjalankan semuanya.
* **Tanda file:** hilang setelah file selesai diproses. File yang gagal atau dibatalkan tetap tertandai supaya bisa dicoba lagi.
* **Dialog keluar dan batal semua:** hanya menerima `n`, `Esc`, dan `y`. Jika semua job selesai lebih dulu, dialog menutup sendiri.
* **Panel Antrean:** membesar saat aktif, sementara File dan Pengaturan mengecil tanpa kehilangan pilihan atau posisi. Detail job yang disorot selalu tampil di bagian bawah panel. Sorotan ikut pindah ke job berikutnya selama berada di job yang berjalan, dan berhenti ikut jika pengguna memindahkannya.
* **Status job:** selalu memakai simbol dan kata, bukan warna saja.
* **Baris tombol:** isinya mengikuti panel yang aktif. Tombol batal disembunyikan jika tidak ada job aktif.
* **Terminal lebar:** ruang tambahan dipakai untuk kolom dimensi dan codec. Log tampil di samping Antrean.
* **Warna:** memakai palet ANSI terminal pengguna. Warna di wireframe hanya contoh tema gelap.

### 4.2 Pemetaan Tombol (Keybindings)

| Tombol | File Browser | Pengaturan | Queue |
| --- | --- | --- | --- |
| `↑` / `↓`, `j` / `k` | Pindah file | Pindah opsi | Pindah job |
| `←` / `h` | Folder induk | Nilai sebelumnya | - |
| `→` / `l` | Masuk folder | Nilai berikutnya | - |
| `0`–`9` | - | Isi nilai angka pada opsi yang disorot | - |
| `Space` | Tandai file | - | - |
| `Enter` | Buka folder, atau pindah ke Pengaturan jika menyorot file | Mulai proses | - |

Tombol berikut berlaku di semua panel:

| Tombol | Aksi |
| --- | --- |
| `Tab` / `Shift+Tab` | Pindah fokus antar panel |
| `f` | Ganti filter: Semua, Gambar, Video |
| `c` | Batalkan satu job |
| `C` | Batalkan semua job, dengan konfirmasi |
| `L` | Tampilkan/sembunyikan log FFmpeg |
| `?` | Bantuan |
| `Esc` | Tutup dialog dengan pilihan aman |
| `q` / `Ctrl+C` | Keluar, dengan konfirmasi jika ada job aktif |

## 5. Distribusi & Instalasi

Hasil `cargo build --release` berupa **satu file binary** (perkiraan ~5–15 MB) yang bisa dipasang ke `PATH`.

* **Otomatisasi Rilis:** **`cargo-dist`** dan **GitHub Actions** membangun semua target setiap ada *git tag* rilis:
  * Windows (`x86_64-pc-windows-msvc`): `.zip`, PowerShell installer, dan `.msi`.
  * macOS (`aarch64-apple-darwin` & `x86_64-apple-darwin`): `.tar.xz`, Shell installer, dan Homebrew tap.
  * Linux (`x86_64-unknown-linux-gnu` / `musl`): `.tar.xz` dan Shell installer.
* **Jalur Tambahan:**
  * `cargo install medtui`. Cara ini tetap membutuhkan compiler C, karena `webp` mengompilasi `libwebp`, dan `ffmpeg-sidecar` menarik `aws-lc-sys` (TLS) serta `lzma-sys` (di Linux). Pengguna binary siap pakai tidak terpengaruh.
  * `scoop`, `winget`, dan `brew` seiring kematangan rilis.

## 6. Roadmap Pengembangan (Phased Milestones)

Unit test ditulis bersama modulnya di setiap fase, bukan dikumpulkan di akhir.

### Fase 1: Fondasi TUI & Alur Video Tipis

* [ ] Struktur proyek, `clap`, *panic hook*, dan CI di ketiga OS.
* [ ] Layout dasar `ratatui`: File Explorer, Pengaturan, Queue, Footer.
* [ ] Worker channel (`tokio::sync::mpsc`).
* [ ] Pembaca metadata lewat `ffprobe` dan cadangan `ffmpeg -i`, serta parser `-progress`, beserta unit test.
* [ ] Kompresi satu file dengan preset Fast 1080p memakai FFmpeg dari `PATH`, lewat TUI dan `--preset fast-1080p`.
* [ ] Pemeriksaan durasi output (2.5.3).
* [ ] Pembatalan, penghentian proses, dan penulisan `.part` (2.5.3 dan 2.5.4).

**Selesai jika:** satu video bisa dikompres, dipantau, dan dibatalkan di Windows, macOS, dan Linux tanpa proses atau file tertinggal.

### Fase 2: Konverter Gambar, Setup FFmpeg & Antrean

**Prasyarat:** sumber binary FFmpeg sudah dipilih (9.2).

* [ ] Konversi JPG, PNG, WebP, BMP, GIF, TIFF, dan ICO multi-ukuran.
* [ ] Resize dan aturan konversi gambar (2.2).
* [ ] Modul `ffmpeg_setup`: pencarian, pemeriksaan encoder, unduhan, dan verifikasi SHA-256.
* [ ] Antrean batch campuran, penamaan output, dan ringkasan hasil.

**Selesai jika:** pengguna tanpa FFmpeg bisa memproses batch campuran gambar dan video dari instalasi baru.

### Fase 3: Kompresi ala HandBrake

* [ ] Semua codec, CRF, speed preset, resolusi, dan audio.
* [ ] Semua container: MP4, MKV, 3GP, WebM, MOV, AVI.
* [ ] Matriks kompatibilitas di UI dan builder argumen, dengan integration test per kombinasi.
* [ ] Lima preset bawaan di TUI dan mode headless, serta label Custom.
* [ ] Aturan audio, subtitle, 10-bit, dan HDR (2.3.5).
* [ ] Panel log FFmpeg dan benchmark pemetaan preset AV1.

**Selesai jika:** semua acceptance criteria 2.3 lolos di CI.

### Fase 4: Kustomisasi, Optimasi & Rilis

* [ ] `config.toml` untuk preset kustom, folder output, dan batas antrean.
* [ ] Mode target ukuran (2.3.7).
* [ ] Akselerasi GPU opsional (2.3.8).
* [ ] `cargo-dist` dan GitHub Actions untuk rilis lintas OS.
* [ ] Dokumentasi pengguna.

**Selesai jika:** semua metrik di 1.5 tercapai dan installer berfungsi di ketiga OS.

## 7. Strategi Pengujian

| Jenis | Cakupan |
| --- | --- |
| **Unit test** | Kedua parser metadata, parser progress (termasuk `N/A`), builder argumen, pemetaan preset, penamaan output, matriks kompatibilitas |
| **Integration test** | Setiap kombinasi valid di 2.3.2, setiap pasangan format gambar, pembatalan, dan penutupan terminal |
| **Set media uji** | Portrait, dimensi ganjil, 10-bit, 4:4:4, HDR, multi-audio, audio AC-3 `5.1(side)`, subtitle (termasuk `mov_text`), tanpa audio, durasi `N/A`, file korup, video terpotong, nama file dengan spasi dan Unicode |

Klip uji dibuat dengan `lavfi` bila memungkinkan, supaya repositori tetap kecil dan bebas masalah hak cipta.

## 8. Risiko Teknis & Mitigasi

| Risiko | Dampak | Strategi Mitigasi |
| --- | --- | --- |
| **`ffprobe` tidak tersedia** | Durasi tidak terbaca, persentase gagal dihitung. | Pakai cadangan `stderr` dari `ffmpeg -i` (2.4). Pakai progress *indeterminate* jika durasi `N/A`. |
| **Permission Denied saat unduh FFmpeg** | Unduhan gagal jika aplikasi ada di `/usr/local/bin` atau `Program Files`. | Simpan di folder data pengguna dan jangan memakai `auto_download()`. |
| **Unduhan FFmpeg rusak atau dimanipulasi** | Binary berbahaya dijalankan. | Versi dan SHA-256 dikunci, verifikasi dilakukan sebelum ekstraksi. |
| **URL unduhan berubah atau hilang** | Pengguna baru tidak bisa memakai fitur video. | Pilih sumber dengan URL versi permanen, cek berkala di CI, dan sediakan opsi `ffmpeg_path`. |
| **FFmpeg sistem tidak punya encoder** | Job gagal saat dimulai. | Periksa `ffmpeg -encoders` dan nonaktifkan codec terkait. |
| **UI membeku** | Aplikasi terasa hang. | Fungsi sinkron di `spawn_blocking`, FFmpeg berprioritas rendah. |
| **Kombinasi codec dan container tidak valid** | FFmpeg gagal menulis output. | Matriks 2.3.2 dipakai oleh UI dan builder argumen. |
| **FFmpeg macet** | Antrean berhenti tanpa pesan. | `-nostdin`, baca `stderr` bersamaan, dan batas waktu di 2.5.4. |
| **Proses FFmpeg *orphan*** | CPU tetap sibuk setelah aplikasi mati. | `.kill_on_drop(true)` saja tidak cukup. Terapkan penanganan di 2.5.4. |
| **Celah keamanan di `libwebp`** | Kode C ikut masuk ke binary. | Pakai hanya untuk encode, dan jalankan `cargo audit` di CI. |
| **Memori habis saat batch gambar** | Aplikasi dihentikan OS. | Batasi job paralel dan ukuran decode maksimal. |

## 9. Keputusan

### 9.1 Sudah Diputuskan

| Topik | Keputusan | Konsekuensi |
| --- | --- | --- |
| Encoder WebP | `libwebp` lewat crate `webp`, menggantikan `image-webp` | Ada library C di binary, tetapi file lossy lebih kecil dan dimensi ganjil tidak perlu dipotong |
| Mode headless | Minimal, hanya preset video bawaan (2.1.1) | Konversi gambar tetap lewat TUI di v1.0 |
| Metadata video | `ffprobe` jika tersedia, dengan `stderr` dari `ffmpeg -i` sebagai cadangan | Dua parser harus menghasilkan data yang sama |
| Output lebih pendek dari sumber | Disimpan dan diberi peringatan | File sumber yang terpotong tidak lagi terlihat sukses penuh |
| Codec 3GP | H.264 baseline + AAC, maksimal 480p | Ponsel lama yang hanya mendukung H.263 atau MPEG-4 tidak didukung |
| Tampilan | Mengikuti `docs/wireframe.figcraft` | Nomor panel dihapus, dan `Enter` di Antrean tidak dipakai |

### 9.2 Masih Terbuka

**Sumber binary FFmpeg** dibahas saat development dimulai dan harus selesai sebelum Fase 2. Fase 1 tidak terhambat karena memakai FFmpeg dari `PATH`. Sumber yang dipilih harus memenuhi syarat berikut:

* [ ] URL per versi bersifat permanen. URL "latest" tidak bisa dipakai karena isinya berubah dan hash SHA-256 tidak akan cocok lagi.
* [ ] Tersedia untuk Windows x86_64, macOS arm64, macOS x86_64, dan Linux x86_64.
* [ ] Berisi `libx264`, `libx265`, `libsvtav1`, dan `libopus`.
* [ ] Lisensi dan sumber kodenya jelas, supaya bisa ditampilkan di modal unduhan.

Sumbernya boleh berbeda untuk setiap OS. Sebagai catatan, URL Linux dan Windows bawaan `ffmpeg-sidecar` 2.7.1 menunjuk ke rilis terbaru, bukan ke versi permanen.

**Layar yang belum dirancang:** bantuan, pemilih folder output, dan progress unduhan FFmpeg. Ketiganya harus dirancang sebelum Fase 2.

Pilihan lain di bawah ini memakai nilai sementara dan bisa diubah kapan saja sebelum Fase 3:

| Topik | Pilihan sementara | Alternatif |
| --- | --- | --- |
| Container Max Compress | MKV | MP4, dengan dukungan Opus yang terbatas di perangkat Apple |
| Hasil lebih besar dari sumber | Simpan dan beri peringatan | Buang otomatis |
| Codec WebM | AV1 saja | Tambah VP9 untuk perangkat yang lebih lama |

## Lampiran A. Perubahan dari Versi 1.0

| Bagian | Perubahan |
| --- | --- |
| 1.4, 1.5 | Menambah non-goals dan metrik sukses |
| 2.1 | Metadata dimuat di latar belakang; aturan untuk path yang tidak valid |
| 2.2 | WebP memakai `image-webp` (100% Rust); menambah aturan transparansi, EXIF, dimensi ganjil, dan animasi |
| 2.3 | Menambah matriks kompatibilitas, pemetaan preset AV1, aturan stream, dan argumen wajib |
| 2.3 | Skala memakai sisi pendek dan tidak pernah memperbesar video |
| 2.3 | 3GP hanya memakai H.264 baseline, karena `mpeg4` mengabaikan CRF dan speed preset |
| 2.3 | Opsi AAC ditambah 64k dan 160k; setiap preset punya satu container dan resolusi |
| 2.4 | Menambah pemeriksaan encoder dan verifikasi SHA-256; tidak memakai `auto_download()` |
| 2.5 | Menetapkan aturan antrean, tabrakan nama, file `.part`, dan penghentian proses |
| 4 | Log pindah dari `l` ke `L`; menambah `f`, `C`, dan `?`; wireframe disesuaikan dengan preset |
| 6 | Alur video tipis masuk Fase 1; unit test di setiap fase; semua format punya fase |
| 7, 9 | Menambah strategi pengujian, keputusan yang sudah diambil, dan syarat sumber FFmpeg |

## Lampiran B. Perubahan dari Versi 1.2

| Bagian | Perubahan |
| --- | --- |
| 2.3.5 | Subtitle `mov_text` dikonversi ke `srt` untuk MKV; menambah aturan 4:2:2, 4:4:4, RGB, dan audio surround ke Opus |
| 2.3.6 | Menambah `-y`, `-pix_fmt` eksplisit untuk semua codec, dan filter layout audio untuk Opus |
| 2.5.3 | Nama file sementara memuat PID aplikasi; `.part` lama dibersihkan sebelum job dimulai |
| 2.5.4, 3.2 | FFmpeg dijalankan dari thread berumur panjang; deteksi macet memakai `out_time_us` dan perubahan `.part` |
| 2.3, 2.5, 7 | Menambah acceptance criteria dan media uji untuk kasus di atas |

## Lampiran C. Perubahan dari Versi 1.3

| Bagian | Perubahan |
| --- | --- |
| 1.4, 2.1.1 | Menambah mode headless minimal untuk preset video bawaan |
| 2.2, 3.1, 8 | Encoder WebP pindah dari `image-webp` ke `libwebp`; aturan pemotongan dimensi ganjil dihapus; menambah aturan ICC dan batas 16383 piksel |
| 2.3.6 | Filter layout audio juga berlaku untuk AAC |
| 2.4 | Metadata dibaca lewat `ffprobe`, dengan `ffmpeg -i` sebagai cadangan |
| 2.5.3 | Menambah pemeriksaan durasi output |
| 2.5.4 | Menambah penanganan `Ctrl+C` di mode headless |
| 6, 7, 9.1 | Roadmap, pengujian, dan daftar keputusan disesuaikan |

## Lampiran D. Perubahan dari Versi 1.4

| Bagian | Perubahan |
| --- | --- |
| 2.2 | Menetapkan kualitas default JPG: 85 |
| 4.1 | Tata letak mengikuti `docs/wireframe.figcraft`; menambah aturan fokus, seleksi campuran, dan panel Antrean yang membesar |
| 4.2 | Angka mengisi nilai opsi; `Esc` menutup dialog; `Enter` di Antrean tidak dipakai |
| 9 | Mencatat keputusan tampilan dan layar yang belum dirancang |

## Lampiran E. Perubahan dari Versi 1.5

| Bagian | Perubahan |
| --- | --- |
| 2.4 | Ukuran unduhan FFmpeg disimpan di kode, bukan diambil dari server, agar tidak ada koneksi sebelum pengguna setuju |

## Lampiran F. Perubahan dari Versi 1.6

| Bagian | Perubahan |
| --- | --- |
| 2.1.1 | Exit code untuk file bermasalah (1) dan opsi yang salah (2) diperjelas |

## Lampiran G. Perubahan dari Versi 1.7

| Bagian | Perubahan |
| --- | --- |
| 2.1.1 | Menambah exit code 129 dan 143 |
| 2.5.4 | Sisa FFmpeg di macOS dicari di daftar proses, bukan dari PID yang dicatat; sinyal yang diabaikan `nohup` tetap diabaikan |

## Lampiran H. Perubahan dari Versi 1.8

| Bagian | Perubahan |
| --- | --- |
| 2.1 | Menambah daftar ekstensi video, aturan untuk path yang semuanya salah dan folder yang dicampur dengan file, serta tanda file yang bertahan saat pindah folder |

## Lampiran I. Perubahan dari Versi 1.9

| Bagian | Perubahan |
| --- | --- |
| 2.5.4 | Thread yang menghentikan FFmpeg tidak boleh menulis ke terminal |

## Lampiran J. Perubahan dari Versi 1.10

| Bagian | Perubahan |
| --- | --- |
| 2.5.4 | Di TUI, permintaan berhenti diterima worker, dan UI yang tertahan tidak menahan proses keluar |
| 4.1 | Menambah aturan tanda file setelah proses selesai dan tombol di dialog keluar |

## Lampiran K. Perubahan dari Versi 1.11

| Bagian | Perubahan |
| --- | --- |
| 2.1 | Menambah aturan pemuatan metadata: ukuran dibaca bersama isi folder, urutan dan jumlah file yang dibaca, batas waktu, dan kapan cache dikosongkan |
| 4.1 | Menambah aturan isi baris detail file |

## Lampiran L. Perubahan dari Versi 1.12

| Bagian | Perubahan |
| --- | --- |
| 2.5.3 | Hasil yang lebih pendek dikenali dari akhir trek video, bukan durasinya, dan peringatannya memakai format waktu yang sama dengan UI |
| 2.5.4 | Menambah tanda tahap akhir dan error fatal di log FFmpeg, serta cara menghitung batas waktu |

## Lampiran M. Perubahan dari Versi 1.13

| Bagian | Perubahan |
| --- | --- |
| 2.1.1 | Menambah format pesan untuk beberapa file dan perilaku sinyal berhenti |
| 2.5.1 | Menambah aturan menambah video selagi antrean berjalan dan urutan job |
| 2.5.3 | Nama output yang hanya berbeda huruf besar-kecil dianggap sama |
| 4.1 | Dialog batal semua mengikuti dialog keluar; menambah aturan sorotan yang mengikuti job berjalan |

## Lampiran N. Perubahan dari Versi 1.14

| Bagian | Perubahan |
| --- | --- |
| 2.5.4 | Menghapus dan mengganti nama `.part` dicoba ulang di Windows selama file masih terbuka |
