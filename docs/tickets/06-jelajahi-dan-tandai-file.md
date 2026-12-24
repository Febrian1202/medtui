# 06: Jelajahi dan tandai file

**Yang dibangun:** Pengguna menjelajahi folder di panel File, memfilter gambar atau video, dan menandai beberapa file. `medtui <folder>` dan `medtui <file...>` langsung membuka tempat yang tepat.

**Menunggu:** [01 Kerangka aplikasi](01-kerangka-aplikasi.md)

**Status:** done

**Acuan PRD:** 2.1, 4.1, 4.2

## Acceptance criteria

- [x] Panah dan `j`/`k` memindahkan sorotan; `←`/`h` ke folder induk; `→`/`l` dan `Enter` masuk folder.
- [x] `Space` menandai file, dan jumlahnya tampil di border panel.
- [x] `f` berganti antara semua, gambar, dan video; file yang ditandai tetap tertandai.
- [x] `medtui <folder>` membuka folder itu; `medtui <file1> <file2>` menandai file tersebut dan memindahkan fokus ke Pengaturan.
- [x] Path yang tidak ada atau tidak didukung menghasilkan pesan jelas, dan file valid lainnya tetap dimuat.
- [x] Folder berisi 1.000 file tetap lancar dinavigasi.
- [x] Folder kosong atau tanpa izin baca menampilkan pesan, bukan crash.
- [x] Nama file yang panjang, berisi karakter lebar, atau berisi karakter kontrol tidak merusak tampilan.

## Catatan

- Dibuktikan di Linux: aturan tombol dan tampilan lewat unit test, dan alur lengkapnya di terminal sungguhan (PTY) lewat `tests/terminal.rs`. Tesnya juga lolos di CI macOS dan Windows ([run 51581147669](https://github.com/Febrian1202/medtui/actions/runs/51581147669)); tes PTY tidak berjalan di Windows. Di Windows 11, panel File, file dari baris perintah, dan folder tanpa izin dicoba langsung dan sesuai.
- Folder berisi 1.000 file: dari tombol ditekan sampai layar berubah butuh 0,78 ms (p95, 400 kali tekan, build release).
- File tersembunyi yang diberikan lewat baris perintah tetap ditandai dan dihitung, tetapi tidak tampil di daftar.
- Berpindah drive di Windows belum bisa dari panel File. Pakai `medtui D:\`.
