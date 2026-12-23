# 22: H.265, AV1, dan MKV

**Yang dibangun:** Pengguna memilih H.265 atau AV1, dan MP4 atau MKV. Kombinasi yang tidak valid tidak bisa dipilih.

**Menunggu:** [12 Cari FFmpeg dan cek encoder](12-cari-ffmpeg-dan-cek-encoder.md), [21 Ubah opsi video](21-ubah-opsi-video.md)

**Status:** ready-for-agent

**Acuan PRD:** 2.3.1, 2.3.2, 2.3.6

## Acceptance criteria

- [ ] Semua kombinasi codec video dengan MP4 dan MKV menghasilkan file yang bisa di-decode tanpa error.
- [ ] Satu matriks kompatibilitas dipakai bersama oleh UI dan builder argumen.
- [ ] Mengganti container yang membuat pilihan tidak valid memindahkannya ke default, dan pengguna diberi tahu.
- [ ] Nama kecepatan dipetakan ke angka `libsvtav1` sesuai PRD 2.3.1.
- [ ] H.265 di MP4 memakai tag `hvc1`.
- [ ] Rentang dan default CRF mengikuti codec yang dipilih.
- [ ] Codec yang tidak tersedia di FFmpeg tampil nonaktif beserta alasannya.
