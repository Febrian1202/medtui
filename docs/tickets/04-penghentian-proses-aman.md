# 04: Penghentian proses yang aman

**Yang dibangun:** Apa pun cara medtui berhenti (`Ctrl+C`, terminal ditutup, atau dimatikan paksa), FFmpeg ikut berhenti dan tidak ada sisa file yang bisa dianggap hasil jadi.

**Menunggu:** [02 Kompres satu video tanpa TUI](02-kompres-video-headless.md)

**Status:** ready-for-agent

**Acuan PRD:** 2.5.4, 3.2

## Acceptance criteria

- [ ] `Ctrl+C` di mode headless menghentikan FFmpeg, menghapus `.part`, dan keluar dengan kode 130.
- [ ] Menutup terminal saat encoding menghentikan FFmpeg dalam 5 detik di ketiga OS.
- [ ] Mematikan medtui secara paksa menghentikan FFmpeg lewat Job Object di Windows dan `PR_SET_PDEATHSIG` di Linux.
- [ ] Di macOS, sisa FFmpeg dibersihkan saat aplikasi dibuka lagi, setelah dipastikan PID itu memang milik medtui.
- [ ] FFmpeg dijalankan dari thread yang hidup selama aplikasi berjalan; encoding lebih dari 60 detik di Linux tidak terputus.
- [ ] File `.part` milik instance yang sudah mati dibersihkan sebelum job berikutnya di folder yang sama, dan `.part` milik instance lain yang masih berjalan tidak disentuh.
- [ ] File `.part` sisa tidak pernah menjadi hasil akhir.
