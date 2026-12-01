# BRIEF

Peta folder AstraRust dan letak tiap fitur. Untuk *apa* dan *kenapa*, lihat `docs/PRD/`; untuk urutan kerja, lihat `docs/ROADMAP/`.

Status: **aktif** = dipakai · **belum dipakai** = kodenya ada, belum terhubung ke UI · **rencana** = belum ada kodenya.

## Hierarki

```text
AstraRust/
├── AGENT.md                  panduan untuk AI yang mengembangkan proyek ini
├── CLAUDE.md                 mengimpor AGENT.md (dibaca otomatis oleh Claude Code)
├── BRIEF.md                  dokumen ini
├── README.md                 cara menjalankan
├── Cargo.toml                workspace Rust
├── .env.example              konfigurasi (salin ke .env)
├── docs/
│   ├── API.md                API publik untuk aplikasi lain (leaderboard)
│   ├── API-LLM.md            referensi API yang sama untuk LLM / coding agent (Inggris)
│   ├── PRD/                  kebutuhan produk per fitur
│   └── ROADMAP/              fase, status, dan catatan perubahan
├── e2e/                      tes browser (Playwright): reader, sinkronisasi progres
├── data/                     (dibuat saat jalan, diabaikan git) astra.db, secret.key, bank/ (aset bank soal)
└── crates/
    ├── astra-core/           config, indeks reader, loader editorial-json, html→teks; tanpa I/O jaringan
    ├── astra-db/             SQLite: semua query dan migrasi (migrations/)
    ├── astra-llm/            provider AI, enkripsi API key, prompt
    ├── astra-import/         import satu kali ke database (binary): bank soal LyraPhi
    ├── astra-web/            server HTTP (binary)
    │   ├── src/              Rust: routes/, site.rs, i18n.rs, session.rs, views.rs, ...
    │   ├── assets/           JS/CSS yang disuntikkan ke reader, disajikan di /_astra/
    │   ├── i18n/             app.json (teks AstraRust ID/EN), reader.id.json (terjemahan reader)
    │   ├── templates/        halaman AstraRust sendiri (Askama)
    │   ├── js-tests/         tes Node untuk engine terjemahan dan cakupannya
    │   └── tests/            tes integrasi Rust (termasuk menjalankan js-tests)
    └── astra-bot/            bot Discord (binary)
```

Arah ketergantungan: `astra-core` ← `astra-db` ← `astra-llm` ← `astra-web`; `astra-bot` memakai `astra-core` dan `astra-db`.

Sumber data di luar folder ini: `../astraJLPT-Editorial/` (`editorial-json/` untuk soal, `astraJLPT/` untuk reader). Hanya dibaca, tidak pernah diubah.

## Rute HTTP

| Path | Isi |
|---|---|
| `/` dan semua path lain | reader astraJLPT, dengan snippet AstraRust disisipkan (`src/site.rs`) |
| `/_astra/*` | aset AstraRust: `astra.js`, `astra.css`, `i18n.js`, `i18n/reader.id.js` |
| `/auth/*` | login Discord, dev login, logout |
| `/api/*` | endpoint JSON untuk script AstraRust |
| `/` | menu awal (MVC); katalog reader ada di `/index.html` |
| `/me/*` | halaman milik user yang login (`/me/progress`) |
| `/admin`, `/admin/llm/*` | admin: profil provider LLM, pengaturan umum, pemakaian |
| `/admin/raychi`, `/admin/raychi/*` | konsol superadmin: kelola user, riwayat pengerjaan (PRD 010, 011) |
| `/leaderboard`, `/leaderboard/*` | leaderboard (PRD 012) |
| `/jlpt`, `/jlpt/*` | mode JLPT (MVC); `/api/jlpt/*` untuk simpan jawaban |
| `/latihan`, `/latihan/*` | latihan: hub, Kotoba dan Bunpou (MVC); `/api/latihan/answer` untuk progres kuis |
| `/admin` | pengaturan AI |

Path baru AstraRust harus berada di bawah awalan-awalan ini supaya tidak bentrok dengan file reader.

## Letak fitur

### Reader dan penyisipan
| Fitur | Letak | Status |
|---|---|---|
| Menyajikan reader dari `astraJLPT/` + menyisipkan snippet sebelum `</head>` | `crates/astra-web/src/site.rs` | aktif |
| Config untuk browser (`window.AstraRust`) | `site::snippet` | aktif |

### Bahasa (i18n ID/EN)
| Fitur | Letak | Status |
|---|---|---|
| Bahasa per request (cookie `astra_lang`, default `id`), teks AstraRust | `crates/astra-web/src/i18n.rs`, `i18n/app.json` | aktif |
| Terjemahan UI reader lama di browser | `crates/astra-web/assets/i18n.js`, `i18n/reader.id.json` | aktif |
| Ganti bahasa (`POST /api/lang`) | `crates/astra-web/src/routes/api.rs` | aktif |
| Tes cakupan terjemahan terhadap HTML reader asli | `crates/astra-web/js-tests/` | aktif |

### Akun dan login
| Fitur | Letak | Status |
|---|---|---|
| Login Discord (OAuth2), dev login, logout, kembali ke halaman asal (`next`) | `crates/astra-web/src/routes/auth.rs` | aktif |
| Widget akun (bahasa, login, menu akun) di topbar reader | `crates/astra-web/assets/astra.js`, `astra.css` | aktif |
| Cookie sesi, extractor user/admin (admin = role `admin` atau `ASTRA_ADMIN_DISCORD_IDS`) | `crates/astra-web/src/session.rs` | aktif |
| Konsol superadmin: login password, sesi di memori, pembatasan login | `crates/astra-web/src/superadmin.rs`, `src/routes/superadmin.rs`, `templates/superadmin_*.html` | aktif |
| Hash password Argon2id; `astra-import admin-hash` | `crates/astra-core/src/password.rs`, `crates/astra-import/src/main.rs` | aktif |
| Role dan blokir user, daftar user untuk konsol | `crates/astra-db/src/users.rs`, migrasi `0008_user_role.sql` | aktif |
| Log aktivitas dan hitungan jawaban harian | `crates/astra-db/src/activity.rs`, migrasi `0009_activity.sql`; pencatat `crates/astra-web/src/track.rs` | aktif |
| Leaderboard (ujian per level, minggu ini, kartu hafal) | `crates/astra-db/src/leaderboard.rs`, `crates/astra-web/src/routes/leaderboard.rs`, `templates/leaderboard.html` | aktif |
| Waktu WIB (hari, awal minggu, jam) | `crates/astra-core/src/time.rs` | aktif |
| Gambar leaderboard (PNG, Noto Sans JP Bold) dan endpoint bot | `crates/astra-web/src/card.rs`, `src/routes/bot.rs`, `assets/fonts/` | aktif |
| Command `/leaderboard-astra` untuk bot Ayumi (dipasang di repo bot) | `contrib/ayumi/` | terpasang di `ArdyRun/Rust-Ayumu` |
| API publik leaderboard (JSON, tanpa key, cache dan batas per IP) | `crates/astra-web/src/routes/public.rs`, `src/public_api.rs`, `docs/API.md` | aktif |
| Tabel user (termasuk `lang`) dan sesi | `crates/astra-db/src/users.rs`, `sessions.rs` | aktif |
| Penolakan POST lintas situs | `crates/astra-web/src/routes/mod.rs` (`same_origin`) | aktif |

### Konten soal
| Fitur | Letak | Status |
|---|---|---|
| Memuat `editorial-json/` (unit, section, soal, blok bacaan) | `crates/astra-core/src/content.rs` | belum dipakai (Fase 1/3) |
| HTML → teks (untuk prompt AI) | `crates/astra-core/src/text.rs` | belum dipakai (Fase 3) |
| Penilaian berbasis editorial-json (eksperimen) | `crates/astra-core/src/grading.rs` | tidak dipakai (progres memakai indeks reader) |

### Progres dan nilai
| Fitur | Letak | Status |
|---|---|---|
| Indeks reader: unit, kunci penyimpanan, kunci jawaban, domain, binding; ringkasan record | `crates/astra-core/src/reader.rs` | aktif |
| Sinkronisasi `localStorage` reader ↔ server (browser) | `crates/astra-web/assets/progress.js` | aktif |
| Penyisipan progres server ke halaman paper | `crates/astra-web/src/site.rs` (`progress_config`) | aktif |
| Simpan progres, aturan konflik, riwayat (`POST /api/progress/{unit}`) | `crates/astra-web/src/routes/api.rs`, `crates/astra-db/src/progress.rs`, migrasi `0003_progress.sql` | aktif |
| Halaman Progres (`/me/progress`) | `crates/astra-web/src/routes/me.rs`, `templates/progress.html` | aktif |
| Nama level/paper/bagian yang dilokalkan | `crates/astra-web/src/labels.rs` | aktif |
| Attempt dan statistik eksperimen | `crates/astra-db/src/attempts.rs`, `stats.rs` | tidak dipakai web; `stats` dipakai bot |

### Bank soal dan mode JLPT
| Fitur | Letak | Status |
|---|---|---|
| Import bank soal LyraPhi + pembersihan + laporan | `crates/astra-import/src/lyraphi.rs`, `sqldump.rs` | aktif (`cargo run -p astra-import -- lyraphi`) |
| Deteksi kartu judul (GIF) | `crates/astra-import/src/cards.rs` | aktif |
| Tabel bank soal, pemilihan kandidat (tanpa soal bermasalah) | `crates/astra-db/src/bank.rs`, migrasi `0004_bank.sql` | aktif |
| Template ujian, pemilihan soal per unit, penilaian | `crates/astra-core/src/exam.rs` | aktif |
| Sesi ujian (termasuk tata letak `paper`/`focus`) | `crates/astra-db/src/exam.rs`, migrasi `0005_exam.sql`, `0007_exam_view.sql` | aktif |
| Menu awal (Latihan, Ujian; Flashcard dan Review segera) | `crates/astra-web/src/routes/home.rs`, `templates/menu.html` | aktif |
| Import deck Anki Philia Space (Kotoba, Bunpou) | `crates/astra-import/src/philia.rs` | aktif (`cargo run -p astra-import -- philia`) |
| Kartu belajar dan pembuat soal kuis | `crates/astra-core/src/deck.rs` | aktif |
| Tabel kartu dan progres per kartu | `crates/astra-db/src/deck.rs`, migrasi `0006_deck.sql` | aktif |
| Controller latihan (hub, bab, pelajari, kuis) | `crates/astra-web/src/routes/latihan.rs` | aktif |
| View latihan | `crates/astra-web/templates/latihan_*.html`, `study_base.html`, `menu.html` | aktif |
| Script pelajari dan kuis (romaji → kana) | `crates/astra-web/assets/practice.js` | aktif |
| Media deck (audio, klip anime) | Bucket S3 `deck/` (cadangan: `data/deck/` lewat `/latihan/media/`) | aktif |
| Backup database ke S3 (`backups/`, privat) | `crates/astra-import/src/backup.rs` (`astra-import db-backup`) | aktif |
| Deploy VPS (systemd, timer backup, Caddy, update) | `deploy/` | aktif |
| Upload media ke S3 | `crates/astra-import/src/media.rs` (`astra-import media-sync`) | aktif |
| URL media (bucket atau lokal) | `crates/astra-web/src/site.rs` (`media_url`) | aktif |
| Latihan Kanji | — | rencana (menunggu deck) |
| Controller mode JLPT (MVC) | `crates/astra-web/src/routes/jlpt.rs` | aktif |
| View mode JLPT | `crates/astra-web/templates/jlpt_*.html`, `reader_base.html` | aktif |
| Perabot reader (CSS, panel pengaturan, `app.js`) untuk halaman berbentuk paper | `crates/astra-web/src/reader_chrome.rs` | aktif |
| Script halaman ujian (simpan jawaban, timer, kumpulkan, tata letak per soal) | `crates/astra-web/assets/exam.js` | aktif |
| Tema Philia (ditambahkan ke daftar tema reader) | `crates/astra-web/assets/philia-theme.js`, aturan `[data-theme="philia_*"]` di `astra.css` | aktif |
| Aset (audio, gambar, transkrip) | `data/bank/`, disajikan di `/jlpt/media/` untuk user login | aktif |

### Flashcard dan Anki
| Fitur | Letak | Status |
|---|---|---|
| Review FSRS, deck dummy, mining via AnkiConnect | — | rencana (Fase 2) |

### AI
| Fitur | Letak | Status |
|---|---|---|
| Klien LLM: format Anthropic Messages, OpenAI Chat, OpenAI Responses; rantai cadangan; daftar model | `crates/astra-llm/src/provider.rs` | aktif (tes di admin) |
| Profil provider LLM (urutan, key terenkripsi per profil) dan preset | `crates/astra-llm/src/settings.rs`, `presets.rs` | aktif |
| Halaman admin provider LLM | `crates/astra-web/src/routes/admin.rs`, `templates/admin*.html` | aktif |
| Pengaturan admin, enkripsi API key | `crates/astra-llm/src/settings.rs`, `crypto.rs`; halaman `crates/astra-web/src/routes/admin.rs` | aktif |
| Prompt penjelasan soal, log + cache + kuota | `crates/astra-llm/src/explain.rs`, `crates/astra-db/src/llm_log.rs` | belum dipakai (Fase 3) |
| Endpoint penjelasan, tutor, analisis | — | rencana (Fase 3) |

### Discord
| Fitur | Letak | Status |
|---|---|---|
| Bot `/leaderboard`, `/profile` | `crates/astra-bot/src/main.rs` | belum dipakai |
| Role otomatis | — | disiapkan nanti |
