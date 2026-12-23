# 02: Kompres satu video tanpa TUI

**Yang dibangun:** `medtui --preset fast-1080p a.mp4` mengompres satu video memakai FFmpeg dari `PATH`, menampilkan progress, dan menyimpan hasil di samping file asal tanpa pernah mengubah file asal. Metadata dibaca dengan `ffprobe`.

**Menunggu:** [01 Kerangka aplikasi](01-kerangka-aplikasi.md)

**Status:** ready-for-agent

**Acuan PRD:** 2.1.1, 2.3.3, 2.3.4, 2.3.6, 2.5.2, 2.5.3

## Acceptance criteria

- [ ] Hasilnya MP4 H.264 `yuv420p` dan AAC sesuai preset Fast 1080p, dengan argumen wajib di PRD 2.3.6.
- [ ] Video 640x360 tetap 640x360; video portrait 2160x3840 menjadi 1080x1920; video berdimensi ganjil dan 4:4:4 berhasil diproses.
- [ ] Audio AC-3 `5.1(side)` menghasilkan AAC dengan layout yang dikenali.
- [ ] Output ditulis ke `<nama_output>.medtui-<pid>.part`, lalu di-rename hanya setelah FFmpeg sukses. Job yang gagal menghapus file `.part` miliknya.
- [ ] Hasil bernama `<nama_asli>_converted.<ext>`; jika nama sudah dipakai, nomor ditambahkan. File asal tidak berubah.
- [ ] Nama file dengan spasi, Unicode, dan awalan `-` berhasil diproses.
- [ ] `stdout` hanya berisi path hasil; progress, peringatan, dan error ada di `stderr`.
- [ ] Exit code 0, 1, dan 2 sesuai PRD 2.1.1; tanpa FFmpeg, program berhenti dengan petunjuk dan tidak mengunduh apa pun.
- [ ] `--output-dir` menyimpan hasil ke folder yang diberikan.
- [ ] File gambar ditolak dengan pesan bahwa mode ini hanya untuk video.
- [ ] Parser progress dan builder argumen punya unit test, termasuk nilai `N/A`.
