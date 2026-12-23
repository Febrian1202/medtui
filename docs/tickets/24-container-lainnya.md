# 24: MOV, WebM, 3GP, dan AVI

**Yang dibangun:** Pengguna memilih keenam container, dan seluruh matriks kompatibilitas teruji.

**Menunggu:** [23 Pilihan audio](23-pilihan-audio.md)

**Status:** ready-for-agent

**Acuan PRD:** 2.3.2, 2.3.6

## Acceptance criteria

- [ ] Semua kombinasi bertanda "Ya" di PRD 2.3.2 menghasilkan file yang bisa di-decode tanpa error, diuji otomatis per kombinasi.
- [ ] Kombinasi bertanda "Tidak" tidak bisa dipilih di UI.
- [ ] Aturan audio Copy per container sesuai tabel PRD.
- [ ] 3GP memakai H.264 baseline dan AAC.
- [ ] MOV memakai `+faststart`, dan H.265 di MOV memakai tag `hvc1`.
