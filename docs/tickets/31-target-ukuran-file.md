# 31: Target ukuran file

**Yang dibangun:** Pengguna memasukkan ukuran maksimal, misalnya 25 MB, dan mendapat file yang tidak melebihinya lewat encoding dua tahap.

**Menunggu:** [22 H.265, AV1, dan MKV](22-h265-av1-dan-mkv.md)

**Status:** ready-for-agent

**Acuan PRD:** 2.3.7

## Acceptance criteria

- [ ] Hasil pada set media uji tidak melebihi target.
- [ ] Progress mencakup kedua tahap tanpa mundur.
- [ ] Jika bitrate terlalu rendah untuk resolusi terpilih, aplikasi menyarankan resolusi lebih kecil.
- [ ] Mode ini tidak tersedia untuk video berdurasi `N/A`, beserta alasannya.
- [ ] Membatalkan di tahap mana pun tidak meninggalkan file log dua tahap atau `.part`.
