# 17: Format gambar lainnya

**Yang dibangun:** Gambar bisa dikonversi dari dan ke JPG, PNG, WebP, BMP, TIFF, dan GIF dengan aturan yang benar untuk setiap format.

**Menunggu:** [16 Konversi gambar ke WebP](16-konversi-gambar-ke-webp.md)

**Status:** ready-for-agent

**Acuan PRD:** 2.2

## Acceptance criteria

- [ ] Setiap pasangan format input dan output menghasilkan file yang bisa dibuka kembali; ICO sebagai input juga didukung.
- [ ] Kualitas JPG default 85.
- [ ] Sumber transparan ke JPG atau BMP diisi warna latar, default putih, dan pengguna diberi tahu.
- [ ] GIF animasi ke GIF mempertahankan semua frame dan durasinya.
- [ ] GIF atau WebP animasi ke format lain hanya memakai frame pertama, dengan peringatan sebelum mulai.
- [ ] Foto dengan orientasi EXIF 6 tampil tegak setelah dikonversi ke PNG.
- [ ] Profil ICC dipertahankan jika format tujuan mendukung.
- [ ] Opsi yang tampil hanya yang berlaku untuk format terpilih, seperti wireframe layar 3c.
