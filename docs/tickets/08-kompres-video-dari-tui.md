# 08: Kompres video dari TUI

**Yang dibangun:** Pengguna memilih video, menekan `Enter`, memantau progress di Antrean, dan bisa membatalkannya. Pengaturan menampilkan preset Fast 1080p, yang nilainya belum bisa diubah.

**Menunggu:** [04 Penghentian proses yang aman](04-penghentian-proses-aman.md), [06 Jelajahi dan tandai file](06-jelajahi-dan-tandai-file.md)

**Status:** in-progress

**Acuan PRD:** 1.5, 2.5.2, 2.5.4, 3.3, 4.1, 4.2

## Acceptance criteria

- [x] Dari `medtui video.mp4`, encoding dimulai dengan paling banyak 3 tombol.
- [x] `Enter` di panel File tanpa tanda memakai file yang disorot.
- [x] Antrean menampilkan persentase, kecepatan, ETA, lalu ringkasan ukuran setelah selesai.
- [x] `c` membatalkan job: FFmpeg berhenti dan `.part` hilang.
- [x] `q` saat job aktif membuka dialog seperti wireframe layar 8; `n` dan `Esc` melanjutkan proses.
- [x] Panel Antrean membesar saat aktif, dan pilihan di panel lain tidak hilang.
- [ ] FFmpeg berjalan dengan prioritas lebih rendah daripada UI.
- [ ] Alur pilih, pantau, dan batal berhasil di Windows, macOS, dan Linux tanpa proses atau file tertinggal.

## Catatan

- Menggambar TUI bisa tertahan selama terminal menahan output (PRD 2.5.4). Penghentian FFmpeg saat aplikasi diminta berhenti tidak boleh menunggu thread UI.
- Dibuktikan di Linux dengan FFmpeg 8.1.4: alur lengkapnya di terminal sungguhan lewat `tests/compressing.rs`, sedangkan aturan tombol dan tampilan lewat unit test. Dari `medtui video.mp4`, encoding dimulai dengan satu tombol.
- Prioritas: di Linux FFmpeg berjalan dengan `nice` 10 dan medtui 0. Di Windows terbukti lewat CI ([run 51622118610](https://github.com/Febrian1202/medtui/actions/runs/51622118610)) dengan `children_have_a_lower_priority_than_medtui`. Di CI macOS tes itu gagal karena tesnya sendiri: `nice` tanpa argumen tidak mencetak angka di sana. Tesnya sudah diganti memakai `ps` dan menunggu CI berikutnya.
- Latensi tombol saat encoding 4K: 4,9 ms (p95, 300 kali tekan, build debug, load 12).
- Alur di macOS menunggu CI berikutnya, karena kegagalan di atas menghentikan `cargo test` sebelum `tests/compressing.rs` dijalankan. Tes terminal tidak berjalan di Windows, jadi alur di sana perlu dicoba langsung: pilih, pantau, batal dengan `c`, keluar dengan `q` lalu `y`, dan tutup jendela saat encoding, termasuk saat teks terseleksi di Console Host. Setelah itu pastikan tidak ada `ffmpeg.exe` dan `.part` yang tertinggal.
- Baru satu video sekali jalan. Jika beberapa video atau gambar ditandai, panel Pengaturan menjelaskan kenapa proses belum bisa dimulai. Antrean dikerjakan di tiket 09 dan gambar di tiket 16.
