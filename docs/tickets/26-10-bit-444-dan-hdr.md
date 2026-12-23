# 26: 10-bit, 4:4:4, dan HDR

**Yang dibangun:** Sumber dengan format piksel tidak umum menghasilkan video yang bisa diputar luas, dan pengguna diperingatkan jika warna bisa berubah.

**Menunggu:** [25 Trek ganda dan subtitle](25-trek-ganda-dan-subtitle.md)

**Status:** ready-for-agent

**Acuan PRD:** 2.3.5, 2.3.6

## Acceptance criteria

- [ ] Semua output memakai 4:2:0: 8-bit untuk H.264, dan 10-bit untuk H.265 dan AV1 dari sumber 10-bit atau lebih.
- [ ] Sumber 4:2:2, 4:4:4, dan RGB berhasil diproses oleh semua codec.
- [ ] Sumber HDR ke H.264 menampilkan peringatan warna sebelum mulai.
- [ ] Sumber HDR ke H.265 dan AV1 mempertahankan 10-bit dan penanda warnanya.
