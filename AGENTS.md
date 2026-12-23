# medtui

TUI Rust untuk mengompres video dan mengonversi gambar secara lokal di Windows, macOS, dan Linux. Video diproses oleh FFmpeg sebagai proses terpisah.

## Sumber kebenaran

- `PRD.md`: perilaku produk. Baca bagian yang disebut di "Acuan PRD" pada tiket sebelum menulis kode. Untuk pekerjaan FFmpeg, selalu baca 2.3.5, 2.3.6, 2.5.3, dan 2.5.4: isinya jebakan yang sudah dibuktikan lewat tes dan tidak terlihat dari dokumentasi FFmpeg.
- `docs/tickets/README.md`: urutan kerja, status, dan cara mengerjakan tiket. Mulai dari sini saat memilih atau menyelesaikan pekerjaan.
- `docs/wireframe.figcraft`: acuan tampilan. Buka lewat MCP `figcraft`; tanpa MCP itu, pakai sketsa dan aturan di PRD 4.1.

Jika sumber-sumber ini bertentangan, atau perilaku yang dibutuhkan belum tertulis, tanyakan ke pemilik proyek. Setelah diputuskan, perbarui PRD di perubahan yang sama.

## Cara kerja

1. Kerjakan satu tiket per sesi, dari tiket yang semua "Menunggu"-nya sudah `done`.
2. Tulis tes yang gagal lebih dulu, lalu kode yang membuatnya lolos.
3. Buktikan setiap acceptance criteria dengan menjalankannya. Untuk FFmpeg, jalankan proses aslinya dengan klip dari `lavfi` dan periksa file hasilnya, karena exit code 0 tidak membuktikan hasilnya benar.
4. Laporkan kriteria yang belum terbukti, misalnya karena butuh OS lain, dan biarkan kotaknya kosong.

Commit, push, dan tag dibuat hanya saat pemilik proyek memintanya.

## Skills

Skill proyek ada di `.agents/skills/`; `.claude/skills/` berisi symlink ke sana. Tambahkan skill baru di `.agents/skills/`, buat symlink-nya, dan catat asalnya di `.agents/skills/SOURCES.md`.

- `rust-skills`: saat menulis atau meninjau kode Rust.
- `tui-design`: saat mengubah tampilan, fokus, atau input.
- `ratatui-knowledge-patch`: saat memakai API Ratatui. Cocokkan dengan dokumentasi versi yang dipakai proyek.
- `wireframe-spec`: saat merancang layar baru.

## Batasan tetap

- File asal pengguna hanya dibaca. Semua output ditulis lewat file `.part` milik aplikasi.
- Satu-satunya koneksi jaringan adalah untuk unduhan FFmpeg yang disetujui pengguna.
- Path diteruskan ke FFmpeg sebagai argumen `Command` terpisah, bukan lewat shell.
- FFmpeg tetap menjadi proses terpisah: tidak di-link dan tidak ditanam ke executable.
- Matriks codec dan container punya satu definisi, yang dipakai UI dan builder argumen.

## Bahasa

Teks UI, dokumen, dan tiket memakai bahasa Indonesia yang ringkas. Nama di kode, komentar, dan pesan commit memakai bahasa Inggris.
