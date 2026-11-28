# ROADMAP

Fase yang sedang dikerjakan dan statusnya. Detail tiap fitur ada di `docs/PRD/`; riwayat perubahan ada di [CHANGELOG.md](CHANGELOG.md).

**Fase aktif: belum ada.** Fase 2 menunggu keputusan di PRD 003; Fase 3 (AI) dan deploy ke VPS bisa dimulai.

| Fase | Isi | PRD | Status |
|---|---|---|---|
| — | Eksperimen awal: backend, login, AI, bot, halaman soal sendiri | — | selesai, sebagian dibuang |
| 0 | Fondasi: reader lama disajikan Rust, login, widget akun, i18n ID/EN | [001](../PRD/001-fondasi.md) | selesai |
| 1 | Progres JLPT tersimpan dan halaman Progres | [002](../PRD/002-progres.md) | selesai |
| 2 | Flashcard FSRS, deck dummy, mining via AnkiConnect | [003](../PRD/003-flashcard-anki.md) | menunggu keputusan PRD |
| 3 | AI: penjelasan dari reader, tutor, analisis | [004](../PRD/004-ai.md) | belum mulai |
| 4 | Mode JLPT dari bank soal LyraPhi, UI astraJLPT, MVC, listening | [005](../PRD/005-mode-jlpt.md) | selesai |
| 4 | Menu awal | [006](../PRD/006-menu-awal.md) | selesai |
| 5 | Latihan Kotoba dan Bunpou dari deck Philia Space; Kanji menyusul | [007](../PRD/007-latihan-kotoba-bunpou.md) | selesai (Kanji menyusul) |
| 5 | Media di S3 | [008](../PRD/008-media-cloud.md) | siap, menunggu bucket |
| — | Deploy ke VPS (Caddy + systemd) di `astra.philiaspace.my.id`; LyraPhi dipensiunkan | [deploy/](../../deploy/README.md) | selesai |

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
| `astra-db` attempts/stats | tidak dipakai lagi; progres memakai `astra-db/src/progress.rs`. `stats` tetap dipakai bot sampai leaderboard dirancang ulang |
| `astra-llm` (provider, enkripsi key, prompt) | dipakai |
| `astra-web` auth, admin | dipakai |
| `astra-web` API attempt/penilaian/leaderboard/explain | dikeluarkan dari router di Fase 0; explain dibangun ulang di Fase 3 di atas data progres |
| `astra-web` halaman unit, leaderboard, profil, CSS baru | dibuang di Fase 0 |
| `astra-bot` | disimpan, diaktifkan setelah Fase 1 |
