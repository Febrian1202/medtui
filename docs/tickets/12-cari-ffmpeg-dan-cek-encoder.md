# 12: Cari FFmpeg dan cek encoder

**Yang dibangun:** medtui menemukan FFmpeg yang tepat, menampilkan statusnya di header, dan mengetahui codec mana yang benar-benar tersedia.

**Menunggu:** [08 Kompres video dari TUI](08-kompres-video-dari-tui.md)

**Status:** ready-for-agent

**Acuan PRD:** 2.4 butir 1–2

## Acceptance criteria

- [ ] Urutan pencarian: `ffmpeg_path` di `config.toml`, `PATH`, lalu folder data aplikasi.
- [ ] Header menampilkan versi FFmpeg, atau `! FFmpeg belum ada`.
- [ ] FFmpeg tanpa encoder yang dibutuhkan preset membuat pilihan itu nonaktif beserta alasannya, bukan gagal di tengah proses.
- [ ] `ffmpeg_path` yang salah menghasilkan pesan yang menyebut nilai tersebut.
- [ ] Aturan yang sama berlaku untuk TUI dan mode headless.
