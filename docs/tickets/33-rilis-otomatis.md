# 33: Rilis otomatis

**Yang dibangun:** Membuat git tag rilis menghasilkan binary dan installer untuk Windows, macOS, dan Linux. Akun, rahasia CI, dan pembuatan tag tetap dilakukan pemilik proyek.

**Menunggu:** [16 Konversi gambar ke WebP](16-konversi-gambar-ke-webp.md)

**Status:** ready-for-agent

**Acuan PRD:** 3.3, 5

## Acceptance criteria

- [ ] Semua target di PRD bagian 5 berhasil dibangun, termasuk kompilasi `libwebp`.
- [ ] Installer setiap OS memasang binary yang bisa dijalankan di mesin bersih.
- [ ] Rilis menyertakan checksum serta teks lisensi, termasuk milik `libwebp`.
- [ ] Binary FFmpeg tidak ditanam ke executable.
- [ ] `cargo audit` berjalan di CI.
- [ ] Alur diuji dengan rilis percobaan sebelum rilis pertama.
