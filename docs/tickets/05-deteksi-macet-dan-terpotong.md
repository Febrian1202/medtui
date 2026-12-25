# 05: Deteksi macet dan hasil terpotong

**Yang dibangun:** Encoding yang macet dihentikan dengan pesan yang jelas, dan hasil dari file sumber yang terpotong diberi peringatan alih-alih terlihat sukses.

**Menunggu:** [04 Penghentian proses yang aman](04-penghentian-proses-aman.md)

**Status:** done

**Acuan PRD:** 2.5.3, 2.5.4

## Acceptance criteria

- [x] Job dihentikan dan ditandai Gagal jika `out_time_us` tidak bertambah dan file `.part` tidak berubah selama 120 detik.
- [x] Baris progress yang terus muncul saat input macet tidak dianggap sebagai kemajuan.
- [x] Tahap `+faststart` pada MP4 besar menampilkan "Menyelesaikan file" dan tidak ditandai Gagal.
- [x] FFmpeg yang menulis error fatal tetapi tidak keluar dihentikan setelah 10 detik.
- [x] Batas waktu bisa dipersingkat dalam tes.
- [x] Output yang lebih pendek lebih dari 2% dan lebih dari 1 detik tetap disimpan dengan peringatan durasi; pemeriksaan dilewati jika durasi sumber `N/A`.
- [x] Keandalan ukuran dan waktu modifikasi `.part` selama ditulis sudah diuji di Windows, dan hasilnya dicatat di tiket ini.

## Catatan

- **Macet:** `an_encode_without_progress_fails_after_two_minutes` membekukan FFmpeg asli (`SIGSTOP`) dan memastikan medtui gagal setelah 120 detik tanpa sisa proses atau file. Tes ini ditandai `ignored`; jalankan dengan `cargo test --test stopping -- --ignored`.
- **Baris progress saat input macet:** `a_stalled_input_ends_the_encode_although_reports_keep_coming` memakai FFmpeg asli yang membaca pipe yang berhenti di tengah jalan.
- **Tahap akhir:** di Linux, MP4 216 MB di TUI berubah dari 88% ke "menyelesaikan file", lalu selesai. Tahap yang lebih lama dari 120 detik belum pernah dicoba; dasarnya adalah waktu modifikasi `.part` yang terus berubah selama tahap itu (lihat butir terakhir).
- **Error fatal:** diuji dengan skrip pengganti FFmpeg, karena FFmpeg 8.1.4 selalu keluar sendiri dalam percobaan dengan disk penuh dan input macet.
- **Batas waktu:** `Limits` di `src/video/watchdog.rs`.
- **Ukuran dan waktu modifikasi `.part`:** `writes_of_a_running_ffmpeg_show_up_right_away` memantau FFmpeg asli selagi file bertambah dan selagi ditulis ulang. Di Linux terlihat sekitar 70 ukuran dan 43 waktu yang berbeda dalam kurang dari satu detik. Di Windows tes yang sama lolos lewat CI ([run 51638663620](https://github.com/Febrian1202/medtui/actions/runs/51638663620)): minimal 5 ukuran dan 5 waktu yang berbeda terlihat selama `.part` ditulis. Angka persisnya tidak tercetak di log CI.
