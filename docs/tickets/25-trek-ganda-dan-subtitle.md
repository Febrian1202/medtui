# 25: Trek ganda dan subtitle

**Yang dibangun:** Trek audio dan subtitle dipertahankan sejauh container mendukung, dan pengguna tahu apa yang akan dibuang sebelum memulai.

**Menunggu:** [24 MOV, WebM, 3GP, dan AVI](24-container-lainnya.md)

**Status:** ready-for-agent

**Acuan PRD:** 2.3.5

## Acceptance criteria

- [ ] MKV membawa semua trek audio; container lain membawa trek pertama.
- [ ] Subtitle teks disalin ke MKV, kecuali `mov_text` yang dikonversi ke `srt`; MP4 dan MOV memakai `mov_text`.
- [ ] Subtitle PGS dan VobSub disalin ke MKV dan dibuang di container lain.
- [ ] Setiap trek yang dibuang tampil sebagai peringatan di Pengaturan sebelum mulai, dan di `stderr` pada mode headless.
- [ ] Peringatan diperbarui saat container diganti.
- [ ] Batch dengan beberapa file bermasalah tetap menampilkan semua peringatannya.
