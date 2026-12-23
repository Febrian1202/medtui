# 23: Pilihan audio

**Yang dibangun:** Pengguna memilih AAC, Opus, Copy, atau Mute, dan audio surround diproses dengan benar.

**Menunggu:** [22 H.265, AV1, dan MKV](22-h265-av1-dan-mkv.md)

**Status:** ready-for-agent

**Acuan PRD:** 2.3.1, 2.3.2, 2.3.5, 2.3.6

## Acceptance criteria

- [ ] AAC, Opus, dan Mute berfungsi di MP4 dan MKV dengan semua bitrate di PRD.
- [ ] Copy hanya dijalankan untuk codec sumber yang diizinkan; selain itu audio di-encode ulang dan pengguna diberi tahu.
- [ ] AC-3 `5.1(side)`, quad, dan 2.1 berhasil di-encode ke AAC dan Opus dengan layout yang dikenali.
- [ ] Mono dan stereo tidak berubah layout.
- [ ] Filter layout tidak dipakai saat Copy.
