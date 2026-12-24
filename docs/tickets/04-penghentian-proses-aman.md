# 04: Penghentian proses yang aman

**Yang dibangun:** Apa pun cara medtui berhenti (`Ctrl+C`, terminal ditutup, atau dimatikan paksa), FFmpeg ikut berhenti dan tidak ada sisa file yang bisa dianggap hasil jadi.

**Menunggu:** [02 Kompres satu video tanpa TUI](02-kompres-video-headless.md)

**Status:** done

**Acuan PRD:** 2.5.4, 3.2

## Acceptance criteria

- [x] `Ctrl+C` di mode headless menghentikan FFmpeg, menghapus `.part`, dan keluar dengan kode 130.
- [x] Menutup terminal saat encoding menghentikan FFmpeg dalam 5 detik di ketiga OS.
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
- Menutup terminal: terbukti di Linux dan macOS lewat `closing_the_terminal_stops_ffmpeg_and_removes_the_part_file`, dan di Windows 11 lewat percobaan manual (24 Desember 2026).
- Terminal yang menahan output, misalnya karena `Ctrl+S` atau teks yang diseleksi di Console Host, dulu ikut menahan pembersihan. Di Console Host dengan teks terseleksi, build sebelum perbaikan (`a3ce4b1`) meninggalkan `.part` di 3 dari 3 percobaan. Build sesudahnya (`71f7f05`) lolos 3 dari 3, dan 10 dari 10 tanpa seleksi. Tes otomatisnya: `a_terminal_that_holds_back_output_does_not_delay_stopping`, yang lolos di Linux dan macOS ([run 51611872173](https://github.com/Febrian1202/medtui/actions/runs/51611872173)).
- TUI belum menjalankan encoding sampai tiket 08. Saat ini TUI berhenti dan memulihkan terminal saat menerima `SIGTERM`.
