# 21: Ubah opsi video

**Yang dibangun:** Pengguna mengubah CRF, kecepatan, dan resolusi untuk MP4 H.264. Label preset berubah menjadi Custom.

**Menunggu:** [08 Kompres video dari TUI](08-kompres-video-dari-tui.md)

**Status:** ready-for-agent

**Acuan PRD:** 2.3.1, 2.3.3, 2.3.4

## Acceptance criteria

- [ ] `←` / `→` mengubah nilai opsi yang disorot; CRF juga bisa diketik.
- [ ] CRF dibatasi ke rentang codec, dan angka di luar rentang diberi tahu.
- [ ] Resolusi Original, 1080p, 720p, 480p, dan 360p memakai sisi pendek, dan video tidak pernah diperbesar.
- [ ] Mengubah satu nilai membuat label preset menjadi Custom; memilih preset mengembalikan semua nilainya.
- [ ] Perubahan hanya berlaku untuk job yang belum masuk antrean.
