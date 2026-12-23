# 07: Metadata di panel File

**Yang dibangun:** Panel File menampilkan ukuran dan durasi, serta detail lengkap file yang disorot di dua baris terbawah. Semuanya dimuat di latar belakang.

**Menunggu:** [03 Metadata tanpa ffprobe](03-metadata-tanpa-ffprobe.md), [06 Jelajahi dan tandai file](06-jelajahi-dan-tandai-file.md)

**Status:** ready-for-agent

**Acuan PRD:** 2.1, 4.1

## Acceptance criteria

- [ ] Metadata dibaca hanya untuk file yang terlihat, lalu di-cache.
- [ ] Navigasi tetap lancar di folder berisi 1.000 file selagi metadata dimuat.
- [ ] Detail yang tampil selalu milik file yang sedang disorot, walaupun hasil lama datang terlambat.
- [ ] Filter gambar mengganti kolom durasi dengan dimensi.
- [ ] Tanpa FFmpeg, kolom metadata video berisi `-` dan tidak ada modal yang muncul.
- [ ] File yang tidak terbaca menampilkan `-` tanpa menghentikan pemuatan file lain.
