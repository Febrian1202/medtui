# 09: Antrean banyak video

**Yang dibangun:** Beberapa video diproses satu per satu dalam satu batch. Kegagalan satu file tidak menghentikan yang lain, dan ringkasan akhirnya jelas. Berlaku juga untuk mode headless.

**Menunggu:** [08 Kompres video dari TUI](08-kompres-video-dari-tui.md)

**Status:** done

**Acuan PRD:** 2.5.1, 2.5.3

## Acceptance criteria

- [x] Job video berjalan satu per satu dengan status Menunggu, Berjalan, Selesai, Gagal, atau Dibatalkan.
- [x] Satu file korup di tengah batch tidak menghentikan file lainnya.
- [x] Dua sumber dengan nama dasar sama menghasilkan dua output berbeda, dan nama dipesan saat job masuk antrean.
- [x] `c` membatalkan job yang disorot, atau video yang berjalan jika fokus ada di panel lain.
- [x] `C` membatalkan semua job setelah konfirmasi.
- [x] Ringkasan menampilkan jumlah berhasil, peringatan, dan gagal beserta penyebabnya, seperti wireframe layar 6.
- [x] Hasil yang lebih besar dari sumber disimpan dan ditandai, misalnya `+12%`.
- [x] Mode headless menerima banyak file, dan keluar dengan kode 1 jika ada yang gagal.

## Catatan

- **Bukti:** semua kriteria dijalankan di Linux dengan FFmpeg 8.1.4 asli. Alur TUI ada di `tests/compressing.rs`, mode headless di `tests/headless.rs`, dan sinyal di tengah batch di `tests/stopping.rs`. Tes worker dan headless juga berjalan di Windows dan macOS lewat CI, tetapi belum ada CI yang menjalankan kode ini.
- **Dikerjakan sebelum tiket 08 `done`,** dengan izin pemilik proyek. Yang kurang di tiket 08 hanya bukti dari macOS dan Windows.
- **Nama output:** dipesan oleh `ReservedNames` di `src/video/output.rs`, dan dilepas saat job selesai, gagal, atau dibatalkan.
- **Gambar yang ikut ditandai** masih menahan proses, sampai tiket 16 dan 20.
