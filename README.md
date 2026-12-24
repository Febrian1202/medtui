# medtui

[![CI](https://github.com/Febrian1202/medtui/actions/workflows/ci.yml/badge.svg)](https://github.com/Febrian1202/medtui/actions/workflows/ci.yml)

Aplikasi terminal untuk mengompres video dan mengonversi gambar di komputer sendiri, tanpa mengunggah file ke mana pun. Ditulis dengan Rust untuk Windows, macOS, dan Linux. Video diproses oleh FFmpeg.

> **Masih dikembangkan.** Saat ini medtui baru bisa mengompres satu video lewat baris perintah. Di TUI, file sudah bisa dijelajahi dan ditandai, tetapi belum bisa diproses.

| Fitur | Status |
| --- | --- |
| Kompres satu video dari baris perintah | Bisa dipakai |
| Jelajahi dan tandai file di TUI | Bisa dipakai |
| Kompres dari TUI | Direncanakan |
| Antrean banyak video | Direncanakan |
| Konversi gambar | Direncanakan |

Rencana lengkapnya ada di [daftar tiket](docs/tickets/README.md).

## Instalasi

Belum ada rilis siap pakai, jadi medtui perlu dikompilasi dengan [Rust](https://rustup.rs) 1.88 atau lebih baru:

```sh
cargo install --locked --git https://github.com/Febrian1202/medtui
```

medtui memakai FFmpeg yang ada di `PATH`. Kalau belum terpasang:

| Sistem | Perintah |
| --- | --- |
| Ubuntu | `sudo apt-get install ffmpeg` |
| macOS | `brew install ffmpeg` |
| Windows | `choco install ffmpeg` |

Untuk sistem lain, lihat [halaman unduhan FFmpeg](https://ffmpeg.org/download.html). FFmpeg harus punya encoder `libx264`; periksa dengan `ffmpeg -encoders`.

## Kompres video

```sh
medtui --preset fast-1080p "liburan 4k.mp4"
```

```text
33%  6,8×  sisa 00:03
Selesai: 47 MB → 26 MB (−44%)
liburan 4k_converted.mp4
```

Preset `fast-1080p` menghasilkan MP4 dengan video H.264 dan audio AAC. Sisi pendek video dibatasi 1080 piksel, dan video yang lebih kecil tidak diperbesar.

- Hasil disimpan di folder file asal. Untuk folder lain, tambahkan `--output-dir <folder>`.
- File asal tidak pernah diubah, dan file yang sudah ada tidak ditimpa. Kalau namanya sudah dipakai, hasilnya diberi nomor.
- `Ctrl+C` menghentikan proses tanpa meninggalkan file setengah jadi. Kalau medtui dimatikan paksa, sisa file `.part` dihapus saat medtui dipakai lagi untuk folder itu.
- Untuk nama file yang diawali `-`, tulis `--` sebelum nama itu.

### Dalam skrip

`stdout` hanya berisi path hasil. Progress, peringatan, dan error ditulis ke `stderr`.

| Exit code | Arti |
| --- | --- |
| 0 | Berhasil |
| 1 | File bermasalah, FFmpeg gagal, atau FFmpeg tidak ditemukan |
| 2 | Opsi salah |
| 129 | Terminal ditutup |
| 130 | Dihentikan dengan `Ctrl+C` |
| 143 | Dihentikan oleh sistem atau program lain |

### Batasan saat ini

- Hanya satu video per perintah.
- Hanya trek audio pertama yang dibawa, dan subtitle dibuang. medtui memberi peringatan jika ada yang dibuang.

## Privasi

medtui tidak memakai telemetri dan saat ini tidak membuka koneksi jaringan sama sekali.

## Pengembangan

Tes menjalankan FFmpeg asli, jadi `ffmpeg` dan `ffprobe` harus ada di `PATH`.

```sh
cargo run
cargo test
cargo test --test stopping -- --ignored # encoding 65 detik
cargo clippy --all-targets
cargo fmt --check
```

Perilaku produk dijelaskan di [PRD.md](PRD.md), dan pekerjaan dibagi dalam [tiket](docs/tickets/README.md).

## Lisensi

Boleh dipakai dengan lisensi [MIT](LICENSE-MIT) atau [Apache-2.0](LICENSE-APACHE), sesuai pilihanmu. FFmpeg adalah program terpisah dengan lisensinya sendiri dan tidak disertakan dalam medtui.
