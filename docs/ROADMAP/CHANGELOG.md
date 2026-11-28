# CHANGELOG

Catatan perubahan fitur dan keputusan, terbaru di atas. Setiap entri menyebut PRD yang terkait.

Format:

```markdown
## YYYY-MM-DD
- **[PRD NNN] Jenis:** apa yang berubah dan kenapa.
```

Jenis: **Ditambah** · **Diubah** · **Dihapus** · **Diperbaiki** · **Keputusan**.

## 2026-11-28

- **[PRD 000] Keputusan:** struktur dokumen dibuat (`BRIEF.md`, `AGENT.md`, `docs/PRD/`, `docs/ROADMAP/`). Isi `docs/PREDEV.md` dipindah ke PRD 000–004 dan roadmap.
- **[PRD 003] Keputusan:** Hachidori dicatat sebagai pengganti Yomitan (kamus popup). Mining memakai preset note type Kiku, Lapis, Senren.
- **[PRD 001] Keputusan:** UI reader lama ikut diterjemahkan; default bahasa Indonesia, bisa diganti ke Inggris.
- **[PRD 003] Keputusan:** mining via AnkiConnect jadi prioritas Fase 2.
- **[PRD 000] Keputusan:** pre-dev disepakati. Reader astraJLPT tetap jadi UI utama; level/XP dan leaderboard ditunda; soal buatan AI di-pause; target pengguna pelajar JLPT dan komunitas Philia Space.
- **[PRD 004] Diperbaiki:** API key AI ikut terkirim ke provider baru saat admin mengganti provider. Sekarang key terikat ke provider + base URL tempat key itu dimasukkan.
- **[PRD 000] Ditambah:** eksperimen awal: workspace Rust (core, db, llm, web, bot), login Discord dan dev, penilaian di server, leaderboard, pengaturan AI admin, bot Discord. Halaman soal dan tampilannya dinilai kurang baik dan akan dibuang di Fase 0.
