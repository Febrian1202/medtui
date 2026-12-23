# 06: Jelajahi dan tandai file

**Yang dibangun:** Pengguna menjelajahi folder di panel File, memfilter gambar atau video, dan menandai beberapa file. `medtui <folder>` dan `medtui <file...>` langsung membuka tempat yang tepat.

**Menunggu:** [01 Kerangka aplikasi](01-kerangka-aplikasi.md)

**Status:** ready-for-agent

**Acuan PRD:** 2.1, 4.1, 4.2

## Acceptance criteria

- [ ] Panah dan `j`/`k` memindahkan sorotan; `←`/`h` ke folder induk; `→`/`l` dan `Enter` masuk folder.
- [ ] `Space` menandai file, dan jumlahnya tampil di border panel.
- [ ] `f` berganti antara semua, gambar, dan video; file yang ditandai tetap tertandai.
- [ ] `medtui <folder>` membuka folder itu; `medtui <file1> <file2>` menandai file tersebut dan memindahkan fokus ke Pengaturan.
- [ ] Path yang tidak ada atau tidak didukung menghasilkan pesan jelas, dan file valid lainnya tetap dimuat.
- [ ] Folder berisi 1.000 file tetap lancar dinavigasi.
- [ ] Folder kosong atau tanpa izin baca menampilkan pesan, bukan crash.
- [ ] Nama file yang panjang, berisi karakter lebar, atau berisi karakter kontrol tidak merusak tampilan.
