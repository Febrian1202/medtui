# 08: Kompres video dari TUI

**Yang dibangun:** Pengguna memilih video, menekan `Enter`, memantau progress di Antrean, dan bisa membatalkannya. Pengaturan menampilkan preset Fast 1080p, yang nilainya belum bisa diubah.

**Menunggu:** [04 Penghentian proses yang aman](04-penghentian-proses-aman.md), [06 Jelajahi dan tandai file](06-jelajahi-dan-tandai-file.md)

**Status:** ready-for-agent

**Acuan PRD:** 1.5, 2.5.2, 2.5.4, 3.3, 4.1, 4.2

## Acceptance criteria

- [ ] Dari `medtui video.mp4`, encoding dimulai dengan paling banyak 3 tombol.
- [ ] `Enter` di panel File tanpa tanda memakai file yang disorot.
- [ ] Antrean menampilkan persentase, kecepatan, ETA, lalu ringkasan ukuran setelah selesai.
- [ ] `c` membatalkan job: FFmpeg berhenti dan `.part` hilang.
- [ ] `q` saat job aktif membuka dialog seperti wireframe layar 8; `n` dan `Esc` melanjutkan proses.
- [ ] Panel Antrean membesar saat aktif, dan pilihan di panel lain tidak hilang.
- [ ] FFmpeg berjalan dengan prioritas lebih rendah daripada UI.
- [ ] Alur pilih, pantau, dan batal berhasil di Windows, macOS, dan Linux tanpa proses atau file tertinggal.

## Catatan

- Menggambar TUI bisa tertahan selama terminal menahan output (PRD 2.5.4). Penghentian FFmpeg saat aplikasi diminta berhenti tidak boleh menunggu thread UI.
