# `/leaderboard-astra` untuk bot Ayumi

Command Discord yang mengirim gambar top 10 leaderboard astraJLPT (PRD 012).
Gambarnya dibuat oleh astraJLPT (`GET /api/bot/leaderboard.png`); bot hanya
mengambil lalu mengirimnya.

Pilihan:
- `papan`: Ujian JLPT (bawaan), Minggu ini, atau Kartu hafal.
- `level`: N5–N1, khusus papan Ujian JLPT. Tanpa level, dipakai level yang paling banyak pesertanya.

## Pasang di kode bot (ayumi-rs)

1. Salin `leaderboard_astra.rs` ke `src/commands/`.
2. Di `src/commands/mod.rs` tambahkan:
   ```rust
   pub mod leaderboard_astra;
   ```
3. Di `src/main.rs`, di daftar `commands: vec![ ... ]`, tambahkan:
   ```rust
   commands::leaderboard_astra::leaderboard_astra(),
   ```

Tidak ada crate baru: command ini memakai `poise`, `reqwest`, dan `tracing` yang sudah dipakai bot.
Command terdaftar ke server Discord saat bot start, seperti command lainnya.

## `.env` bot

```
# Sama persis dengan ASTRA_BOT_TOKEN di .env astraJLPT (minimal 32 karakter).
ASTRA_BOT_TOKEN=...
# Opsional; bawaannya seperti ini (bot dan astraJLPT di VPS yang sama).
ASTRA_API_URL=http://127.0.0.1:8787
ASTRA_SITE_URL=https://astra.philiaspace.my.id
```

Token dibuat sekali, misalnya `openssl rand -hex 32`, lalu dimasukkan ke `.env` bot **dan** `.env` astraJLPT, kemudian keduanya di-restart. Tanpa token, endpoint astraJLPT menjawab 404 dan command membalas bahwa leaderboard belum diatur.

## Catatan

- Yang tampil hanya user yang tidak memilih "Sembunyikan saya" dan tidak diblokir, sama seperti halaman `/leaderboard`.
- `/exam`, `/profile`, dan `/jlpt_leaderboard` (`commands/ayumu_exam.rs`) memanggil API LyraPhi, yang sudah dimatikan sejak 2026-11-28.
