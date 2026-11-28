# AGENT.md

Panduan untuk AI (dan manusia) yang mengembangkan AstraRust.

## Proyek ini apa

AstraRust adalah server Rust yang **menambahkan** fitur di atas situs latihan JLPT astraJLPT: akun Discord, progres tersimpan, flashcard/mining ke Anki, dan tutor AI. Pengguna utamanya pelajar JLPT dan komunitas Discord **Philia Space** (belajar bahasa Jepang lewat immersion dan metode tradisional).

## Baca dulu, sesuai urutan

1. `BRIEF.md`: hierarki folder dan letak tiap fitur.
2. `docs/ROADMAP/README.md`: fase yang sedang dikerjakan dan statusnya.
3. `docs/PRD/`: kebutuhan fitur yang akan kamu sentuh, terutama `000-produk.md`.

Kerjakan hanya fase yang sedang aktif di roadmap. Fitur yang berstatus ditunda jangan dikerjakan tanpa persetujuan.

## Aturan yang tidak boleh dilanggar

- **Jangan mengubah `../astraJLPT-Editorial/`.** File di sana terikat hash (`verify.py`). AstraRust hanya membaca `editorial-json/` dan menyajikan `astraJLPT/`. Tambahan seperti widget, terjemahan, atau sinkronisasi disuntikkan server saat menyajikan halaman.
- **Reader astraJLPT adalah UI utama.** Jangan membuat ulang UI latihan. Halaman baru memakai CSS, font, dan palet reader lama.
- **Ramah kamus popup.** Teks soal harus tetap berupa teks HTML yang bisa di-hover dan diseleksi oleh Yomitan atau Hachidori. Jangan menutupinya dengan overlay, canvas, atau gambar.
- **Semua teks UI lewat i18n.** Default bahasa Indonesia, bisa diganti ke Inggris. Jangan menulis teks UI langsung di template atau JS tanpa entri ID dan EN.
- **Tanpa login tetap berfungsi.** Login hanya menambah fitur.
- **API key AI tidak pernah dikirim ke browser atau ditulis ke log.** Key disimpan terenkripsi dan terikat ke provider + base URL tempat key itu dimasukkan (`astra-llm/src/settings.rs`). Jangan melonggarkan aturan ini.
- **Konten editorial dianggap tepercaya.** Nilai `{ "html": ... }` dirender apa adanya, sedangkan string biasa di-escape. Perbedaan dua bentuk ini harus dipertahankan.
- **Soal buatan AI sedang di-pause.** Jangan menambahkannya.

## Konvensi kode

- Arah ketergantungan crate: `astra-core` ← `astra-db` ← `astra-llm` ← `astra-web`, dan `astra-bot` memakai `astra-core` + `astra-db`. Jangan membalik arah ini.
- SQL hanya ada di `astra-db`. Skema diubah lewat file migrasi **baru** di `crates/astra-db/migrations/`; migrasi lama jangan diedit.
- Panggilan ke provider AI hanya lewat `astra-llm`. Anthropic dipanggil dengan HTTP biasa ke `/v1/messages` (`anthropic-version: 2026-10-21`); model default `claude-opus-5-5`. Admin memilih provider dan model lewat `/admin`, bukan lewat kode.
- Error di `astra-web` memakai `AppError` (`src/error.rs`); pesan untuk user ditulis dalam bahasa user lewat i18n.
- Kode, nama, dan komentar ditulis dalam bahasa Inggris. Dokumen di `docs/`, `BRIEF.md`, dan `AGENT.md` ditulis dalam bahasa Indonesia.
- Setiap perubahan perilaku disertai tes. Tes DB memakai `astra_db::connect_memory()`.
- Path HTTP baru harus berada di bawah `/_astra/`, `/auth/`, `/api/`, `/me/`, `/jlpt`, `/latihan`, atau `/admin`. Path lain jatuh ke reader (`src/site.rs`). Pengecualian: `/` adalah menu awal AstraRust; katalog reader tetap di `/index.html`.
- Mode belajar baru masuk ke menu awal lewat `MENU` di `src/routes/home.rs` (lihat PRD 006).
- Fitur baru dibuat MVC: model di `astra-db`/`astra-core`, controller di `src/routes/`, view Askama di `templates/`. Halaman berbentuk paper memakai `reader_base.html` dan kelas CSS reader (`.paper`, `.question`, `.options-grid`, ...).

## Terjemahan

- Teks AstraRust sendiri: tambahkan key di `crates/astra-web/i18n/app.json` dengan `id` dan `en`. Pakai `tr("key")` di Rust, `chrome.tr.t("key")` di template, atau key `widget.*` lewat `T('key')` di `astra.js`. Tes `every_used_key_exists` gagal kalau ada key yang hilang.
- Teks UI reader lama: tambahkan ke `crates/astra-web/i18n/reader.id.json` (`exact`, atau `patterns` untuk teks yang mengandung angka). Teks di dalam `.paper` hanya diterjemahkan kalau terdaftar di `paper`.
- Tes `js-tests/coverage.test.cjs` membaca semua HTML reader asli dan gagal kalau ada teks UI yang belum diterjemahkan. Teks yang dibuat `app.js` saat berjalan tidak ada di HTML; tambahkan contohnya ke `js-tests/i18n.test.cjs`.
- Jangan pernah mengubah teks soal. Mode ID dan EN harus menghasilkan teks `.paper` yang sama.

## Perintah

Jalankan dari folder `AstraRust/`:

```sh
cargo build --workspace
cargo test --workspace          # termasuk tes JS lewat Node (dilewati kalau node tidak ada)
node --test crates/astra-web/js-tests/*.test.cjs   # tes JS saja
cargo run -p astra-web          # http://127.0.0.1:8787, butuh .env (salin dari .env.example)
cargo run -p astra-bot          # butuh DISCORD_BOT_TOKEN
```

Server dimatikan dengan `kill $(pgrep -x astra-web)`. Jangan pakai `pkill -f astra-web`, karena pola itu juga cocok dengan shell yang menjalankan perintahnya sendiri.

Catatan lingkungan: folder ini ada di drive NTFS (`fuseblk`). Mode file Unix (misalnya `chmod 600`) diabaikan, dan build lebih lambat daripada di ext4.

## Progres

- Penilaian progres memakai indeks reader (`astra-core/src/reader.rs`), bukan editorial-json, supaya angkanya sama dengan yang tampil di reader.
- Aturan sinkronisasi dan konflik ada di `docs/PRD/002-progres.md`, `assets/progress.js`, dan `astra-db/src/progress.rs`. Kalau mengubah salah satunya, jalankan tes browser (`e2e/run.sh`): beberapa bug konflik hanya muncul di browser sungguhan.

## Mode JLPT

- Bank soal di-import sekali dari LyraPhi (`astra-import lyraphi`); perbaikan data dilakukan di importer, lalu import dijalankan ulang (aman diulang).
- Kunci jawaban tidak boleh ada di halaman ujian sebelum dikumpulkan; tes `e2e/jlpt.test.cjs` memeriksanya.
- Halaman berbentuk paper memakai perabot reader (`src/reader_chrome.rs`: stylesheet, panel pengaturan, `app.js`) yang diambil dari halaman paper reader saat server mulai. Jangan menyalin markup reader ke template; `app.js` berjalan tanpa data paper, dan `exam.js` mencegat event jawaban di `window` supaya `app.js` tidak menilainya.

## Latihan Kotoba dan Bunpou

- Deck Philia Space diimpor dari ekspor `.apkg` (`astra-import philia`, default `~/Immersion/Anki`). Data dirapikan di importer (`philia.rs`), bukan di database; import aman diulang.
- Kartu disimpan sebagai JSON `astra_core::deck::Card`; soal kuis dibuat di `astra_core::deck::quiz`. Jenis soal baru ditambahkan di sana.
- Kuis latihan boleh mengirim kunci jawaban ke browser (bukan ujian); yang dicatat hanya jawaban pertama per kartu.

## Media

- URL audio/gambar selalu lewat `site::media_url("deck" | "bank", path)`; jangan menulis `/latihan/media/` atau `/jlpt/media/` langsung. Dengan bucket S3 terkonfigurasi hasilnya URL bucket (PRD 008).
- Kredensial S3 hanya di `.env`, tidak pernah di-commit.

## Tes browser

`e2e/` berisi tes Playwright yang membuka reader sungguhan (lihat `e2e/README.md`). Jalankan setelah mengubah penyisipan, terjemahan, widget, atau sinkronisasi.

## Git dan rilis

- Repo: `XnoahR/astraJLPT` (publik). Nama produk astraJLPT; nama crate `astra-*` tetap.
- `dev` = branch kerja (default di GitHub). `main` = rilis; VPS mengambil dari `main`. Gabungkan `dev` → `main` hanya saat siap deploy.
- Commit ke `dev`. Push dan merge ke `main` hanya atas permintaan pemilik repo.
- Jangan pernah meng-commit `.env`, `data/`, database, atau key. Karena repo publik, nilai rahasia tidak boleh muncul di kode, tes, maupun dokumen.

## Saat mengubah fitur

1. Perbarui PRD fitur itu di `docs/PRD/`, termasuk bagian *Riwayat* di bawahnya.
2. Tambahkan entri di `docs/ROADMAP/CHANGELOG.md`.
3. Kalau letak file atau fitur berubah, perbarui `BRIEF.md`.
4. Kalau status fase berubah, perbarui `docs/ROADMAP/README.md`.

Kalau keputusan produk belum jelas (misalnya desain, alur, atau cakupan), tanyakan ke pemilik proyek dulu. Jangan memutuskan sendiri lalu langsung membangun.
