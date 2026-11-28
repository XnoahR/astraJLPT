# AstraRust

Server Rust yang menambahkan akun Discord, progres tersimpan, flashcard/mining ke Anki, dan tutor AI
di atas reader latihan JLPT [astraJLPT](../astraJLPT-Editorial), untuk pelajar JLPT dan komunitas Philia Space.

Data soal **tidak disalin**: server membaca `editorial-json/` dan menyajikan `astraJLPT/` langsung dari checkout
astraJLPT-Editorial (default `../astraJLPT-Editorial`).

| Dokumen | Isi |
|---|---|
| [BRIEF.md](BRIEF.md) | hierarki folder dan letak fitur |
| [AGENT.md](AGENT.md) | aturan dan konvensi untuk pengembangan (termasuk oleh AI) |
| [docs/PRD/](docs/PRD/) | kebutuhan produk per fitur |
| [docs/ROADMAP/](docs/ROADMAP/) | fase, status, dan catatan perubahan |

> Status: Fase 0 (reader lama + login + bahasa ID/EN) dan Fase 1 (progres tersimpan di akun) selesai. Lihat roadmap.

## Menjalankan di lokal

```sh
cp .env.example .env        # default-nya sudah bisa dipakai dengan dev login
cargo run -p astra-web      # http://127.0.0.1:8787
```

Jalankan dari folder `AstraRust/` supaya path relatif di `.env` benar. Database dan `secret.key`
dibuat di `data/` (diabaikan git).

Tanpa aplikasi Discord, pakai **Dev login** (`ASTRA_DEV_LOGIN=1`). Login sebagai `admin`
untuk membuka `/admin` (sesuai `ASTRA_ADMIN_DISCORD_IDS=dev:admin`).

### Login Discord

1. Buat aplikasi di <https://discord.com/developers/applications>.
2. OAuth2 → Redirects: tambahkan `http://127.0.0.1:8787/auth/discord/callback` (harus sama persis dengan `ASTRA_PUBLIC_URL`).
3. Isi `DISCORD_CLIENT_ID` dan `DISCORD_CLIENT_SECRET` di `.env`.
4. Tambahkan ID Discord kamu ke `ASTRA_ADMIN_DISCORD_IDS` (Discord → Settings → Advanced → Developer Mode → klik kanan profil → Copy User ID).

### Bot Discord

1. Di aplikasi yang sama: Bot → Reset Token → isi `DISCORD_BOT_TOKEN`.
2. OAuth2 → URL Generator: scope `bot` + `applications.commands`, lalu undang bot ke server.
3. Isi `DISCORD_GUILD_ID` supaya slash command langsung muncul (tanpa ini, registrasi global butuh sampai ~1 jam).
4. `cargo run -p astra-bot`, berjalan bersamaan dengan `astra-web` karena memakai database yang sama.

Command: `/leaderboard [level] [unit]` dan `/profile [user]`.

Opsional: `DISCORD_WEBHOOK_URL` membuat server mengumumkan setiap skor ranked ke channel.

### AI (admin)

Buka `/admin`, pilih provider, isi API key, lalu tekan **Tes koneksi**.

| Provider | Base URL | Model |
|---|---|---|
| Anthropic | kosong (`https://api.anthropic.com`) | kosong = `claude-opus-5-5` |
| OpenAI | `https://api.openai.com/v1` | wajib diisi |
| OpenRouter | `https://openrouter.ai/api/v1` | wajib diisi |
| Ollama (lokal, tanpa key) | `http://localhost:11434/v1` | mis. `llama3.1` |

- API key disimpan terenkripsi (ChaCha20-Poly1305) dengan `ASTRA_SECRET` atau `data/secret.key`.
  Kalau secret itu hilang atau berubah, key harus dimasukkan ulang.
- Key terikat pada provider + base URL tempat key itu dimasukkan. Kalau salah satunya diganti, key lama
  tidak dikirim ke tujuan baru.
- Penjelasan pertama untuk soal + pilihan + model yang sama di-cache dan dipakai bersama, tanpa mengurangi kuota.
- Batas harian per user diatur di admin; admin tidak kena batas.

## Bank soal (mode JLPT)

Import sekali dari LyraPhi (butuh folder `../Philia-Space/tools/migrate-ayumu/output` dan `../LyraPhi/public/assets`):

```sh
cargo run -p astra-import -- lyraphi
```

Aset disalin ke `data/bank/`, dan laporan kualitas ditulis ke `data/bank/import-report.json`. Aman dijalankan ulang.

## Tes

```sh
cargo test --workspace
```
