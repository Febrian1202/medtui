# 04: Penghentian proses yang aman

**Yang dibangun:** Apa pun cara medtui berhenti (`Ctrl+C`, terminal ditutup, atau dimatikan paksa), FFmpeg ikut berhenti dan tidak ada sisa file yang bisa dianggap hasil jadi.

**Menunggu:** [02 Kompres satu video tanpa TUI](02-kompres-video-headless.md)

**Status:** in-progress

**Acuan PRD:** 2.5.4, 3.2

## Acceptance criteria

- [x] `Ctrl+C` di mode headless menghentikan FFmpeg, menghapus `.part`, dan keluar dengan kode 130.
- [ ] Menutup terminal saat encoding menghentikan FFmpeg dalam 5 detik di ketiga OS.
- [x] Mematikan medtui secara paksa menghentikan FFmpeg lewat Job Object di Windows dan `PR_SET_PDEATHSIG` di Linux.
- [ ] Di macOS, sisa FFmpeg dibersihkan saat aplikasi dibuka lagi, setelah dipastikan PID itu memang milik medtui.
- [x] FFmpeg dijalankan dari thread yang hidup selama aplikasi berjalan; encoding lebih dari 60 detik di Linux tidak terputus.
- [x] File `.part` milik instance yang sudah mati dibersihkan sebelum job berikutnya di folder yang sama, dan `.part` milik instance lain yang masih berjalan tidak disentuh.
- [x] File `.part` sisa tidak pernah menjadi hasil akhir.

## Catatan

- Dibuktikan di Linux dengan FFmpeg asli (`tests/stopping.rs`). Tes encoding 65 detik dijalankan terpisah: `cargo test --test stopping -- --ignored`.
- Dimatikan paksa: `PR_SET_PDEATHSIG` terbukti di Linux dan Job Object di CI Windows (run 51285047196), keduanya lewat `killing_medtui_stops_ffmpeg`.
- Kriteria yang belum tercentang:
  - Menutup terminal: terbukti di Linux dan CI macOS. Di Windows belum ada tesnya, jadi perlu dicoba manual, termasuk `Ctrl+C`.
  - Sisa FFmpeg di macOS: tesnya sudah lolos di CI macOS, tetapi belum memastikan FFmpeg masih berjalan sebelum medtui dibuka lagi. Pemeriksaan itu sudah ditambahkan dan menunggu CI berikutnya.
- TUI belum menjalankan encoding sampai tiket 08. Saat ini TUI berhenti dan memulihkan terminal saat menerima `SIGTERM`.
