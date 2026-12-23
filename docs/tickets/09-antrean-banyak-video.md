# 09: Antrean banyak video

**Yang dibangun:** Beberapa video diproses satu per satu dalam satu batch. Kegagalan satu file tidak menghentikan yang lain, dan ringkasan akhirnya jelas. Berlaku juga untuk mode headless.

**Menunggu:** [08 Kompres video dari TUI](08-kompres-video-dari-tui.md)

**Status:** ready-for-agent

**Acuan PRD:** 2.5.1, 2.5.3

## Acceptance criteria

- [ ] Job video berjalan satu per satu dengan status Menunggu, Berjalan, Selesai, Gagal, atau Dibatalkan.
- [ ] Satu file korup di tengah batch tidak menghentikan file lainnya.
- [ ] Dua sumber dengan nama dasar sama menghasilkan dua output berbeda, dan nama dipesan saat job masuk antrean.
- [ ] `c` membatalkan job yang disorot, atau video yang berjalan jika fokus ada di panel lain.
- [ ] `C` membatalkan semua job setelah konfirmasi.
- [ ] Ringkasan menampilkan jumlah berhasil, peringatan, dan gagal beserta penyebabnya, seperti wireframe layar 6.
- [ ] Hasil yang lebih besar dari sumber disimpan dan ditandai, misalnya `+12%`.
- [ ] Mode headless menerima banyak file, dan keluar dengan kode 1 jika ada yang gagal.
