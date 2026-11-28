# BRIEF

Peta folder AstraRust dan letak tiap fitur. Untuk *apa* dan *kenapa*, lihat `docs/PRD/`; untuk urutan kerja, lihat `docs/ROADMAP/`.

Status: **aktif** = dipakai · **dibuang di Fase 0** = sisa eksperimen awal · **rencana** = belum ada kodenya.

## Hierarki

```text
AstraRust/
├── AGENT.md                  panduan untuk AI yang mengembangkan proyek ini
├── BRIEF.md                  dokumen ini
├── README.md                 cara menjalankan
├── Cargo.toml                workspace Rust
├── .env.example              konfigurasi (salin ke .env)
├── docs/
│   ├── PRD/                  kebutuhan produk per fitur
│   └── ROADMAP/              fase, status, dan catatan perubahan
├── data/                     (dibuat saat jalan, diabaikan git) astra.db, secret.key
└── crates/
    ├── astra-core/           tanpa I/O jaringan; dipakai semua crate
    ├── astra-db/             SQLite: semua query dan migrasi
    ├── astra-llm/            provider AI dan prompt
    ├── astra-web/            server HTTP (binary)
    └── astra-bot/            bot Discord (binary)
```

Arah ketergantungan: `astra-core` ← `astra-db` ← `astra-llm` ← `astra-web`; `astra-bot` memakai `astra-core` dan `astra-db`.

Sumber data di luar folder ini: `../astraJLPT-Editorial/` (`editorial-json/` untuk soal, `astraJLPT/` untuk reader). Hanya dibaca, tidak pernah diubah.

## Letak fitur

### Konfigurasi
| Fitur | Letak | Status |
|---|---|---|
| Variabel lingkungan | `crates/astra-core/src/config.rs`, `.env.example` | aktif |

### Konten soal
| Fitur | Letak | Status |
|---|---|---|
| Memuat `editorial-json/` (unit, section, soal, blok bacaan) | `crates/astra-core/src/content.rs` | aktif |
| HTML → teks (untuk prompt AI), escape HTML | `crates/astra-core/src/text.rs` | aktif |
| Penilaian di server | `crates/astra-core/src/grading.rs` | aktif |
| Menyajikan reader astraJLPT lama | `crates/astra-web/src/routes/mod.rs` (`/site`) | aktif; jadi halaman utama di Fase 0 |

### Akun dan login
| Fitur | Letak | Status |
|---|---|---|
| Login Discord (OAuth2), dev login, logout | `crates/astra-web/src/routes/auth.rs` | aktif |
| Cookie sesi, extractor user/admin | `crates/astra-web/src/session.rs` | aktif |
| Tabel user dan sesi | `crates/astra-db/src/users.rs`, `sessions.rs` | aktif |
| Penolakan POST lintas situs | `crates/astra-web/src/routes/mod.rs` (`same_origin`) | aktif |
| Widget akun di reader lama | `crates/astra-web/` | rencana (Fase 0) |

### Bahasa (i18n ID/EN)
| Fitur | Letak | Status |
|---|---|---|
| Kamus terjemahan UI AstraRust dan reader lama | `crates/astra-web/` | rencana (Fase 0) |

### Progres dan nilai
| Fitur | Letak | Status |
|---|---|---|
| Attempt, jawaban, nilai | `crates/astra-db/src/attempts.rs`, migrasi `crates/astra-db/migrations/` | aktif; disesuaikan di Fase 1 |
| Statistik profil dan leaderboard | `crates/astra-db/src/stats.rs` | aktif; leaderboard ditunda |
| API mulai/kumpulkan attempt | `crates/astra-web/src/routes/api.rs` | aktif; disesuaikan di Fase 1 |
| Sinkronisasi `localStorage` reader ↔ server | `crates/astra-web/` | rencana (Fase 1) |

### Halaman eksperimen
| Fitur | Letak | Status |
|---|---|---|
| Daftar paper, halaman soal buatan sendiri, leaderboard, profil | `crates/astra-web/src/routes/pages.rs`, `src/views.rs`, `templates/`, `static/` | dibuang di Fase 0 |

### Flashcard dan Anki
| Fitur | Letak | Status |
|---|---|---|
| Review FSRS, deck dummy, mining via AnkiConnect | — | rencana (Fase 2) |

### AI
| Fitur | Letak | Status |
|---|---|---|
| Provider Anthropic dan OpenAI-compatible | `crates/astra-llm/src/provider.rs` | aktif |
| Pengaturan admin, enkripsi API key | `crates/astra-llm/src/settings.rs`, `crypto.rs`; halaman `crates/astra-web/src/routes/admin.rs` | aktif |
| Prompt penjelasan soal | `crates/astra-llm/src/explain.rs` | aktif |
| API penjelasan + kuota + cache | `crates/astra-web/src/routes/api.rs` (`explain`), `crates/astra-db/src/llm_log.rs` | aktif |
| Tutor, analisis kelemahan | — | rencana (Fase 3) |

### Discord
| Fitur | Letak | Status |
|---|---|---|
| Bot `/leaderboard`, `/profile` | `crates/astra-bot/src/main.rs` | aktif, belum dipakai |
| Webhook pengumuman skor | `crates/astra-web/src/routes/api.rs` (`announce`) | aktif, ditunda bersama leaderboard |
| Role otomatis | — | disiapkan nanti |
