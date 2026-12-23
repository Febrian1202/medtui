# Tiket medtui

Tiket ini memecah [PRD](../../PRD.md) menjadi irisan kecil yang masing-masing bisa dicoba sendiri. Jika tiket dan PRD berbeda, PRD yang berlaku.

## Cara memakai

1. Pilih tiket yang semua "Menunggu"-nya sudah `done`.
2. Ubah status di file tiket menjadi `in-progress`.
3. Centang acceptance criteria hanya setelah terbukti. Jika tidak bisa diuji di mesinmu, misalnya karena OS lain, biarkan kosong dan tulis alasannya di tiket.
4. Ubah status menjadi `done` jika semua kriteria tercentang.

| Status | Arti |
| --- | --- |
| `ready-for-agent` | Bisa dikerjakan agent setelah tiket yang ditunggu selesai |
| `ready-for-human` | Butuh keputusan pemilik proyek |
| `in-progress` | Sedang dikerjakan |
| `done` | Semua acceptance criteria terbukti |

Status hanya dicatat di file tiket, bukan di daftar ini.

## Fase 1: alur video dasar

| Tiket | Menunggu |
| --- | --- |
| [01 Kerangka aplikasi](01-kerangka-aplikasi.md) | - |
| [02 Kompres satu video tanpa TUI](02-kompres-video-headless.md) | 01 |
| [03 Metadata tanpa ffprobe](03-metadata-tanpa-ffprobe.md) | 02 |
| [04 Penghentian proses yang aman](04-penghentian-proses-aman.md) | 02 |
| [05 Deteksi macet dan hasil terpotong](05-deteksi-macet-dan-terpotong.md) | 04 |
| [06 Jelajahi dan tandai file](06-jelajahi-dan-tandai-file.md) | 01 |
| [07 Metadata di panel File](07-metadata-di-panel-file.md) | 03, 06 |
| [08 Kompres video dari TUI](08-kompres-video-dari-tui.md) | 04, 06 |

## Fase 2: gambar, FFmpeg, dan antrean

| Tiket | Menunggu |
| --- | --- |
| [09 Antrean banyak video](09-antrean-banyak-video.md) | 08 |
| [10 Wireframe tiga layar tersisa](10-wireframe-tiga-layar-tersisa.md) (keputusan manusia) | - |
| [11 Pilih sumber binary FFmpeg](11-pilih-sumber-ffmpeg.md) (keputusan manusia) | - |
| [12 Cari FFmpeg dan cek encoder](12-cari-ffmpeg-dan-cek-encoder.md) | 08 |
| [13 Unduh FFmpeg](13-unduh-ffmpeg.md) | 10, 11, 12 |
| [14 Layar bantuan](14-layar-bantuan.md) | 08, 10 |
| [15 Pilih folder output](15-pilih-folder-output.md) | 08, 10 |
| [16 Konversi gambar ke WebP](16-konversi-gambar-ke-webp.md) | 09 |
| [17 Format gambar lainnya](17-format-gambar-lainnya.md) | 16 |
| [18 Ubah ukuran gambar](18-ubah-ukuran-gambar.md) | 16 |
| [19 ICO multi-ukuran](19-ico-multi-ukuran.md) | 16 |
| [20 Seleksi campuran](20-seleksi-campuran.md) | 16 |

## Fase 3: kompresi lengkap

| Tiket | Menunggu |
| --- | --- |
| [21 Ubah opsi video](21-ubah-opsi-video.md) | 08 |
| [22 H.265, AV1, dan MKV](22-h265-av1-dan-mkv.md) | 12, 21 |
| [23 Pilihan audio](23-pilihan-audio.md) | 22 |
| [24 MOV, WebM, 3GP, dan AVI](24-container-lainnya.md) | 23 |
| [25 Trek ganda dan subtitle](25-trek-ganda-dan-subtitle.md) | 24 |
| [26 10-bit, 4:4:4, dan HDR](26-10-bit-444-dan-hdr.md) | 25 |
| [27 Lima preset bawaan](27-lima-preset-bawaan.md) | 26 |
| [28 Log dan terminal lebar](28-log-dan-terminal-lebar.md) | 09 |
| [29 Benchmark preset AV1](29-benchmark-preset-av1.md) | 22 |

## Fase 4: kustomisasi dan rilis

| Tiket | Menunggu |
| --- | --- |
| [30 Konfigurasi dan preset kustom](30-konfigurasi-dan-preset-kustom.md) | 15, 27 |
| [31 Target ukuran file](31-target-ukuran-file.md) | 22 |
| [32 Akselerasi GPU](32-akselerasi-gpu.md) | 22 |
| [33 Rilis otomatis](33-rilis-otomatis.md) | 16 |
| [34 Dokumentasi pengguna](34-dokumentasi-pengguna.md) | 13, 30, 31, 32, 33 |
| [35 Verifikasi akhir v1.0](35-verifikasi-akhir-v1.md) | 05, 07, 14, 17, 18, 19, 20, 28, 29, 34 |
