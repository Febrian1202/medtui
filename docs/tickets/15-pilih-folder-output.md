# 15: Pilih folder output

**Yang dibangun:** Pengguna menyimpan hasil ke folder selain folder asal lewat opsi "Simpan ke", sesuai wireframe yang disetujui.

**Menunggu:** [08 Kompres video dari TUI](08-kompres-video-dari-tui.md), [10 Wireframe tiga layar tersisa](10-wireframe-tiga-layar-tersisa.md)

**Status:** ready-for-agent

**Acuan PRD:** 2.5.3, 4.1

## Acceptance criteria

- [ ] Folder bisa dipilih dari TUI, dan pilihannya tampil di "Simpan ke".
- [ ] Output dan file `.part` ditulis ke folder itu, dengan aturan tabrakan nama yang sama.
- [ ] Folder tanpa izin tulis ditolak sebelum job dimulai, dengan pesan yang jelas.
- [ ] Membatalkan pemilihan mempertahankan nilai sebelumnya.
