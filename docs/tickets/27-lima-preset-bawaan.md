# 27: Lima preset bawaan

**Yang dibangun:** Kelima preset tersedia di TUI dan mode headless dengan hasil yang sama.

**Menunggu:** [26 10-bit, 4:4:4, dan HDR](26-10-bit-444-dan-hdr.md)

**Status:** ready-for-agent

**Acuan PRD:** 2.1.1, 2.3.3

## Acceptance criteria

- [ ] Nilai kelima preset sesuai tabel PRD 2.3.3.
- [ ] `fast-1080p`, `hq-1080p`, `max-compress`, `web-chat`, dan `mobile-3gp` berfungsi di mode headless; nama lain keluar dengan kode 2 dan daftar nama yang valid.
- [ ] Video portrait, berdimensi ganjil, 10-bit, dan 4:4:4 berhasil diproses oleh kelima preset.
- [ ] MP4 dengan `mov_text` dan video dengan AC-3 `5.1(side)` berhasil diproses oleh Max Compress.
- [ ] Kelima preset berjalan tanpa `ffprobe`.
