# 16: Konversi gambar ke WebP

**Yang dibangun:** Pengguna menandai gambar JPG atau PNG dan mengubahnya ke WebP tanpa FFmpeg. Ini alur gambar pertama yang lengkap dari pemilihan sampai hasil.

**Menunggu:** [09 Antrean banyak video](09-antrean-banyak-video.md)

**Status:** ready-for-agent

**Acuan PRD:** 2.2, 2.5.1, 3.2

## Acceptance criteria

- [ ] JPG, PNG, dan WebP bisa diubah ke WebP lossy (default 90) atau lossless, dan hasilnya bisa dibuka kembali.
- [ ] Panel Pengaturan menampilkan opsi gambar seperti wireframe layar 3; kualitas bisa digeser atau diketik.
- [ ] Kualitas 50 menghasilkan file lebih kecil daripada kualitas 90 untuk foto yang sama.
- [ ] Gambar 333x207 tetap 333x207 tanpa garis warna di tepi.
- [ ] Orientasi EXIF diterapkan ke piksel, dan metadata EXIF tidak disalin.
- [ ] Foto dengan profil Display P3 tetap membawa profil itu; diuji dengan foto asli, bukan profil tiruan.
- [ ] Output di atas 16383 piksel per sisi ditolak sebelum mulai dengan saran resize.
- [ ] Job gambar berjalan paralel, maksimal 4 atau sejumlah core, dan bisa dibatalkan di antara tahap.
- [ ] Gambar yang terlalu besar untuk batas decode gagal dengan pesan jelas, tanpa menghabiskan memori.
- [ ] Semua ini berjalan di mesin tanpa FFmpeg.
