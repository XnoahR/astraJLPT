# ROADMAP

Fase yang sedang dikerjakan dan statusnya. Detail tiap fitur ada di `docs/PRD/`; riwayat perubahan ada di [CHANGELOG.md](CHANGELOG.md).

**Fase aktif: 1, Progres JLPT tersimpan.**

| Fase | Isi | PRD | Status |
|---|---|---|---|
| — | Eksperimen awal: backend, login, AI, bot, halaman soal sendiri | — | selesai, sebagian dibuang |
| 0 | Fondasi: reader lama disajikan Rust, login, widget akun, i18n ID/EN | [001](../PRD/001-fondasi.md) | selesai |
| 1 | Progres JLPT tersimpan dan halaman Progres | [002](../PRD/002-progres.md) | berikutnya |
| 2 | Flashcard FSRS, deck dummy, mining via AnkiConnect | [003](../PRD/003-flashcard-anki.md) | belum mulai (PRD draf) |
| 3 | AI: penjelasan dari reader, tutor, analisis | [004](../PRD/004-ai.md) | belum mulai |
| — | Deploy ke VPS (Caddy + systemd) | — | setelah Fase 1 |

## Disiapkan, belum dikerjakan

- Role Discord otomatis berdasarkan level atau pencapaian.
- Level / XP.
- Leaderboard (berbasis level, penyelesaian, dan nilai).

## Ditunda

- Soal buatan AI.

## Dari eksperimen awal

| Bagian | Nasib |
|---|---|
| `astra-core` (config, loader editorial, html→teks) | dipakai |
| `astra-db` users, sessions, settings, llm_log | dipakai |
| `astra-db` attempts/stats | disesuaikan dengan format progres reader lama (Fase 1) |
| `astra-llm` (provider, enkripsi key, prompt) | dipakai |
| `astra-web` auth, admin | dipakai |
| `astra-web` API attempt/penilaian/leaderboard/explain | dikeluarkan dari router di Fase 0; explain dibangun ulang di Fase 3 di atas data progres |
| `astra-web` halaman unit, leaderboard, profil, CSS baru | dibuang di Fase 0 |
| `astra-bot` | disimpan, diaktifkan setelah Fase 1 |
