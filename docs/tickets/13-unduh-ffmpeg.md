# 13: Unduh FFmpeg

**Yang dibangun:** Pengguna tanpa FFmpeg memulai video, menyetujui unduhan, lalu videonya diproses tanpa memasang apa pun secara manual.

**Menunggu:** [10 Wireframe tiga layar tersisa](10-wireframe-tiga-layar-tersisa.md), [11 Pilih sumber binary FFmpeg](11-pilih-sumber-ffmpeg.md), [12 Cari FFmpeg dan cek encoder](12-cari-ffmpeg-dan-cek-encoder.md)

**Status:** ready-for-agent

**Acuan PRD:** 2.4 butir 3–5, 3.3

## Acceptance criteria

- [ ] Dialog muncul saat memulai video tanpa FFmpeg, dan menampilkan versi, ukuran, sumber, lisensi, serta folder tujuan.
- [ ] Tidak ada koneksi jaringan sebelum pengguna memilih untuk mengunduh; ukuran di dialog berasal dari data yang dikunci bersama versi dan hash.
- [ ] Arsip diverifikasi dengan SHA-256 sebelum diekstrak; arsip dengan hash salah dihapus dan tidak pernah dijalankan.
- [ ] Unduhan menampilkan progress dan bisa dibatalkan tanpa meninggalkan instalasi setengah jadi.
- [ ] Aplikasi di folder read-only tetap bisa mengunduh ke folder data pengguna.
- [ ] `ffprobe` ikut terpasang jika ada di arsip.
- [ ] Setelah unduhan selesai, job yang tadi diminta langsung berjalan.
- [ ] Menolak unduhan tidak mengganggu fitur gambar.
- [ ] CI memeriksa secara berkala bahwa URL yang dikunci masih berfungsi.
