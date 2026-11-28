# CHANGELOG

Catatan perubahan fitur dan keputusan, terbaru di atas. Setiap entri menyebut PRD yang terkait.

Format:

```markdown
## YYYY-MM-DD
- **[PRD NNN] Jenis:** apa yang berubah dan kenapa.
```

Jenis: **Ditambah** · **Diubah** · **Dihapus** · **Diperbaiki** · **Keputusan**.

## 2026-11-28

- **[PRD 001] Ditambah:** Fase 0 selesai. Reader astraJLPT disajikan di `/` oleh server Rust dengan snippet yang disisipkan (config, widget akun, terjemahan). UI reader diterjemahkan ke bahasa Indonesia di browser, dengan tombol ID/EN di topbar; pilihan bahasa disimpan di cookie dan di akun. Login Discord/dev mengembalikan user ke halaman asal. Halaman admin dan dev login memakai gaya reader.
- **[PRD 001] Dihapus:** halaman soal, leaderboard, dan profil buatan eksperimen, beserta endpoint API-nya (attempt, penilaian, leaderboard, explain). Logika di `astra-db`/`astra-llm` tetap ada untuk Fase 1 dan 3.
- **[PRD 004] Diubah:** pesan error AI dan validasi admin dipindah dari teks Indonesia di `astra-llm` ke error bertipe yang diterjemahkan oleh `astra-web`.
- **[PRD 000] Keputusan:** struktur dokumen dibuat (`BRIEF.md`, `AGENT.md`, `docs/PRD/`, `docs/ROADMAP/`). Isi `docs/PREDEV.md` dipindah ke PRD 000–004 dan roadmap.
- **[PRD 003] Keputusan:** Hachidori dicatat sebagai pengganti Yomitan (kamus popup). Mining memakai preset note type Kiku, Lapis, Senren.
- **[PRD 001] Keputusan:** UI reader lama ikut diterjemahkan; default bahasa Indonesia, bisa diganti ke Inggris.
- **[PRD 003] Keputusan:** mining via AnkiConnect jadi prioritas Fase 2.
- **[PRD 000] Keputusan:** pre-dev disepakati. Reader astraJLPT tetap jadi UI utama; level/XP dan leaderboard ditunda; soal buatan AI di-pause; target pengguna pelajar JLPT dan komunitas Philia Space.
- **[PRD 004] Diperbaiki:** API key AI ikut terkirim ke provider baru saat admin mengganti provider. Sekarang key terikat ke provider + base URL tempat key itu dimasukkan.
- **[PRD 000] Ditambah:** eksperimen awal: workspace Rust (core, db, llm, web, bot), login Discord dan dev, penilaian di server, leaderboard, pengaturan AI admin, bot Discord. Halaman soal dan tampilannya dinilai kurang baik dan akan dibuang di Fase 0.
