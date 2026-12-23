# 01: Kerangka aplikasi

**Yang dibangun:** Menjalankan `medtui` membuka TUI tiga panel (File, Pengaturan, Antrean) dengan header dan baris tombol sesuai wireframe layar 1. Isi panel masih kosong. Fokus bisa dipindah, aplikasi bisa ditutup, dan terminal selalu kembali normal.

**Menunggu:** Tidak ada (bisa langsung dimulai)

**Status:** ready-for-agent

**Acuan PRD:** 2.1, 3.1–3.3, 4.1, 4.2

## Acceptance criteria

- [ ] `medtui` membuka tiga panel di terminal 80x24 sesuai wireframe layar 1.
- [ ] `Tab` dan `Shift+Tab` memindahkan fokus; panel aktif memakai border tebal dan baris tombol ikut berubah.
- [ ] `q` dan `Ctrl+C` menutup aplikasi dan memulihkan terminal.
- [ ] Panic yang disengaja dalam tes memulihkan raw mode, layar alternatif, dan kursor.
- [ ] Di bawah 80x24 muncul pesan seperti wireframe layar 9, `q` tetap berfungsi, dan tampilan kembali setelah jendela diperbesar.
- [ ] Satu tekanan tombol di Windows hanya diproses sekali.
- [ ] UI loop dan worker berkomunikasi lewat channel; tidak ada I/O berat di thread UI.
- [ ] CI menjalankan build, tes, format, dan lint di Windows, macOS, dan Linux.
