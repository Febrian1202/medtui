# 05: Deteksi macet dan hasil terpotong

**Yang dibangun:** Encoding yang macet dihentikan dengan pesan yang jelas, dan hasil dari file sumber yang terpotong diberi peringatan alih-alih terlihat sukses.

**Menunggu:** [04 Penghentian proses yang aman](04-penghentian-proses-aman.md)

**Status:** ready-for-agent

**Acuan PRD:** 2.5.3, 2.5.4

## Acceptance criteria

- [ ] Job dihentikan dan ditandai Gagal jika `out_time_us` tidak bertambah dan file `.part` tidak berubah selama 120 detik.
- [ ] Baris progress yang terus muncul saat input macet tidak dianggap sebagai kemajuan.
- [ ] Tahap `+faststart` pada MP4 besar menampilkan "Menyelesaikan file" dan tidak ditandai Gagal.
- [ ] FFmpeg yang menulis error fatal tetapi tidak keluar dihentikan setelah 10 detik.
- [ ] Batas waktu bisa dipersingkat dalam tes.
- [ ] Output yang lebih pendek lebih dari 2% dan lebih dari 1 detik tetap disimpan dengan peringatan durasi; pemeriksaan dilewati jika durasi sumber `N/A`.
- [ ] Keandalan ukuran dan waktu modifikasi `.part` selama ditulis sudah diuji di Windows, dan hasilnya dicatat di tiket ini.
