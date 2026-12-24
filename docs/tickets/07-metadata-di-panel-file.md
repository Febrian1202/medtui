# 07: Metadata di panel File

**Yang dibangun:** Panel File menampilkan ukuran dan durasi, serta detail lengkap file yang disorot di dua baris terbawah. Semuanya dimuat di latar belakang.

**Menunggu:** [03 Metadata tanpa ffprobe](03-metadata-tanpa-ffprobe.md), [06 Jelajahi dan tandai file](06-jelajahi-dan-tandai-file.md)

**Status:** done

**Acuan PRD:** 2.1, 4.1

## Acceptance criteria

- [x] Metadata dibaca hanya untuk file yang terlihat, lalu di-cache.
- [x] Navigasi tetap lancar di folder berisi 1.000 file selagi metadata dimuat.
- [x] Detail yang tampil selalu milik file yang sedang disorot, walaupun hasil lama datang terlambat.
- [x] Filter gambar mengganti kolom durasi dengan dimensi.
- [x] Tanpa FFmpeg, kolom metadata video berisi `-` dan tidak ada modal yang muncul.
- [x] File yang tidak terbaca menampilkan `-` tanpa menghentikan pemuatan file lain.

## Catatan

- Dibuktikan di Linux dengan FFmpeg 8.1.4: alur lengkapnya di terminal sungguhan lewat `tests/browsing.rs`, sedangkan isi kolom dan detail lewat unit test. Tampilannya sama dengan sketsa di PRD 4.1.
- Folder berisi 1.000 file, dengan `ffprobe` tiruan yang butuh 1 detik per file: dari tombol ditekan sampai layar berubah paling lama 12 ms (3 × 100 kali tekan, build debug). Hanya file yang sempat terlihat yang dibaca, masing-masing sekali.
- Kedua parser (tiket 03) sekarang juga membaca frame rate, HDR, dan rotasi. Klip HDR di set media uji sebelumnya tidak membawa tag HDR, karena opsi `-color_trc` di output tidak sampai ke file. Sekarang tag itu dipasang dengan filter `setparams`.
- Pembacaan yang dihentikan di tengah jalan, misalnya saat keluar, sekarang mematikan seluruh grup proses. Sebelumnya, `ffprobe` yang dijalankan lewat launcher bisa tertinggal. Ini juga berlaku saat job dibatalkan sebelum encoding mulai.
- Kriteria di atas tidak menyebut OS tertentu. Hasil dari CI macOS dan Windows belum ada, dan tes terminal tidak berjalan di Windows.
- Setelah FFmpeg diunduh dari aplikasi (tiket 13), metadata video perlu dibaca ulang. Untuk sekarang itu terjadi saat folder dibuka lagi.
