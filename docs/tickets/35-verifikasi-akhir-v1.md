# 35: Verifikasi akhir v1.0

**Yang dibangun:** Semua metrik sukses di PRD 1.5 diukur di ketiga OS, dan hasilnya tercatat sebagai dasar keputusan rilis.

**Menunggu:** [05 Deteksi macet dan hasil terpotong](05-deteksi-macet-dan-terpotong.md), [07 Metadata di panel File](07-metadata-di-panel-file.md), [14 Layar bantuan](14-layar-bantuan.md), [17 Format gambar lainnya](17-format-gambar-lainnya.md), [18 Ubah ukuran gambar](18-ubah-ukuran-gambar.md), [19 ICO multi-ukuran](19-ico-multi-ukuran.md), [20 Seleksi campuran](20-seleksi-campuran.md), [28 Log dan terminal lebar](28-log-dan-terminal-lebar.md), [29 Benchmark preset AV1](29-benchmark-preset-av1.md), [34 Dokumentasi pengguna](34-dokumentasi-pengguna.md)

**Status:** ready-for-agent

**Acuan PRD:** 1.5, 3.3, 7

## Acceptance criteria

- [ ] Setiap metrik di PRD 1.5 punya hasil ukur, metode, dan OS yang dipakai.
- [ ] Latensi input p95 di bawah 50 ms saat encoding 4K.
- [ ] Tidak ada FFmpeg tertinggal setelah `q`, `Ctrl+C`, atau terminal ditutup di ketiga OS.
- [ ] Hash file asal sama sebelum dan sesudah seluruh skenario uji.
- [ ] Semua kombinasi valid di matriks 2.3.2 berhasil pada set media uji.
- [ ] Koneksi jaringan yang tercatat hanya untuk unduhan FFmpeg.
- [ ] Metrik yang tidak tercapai dicatat sebagai tiket baru, bukan dilonggarkan diam-diam.
