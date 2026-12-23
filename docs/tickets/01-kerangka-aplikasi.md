# 01: Kerangka aplikasi

**Yang dibangun:** Menjalankan `medtui` membuka TUI tiga panel (File, Pengaturan, Antrean) dengan header dan baris tombol sesuai wireframe layar 1. Isi panel masih kosong. Fokus bisa dipindah, aplikasi bisa ditutup, dan terminal selalu kembali normal.

**Menunggu:** Tidak ada (bisa langsung dimulai)

**Status:** in-progress

**Acuan PRD:** 2.1, 3.1–3.3, 4.1, 4.2

## Acceptance criteria

- [x] `medtui` membuka tiga panel di terminal 80x24 sesuai wireframe layar 1.
- [x] `Tab` dan `Shift+Tab` memindahkan fokus; panel aktif memakai border tebal dan baris tombol ikut berubah.
- [x] `q` dan `Ctrl+C` menutup aplikasi dan memulihkan terminal.
- [x] Panic yang disengaja dalam tes memulihkan raw mode, layar alternatif, dan kursor.
- [x] Di bawah 80x24 muncul pesan seperti wireframe layar 9, `q` tetap berfungsi, dan tampilan kembali setelah jendela diperbesar.
- [ ] Satu tekanan tombol di Windows hanya diproses sekali.
- [x] UI loop dan worker berkomunikasi lewat channel; tidak ada I/O berat di thread UI.
- [ ] CI menjalankan build, tes, format, dan lint di Windows, macOS, dan Linux.

## Belum terbukti

- **Satu tekanan tombol di Windows:** event rilis tombol sudah diabaikan dan diuji dengan event tiruan, tetapi belum dicoba di Windows.
- **CI:** build, tes, format, dan lint lolos di Linux dan Windows ([run 51278734528](https://github.com/Febrian1202/medtui/actions/runs/51278734528)). macOS dikeluarkan sementara dari CI atas keputusan pemilik proyek, karena GitHub dua kali membatalkan job-nya tanpa mendapat runner. Tambahkan lagi `macos-latest` di `ci.yml` sebelum rilis pertama.

Kriteria lain dibuktikan di Linux. Tes pemulihan terminal memakai PTY dan hanya berjalan di Linux dan macOS.
