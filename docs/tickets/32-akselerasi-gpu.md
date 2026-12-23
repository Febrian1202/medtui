# 32: Akselerasi GPU

**Yang dibangun:** Pengguna dengan GPU yang didukung bisa memilih encoder yang lebih cepat.

**Menunggu:** [22 H.265, AV1, dan MKV](22-h265-av1-dan-mkv.md)

**Status:** ready-for-agent

**Acuan PRD:** 2.3.8

## Acceptance criteria

- [ ] NVENC, QSV, dan VideoToolbox hanya ditawarkan setelah lolos uji encode singkat di mesin itu.
- [ ] Setiap encoder memakai pemetaan kualitasnya sendiri, bukan CRF.
- [ ] Default tetap encoder CPU.
- [ ] Encoder yang gagal di tengah proses menghasilkan pesan jelas.
- [ ] Hasil uji di perangkat keras asli dicatat; encoder yang belum diuji disebutkan.
