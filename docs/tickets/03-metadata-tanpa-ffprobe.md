# 03: Metadata tanpa ffprobe

**Yang dibangun:** Video tetap bisa diproses ketika `ffprobe` tidak ada atau gagal, dengan membaca `stderr` dari `ffmpeg -i`. Video tanpa informasi durasi juga tetap diproses.

**Menunggu:** [02 Kompres satu video tanpa TUI](02-kompres-video-headless.md)

**Status:** ready-for-agent

**Acuan PRD:** 2.4 butir 6–7, 2.3.5

## Acceptance criteria

- [ ] `ffprobe` dicari di folder `ffmpeg` yang dipakai, lalu di `PATH`.
- [ ] Tanpa `ffprobe`, preset Fast 1080p menghasilkan output yang sama.
- [ ] Kedua cara baca menghasilkan metadata yang sama pada set media uji (durasi, resolusi, stream, codec, format piksel, layout audio).
- [ ] Exit code 1 dari `ffmpeg -i` tanpa output tidak dianggap kegagalan.
- [ ] Durasi `N/A` menampilkan waktu terproses dan ukuran output, tanpa persentase dan ETA.
- [ ] Sampul album tidak dianggap sebagai trek video.
- [ ] Video tanpa audio berhasil diproses.
