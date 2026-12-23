# 30: Konfigurasi dan preset kustom

**Yang dibangun:** Pengguna menyimpan preferensi dan preset sendiri di `config.toml`, yang berlaku di TUI dan mode headless.

**Menunggu:** [15 Pilih folder output](15-pilih-folder-output.md), [27 Lima preset bawaan](27-lima-preset-bawaan.md)

**Status:** ready-for-agent

**Acuan PRD:** 2.5.1, 2.5.3, 2.5.4, 6

## Acceptance criteria

- [ ] Folder output, batas job gambar, batas waktu macet, dan perilaku hasil yang lebih besar bisa diatur.
- [ ] Preset kustom muncul di TUI dan bisa dipakai lewat `--preset`.
- [ ] Tanpa `config.toml`, semua nilai default berlaku.
- [ ] Nilai atau kombinasi tidak valid menghasilkan pesan yang menyebut kunci dan alasannya, tanpa crash.
- [ ] Dengan opsi "buang hasil", hasil yang lebih besar dihapus dan file asal tidak disentuh.
