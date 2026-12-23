# 20: Seleksi campuran

**Yang dibangun:** Pengguna menandai video dan gambar bersamaan, mengatur keduanya di satu panel, lalu menjalankan semuanya dengan satu `Enter`.

**Menunggu:** [16 Konversi gambar ke WebP](16-konversi-gambar-ke-webp.md)

**Status:** ready-for-agent

**Acuan PRD:** 2.5.1, 4.1

## Acceptance criteria

- [ ] Baris "Atur" muncul hanya jika kedua jenis ditandai, dan berpindah jenis dengan `←` / `→`, seperti wireframe layar 4.
- [ ] Pengaturan setiap jenis tidak hilang saat berpindah.
- [ ] Tanda `!` muncul di jenis yang punya peringatan.
- [ ] Satu `Enter` menjalankan semua file; gambar berjalan paralel dan video satu per satu.
- [ ] Tanpa FFmpeg, gambar tetap bisa diproses walaupun video menunggu atau ditolak.
- [ ] Ringkasan akhir mencakup kedua jenis.
