# 03: Metadata tanpa ffprobe

**Yang dibangun:** Video tetap bisa diproses ketika `ffprobe` tidak ada atau gagal, dengan membaca `stderr` dari `ffmpeg -i`. Video tanpa informasi durasi juga tetap diproses.

**Menunggu:** [02 Kompres satu video tanpa TUI](02-kompres-video-headless.md)

**Status:** done

**Acuan PRD:** 2.4 butir 6–7, 2.3.5

## Acceptance criteria

- [x] `ffprobe` dicari di folder `ffmpeg` yang dipakai, lalu di `PATH`.
- [x] Tanpa `ffprobe`, preset Fast 1080p menghasilkan output yang sama.
- [x] Kedua cara baca menghasilkan metadata yang sama pada set media uji (durasi, resolusi, stream, codec, format piksel, layout audio).
- [x] Exit code 1 dari `ffmpeg -i` tanpa output tidak dianggap kegagalan.
- [x] Durasi `N/A` menampilkan waktu terproses dan ukuran output, tanpa persentase dan ETA.
- [x] Sampul album tidak dianggap sebagai trek video.
- [x] Video tanpa audio berhasil diproses.

## Catatan

- Dibuktikan di Linux dengan FFmpeg 8.1.4. Tes yang membandingkan kedua cara baca membuat 11 klip dan juga berjalan di CI, jadi perubahan format log di versi FFmpeg lain akan ketahuan.
- Durasi dari log hanya teliti sampai 0,01 detik, jadi durasi kedua cara baca dianggap sama jika selisihnya paling banyak 10 ms.
- Tes hasil tanpa `ffprobe` hanya berjalan di Linux dan macOS, karena tes itu menyusun `PATH` dengan symlink.
