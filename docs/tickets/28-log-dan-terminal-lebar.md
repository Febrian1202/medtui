# 28: Log dan terminal lebar

**Yang dibangun:** `L` menampilkan log FFmpeg untuk job yang disorot, dan terminal lebar memakai ruang tambahannya.

**Menunggu:** [09 Antrean banyak video](09-antrean-banyak-video.md)

**Status:** ready-for-agent

**Acuan PRD:** 3.2, 4.1, 4.2

## Acceptance criteria

- [ ] `L` membuka dan menutup log milik job yang disorot, termasuk job yang sudah selesai atau gagal.
- [ ] 500 baris terakhir disimpan per job.
- [ ] Menggulir ke atas menghentikan ikut-otomatis; log baru tidak menarik posisi kembali.
- [ ] Karakter kontrol di log tidak merusak tampilan.
- [ ] Di 120x32, panel File menampilkan dimensi dan codec, dan log tampil di samping Antrean seperti wireframe layar 10.
- [ ] Di 80x24, log tetap bisa dibaca tanpa kehilangan posisi di Antrean.
- [ ] Mengubah ukuran jendela mempertahankan pilihan dan posisi.
