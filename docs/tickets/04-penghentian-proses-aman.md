# 04: Penghentian proses yang aman

**Yang dibangun:** Apa pun cara medtui berhenti (`Ctrl+C`, terminal ditutup, atau dimatikan paksa), FFmpeg ikut berhenti dan tidak ada sisa file yang bisa dianggap hasil jadi.

**Menunggu:** [02 Kompres satu video tanpa TUI](02-kompres-video-headless.md)

**Status:** in-progress

**Acuan PRD:** 2.5.4, 3.2

## Acceptance criteria

- [x] `Ctrl+C` di mode headless menghentikan FFmpeg, menghapus `.part`, dan keluar dengan kode 130.
- [ ] Menutup terminal saat encoding menghentikan FFmpeg dalam 5 detik di ketiga OS.
- [x] Mematikan medtui secara paksa menghentikan FFmpeg lewat Job Object di Windows dan `PR_SET_PDEATHSIG` di Linux.
- [x] Di macOS, sisa FFmpeg dibersihkan saat aplikasi dibuka lagi, setelah dipastikan PID itu memang milik medtui.
- [x] FFmpeg dijalankan dari thread yang hidup selama aplikasi berjalan; encoding lebih dari 60 detik di Linux tidak terputus.
- [x] File `.part` milik instance yang sudah mati dibersihkan sebelum job berikutnya di folder yang sama, dan `.part` milik instance lain yang masih berjalan tidak disentuh.
- [x] File `.part` sisa tidak pernah menjadi hasil akhir.

## Catatan

- Dibuktikan di Linux dengan FFmpeg asli (`tests/stopping.rs`). Tes encoding 65 detik dijalankan terpisah: `cargo test --test stopping -- --ignored`.
- Dimatikan paksa: `PR_SET_PDEATHSIG` terbukti di Linux dan Job Object di CI Windows (run 51285047196), keduanya lewat `killing_medtui_stops_ffmpeg`.
- Sisa FFmpeg di macOS: terbukti di CI macOS ([run 51293361801](https://github.com/Febrian1202/medtui/actions/runs/51293361801)) lewat `next_job_removes_what_a_killed_instance_left_behind`, yang memastikan FFmpeg masih berjalan sebelum medtui dibuka lagi.
- `Ctrl+C` di Windows 11: lolos 3 dari 3 percobaan manual (24 Desember 2026, commit `a3ce4b1`).
- Belum tercentang: menutup terminal. Terbukti di Linux dan CI macOS. Di Windows 11, FFmpeg berhenti di 10 dari 10 percobaan, tetapi satu percobaan di Console Host meninggalkan `.part`, karena medtui berakhir sebelum sempat membersihkannya.
- Penyebab yang ditemukan: progress ditulis dari thread yang juga menghentikan FFmpeg, sehingga terminal yang menahan output ikut menahan pembersihan. Ini ditiru di Linux dengan `Ctrl+S` dan sudah diperbaiki (`a_terminal_that_holds_back_output_does_not_delay_stopping`). Bahwa ini juga penyebab kegagalan di Windows masih dugaan, dan perlu dites ulang di sana.
- TUI belum menjalankan encoding sampai tiket 08. Saat ini TUI berhenti dan memulihkan terminal saat menerima `SIGTERM`.
