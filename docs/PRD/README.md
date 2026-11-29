# PRD — Product Requirements

Satu file per fitur atau area produk. PRD menjelaskan **apa** yang dibangun dan **kenapa**; letak kodenya ada di `BRIEF.md`, dan urutan pengerjaannya ada di `docs/ROADMAP/`.

## Daftar

| No | PRD | Fase | Status |
|---|---|---|---|
| 000 | [Produk: tujuan, pengguna, prinsip](000-produk.md) | — | disepakati |
| 001 | [Fondasi: reader, login, i18n](001-fondasi.md) | 0 | selesai |
| 002 | [Progres JLPT tersimpan](002-progres.md) | 1 | selesai |
| 003 | [Flashcard & mining ke Anki](003-flashcard-anki.md) | 2 | draf |
| 004 | [AI: penjelasan, tutor, analisis](004-ai.md) | 3 | disepakati |
| 005 | [Mode JLPT (bank soal dari LyraPhi)](005-mode-jlpt.md) | 4 | selesai |
| 006 | [Menu awal](006-menu-awal.md) | 4 | selesai |
| 007 | [Latihan Kotoba dan Bunpou](007-latihan-kotoba-bunpou.md) | 5 | selesai (Kanji menyusul) |
| 008 | [Media di S3](008-media-cloud.md) | 5 | siap, menunggu bucket |
| 009 | [Tema Philia](009-tema-philia.md) | 5 | selesai |
| 010 | [Konsol superadmin (kelola user)](010-superadmin.md) | 5 | selesai |
| 011 | [Riwayat pengerjaan dan log aktivitas](011-riwayat-aktivitas.md) | 5 | selesai |
| 012 | [Leaderboard](012-leaderboard.md) | 5 | selesai |

Status: **draf** (masih ada pertanyaan terbuka) · **disepakati** (siap dikerjakan) · **dikerjakan** · **selesai** · **ditunda**.

## Aturan

- Fitur baru → file baru dengan nomor berikutnya, salin templat di bawah.
- Perubahan pada fitur yang sudah ada → ubah PRD-nya, lalu tambahkan baris di bagian *Riwayat* PRD itu dan entri di `docs/ROADMAP/CHANGELOG.md`.
- PRD tidak dihapus. Kalau dibatalkan, ubah statusnya menjadi **ditunda** atau **dibatalkan** beserta alasannya.

## Templat

```markdown
# NNN — Judul

Status: draf · Fase: N

## Latar belakang
Masalah apa yang diselesaikan, untuk siapa.

## Cakupan
- ...

## Di luar cakupan
- ...

## Kebutuhan
- ...

## Kriteria selesai
- ...

## Pertanyaan terbuka
1. ...

## Riwayat
| Tanggal | Perubahan |
|---|---|
| YYYY-MM-DD | Dibuat |
```
