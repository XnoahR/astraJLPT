# CHANGELOG

Catatan perubahan fitur dan keputusan, terbaru di atas. Setiap entri menyebut PRD yang terkait.

Format:

```markdown
## YYYY-MM-DD
- **[PRD NNN] Jenis:** apa yang berubah dan kenapa.
```

Jenis: **Ditambah** · **Diubah** · **Dihapus** · **Diperbaiki** · **Keputusan**.

## 2026-12-01

- **[PRD 012] Ditambah:** API publik leaderboard `GET /api/public/leaderboard` untuk aplikasi komunitas (tracker JLPT): tanpa key, CORS terbuka, cache 60 detik, 60 permintaan/menit per IP, hanya nama dan avatar. Referensi di `docs/API.md`.

## 2026-11-29

- **[PRD 012] Ditambah:** gambar top 10 leaderboard untuk bot Discord (`/api/bot/leaderboard.png`, token `ASTRA_BOT_TOKEN`) dan command `/leaderboard-astra` untuk bot Ayumi di `contrib/ayumi/`.
- **[PRD 011] Ditambah:** riwayat pengerjaan di konsol superadmin: jawaban per soal paper (benar/salah, percobaan pertama), review ujian user, kartu latihan per kartu, dan log aktivitas (pelajari, kuis, paper, ujian, pembahasan) sejak hari ini.
- **[PRD 012] Ditambah:** leaderboard `/leaderboard` (menu 順位): nilai terbaik ujian JLPT per level, jawaban minggu ini (sejak Senin WIB), kartu hafal. User bisa menyembunyikan diri.
- **[PRD 000] Keputusan:** leaderboard tidak lagi ditunda; level/XP dan role Discord tetap ditunda.
- **[PRD 010] Ditambah:** konsol superadmin di `/admin/raychi` (login password, hash Argon2id di `.env`): daftar dan detail user, role admin/user, blokir. User dengan role admin membuka `/admin`; user yang diblokir keluar dari semua perangkat dan tidak bisa login.

## 2026-11-28

- **[PRD 009] Ditambah:** tema **philia_light** dan **philia_dark** di daftar tema reader, berlaku di semua halaman, tanpa mengubah repo reader.
- **[PRD 005] Ditambah:** mode JLPT punya dua tata letak, **Paper Astra** (semua soal satu halaman) dan **Exam LyraPhi** (satu soal per layar dengan panel nomor soal). Dipilih saat mulai dan bisa diganti saat mengerjakan; jawaban tidak berubah.
- **[PRD 002] Diperbaiki:** "forget all saved data" di pengaturan reader (tab browser) hanya mengosongkan browser, tapi setelah "remember this browser" diaktifkan lagi, browser kosong bisa menimpa jawaban paper di akun. Sekarang jawaban dari akun dimuat kembali, dan versi yang kehilangan jawaban selalu diarsipkan di `progress_history`.
- **Rilis:** astraJLPT online di https://astra.philiaspace.my.id (VPS, systemd + Caddy, backup database tiap 6 jam ke bucket). LyraPhi dihentikan; container dan volume datanya disimpan (restart policy `no`).
- **[PRD 008] Ditambah:** backup database ke bucket (`backups/`, privat): `astra-import db-backup`, `db-backups`, `db-restore`; timer systemd tiap 6 jam, simpan 14 hari.
- **Ditambah:** berkas deploy di `deploy/` (systemd, timer backup, Caddy untuk `astra.philiaspace.my.id`, skrip update). Repo GitHub `XnoahR/astraJLPT`: `dev` untuk kerja, `main` untuk rilis.
- **[PRD 004] Diubah:** pengaturan LLM di `/admin` menjadi beberapa profil provider berurutan dengan cadangan otomatis. Preset Anthropic, OpenAI, OpenRouter, OpenCode Zen, OpenCode Go, Command Code, Gemini, Ollama, plus Custom (format, base URL, header bebas). Format baru OpenAI Responses. Tombol "Muat daftar" mengambil model dari provider. Tes per profil dan tes urutan.
- **[PRD 008] Ditambah:** media di S3 (AWS atau kompatibel S3, bucket publik): `ASTRA_S3_*` (dan `ASTRA_MEDIA_URL` opsional) di `.env`, `astra-import media-sync`, sync otomatis setelah import, halaman memakai URL bucket.
- **[PRD 007] Diperbaiki:** media Kotoba N3 (audio kata, contoh, klip) dan audio klip 日本語の森 tidak ter-import karena disimpan sebagai `<audio src>`.
- **[PRD 007] Diubah:** tampilan latihan dirancang ulang sebagai desain web sendiri (Minimalism & Swiss), tidak lagi meniru note type Anki: daftar bab dengan statistik, Pelajari dua kolom dengan notasi pitch garis atas, kuis fokus dengan petunjuk keyboard. Warna tetap dari tema reader.
- **[PRD 007] Ditambah:** Latihan Kotoba dan Bunpou dari deck Anki Philia Space (`astra-import philia`): hub `/latihan` (Paper, Kotoba, Bunpou, Kanji segera), daftar bab per level dengan progres, halaman Pelajari (kartu satu per satu: arti, audio, pitch, contoh, klip anime, rumus, nuansa; furigana dan terjemahan bisa disembunyikan), kuis 20 soal (pilihan ganda dan ketik cara baca dengan romaji), soal salah diulang, progres per kartu di akun.
- **[PRD 006] Ditambah:** menu awal di `/` untuk memilih Latihan atau Ujian; Flashcard dan Review tampil sebagai "segera". Katalog level reader pindah ke `/index.html`, logo astraJLPT kembali ke menu.
- **[PRD 005] Diubah:** mode JLPT sekarang memakai tampilan dan panel pengaturan yang sama dengan mode latihan (tema, ukuran teks, zoom paper, spasi, garis tepi, penanda jawaban), tersimpan bersama pengaturan reader. Kolom pilihan jawaban menyesuaikan lebar layar seperti di reader.
- **[PRD 005] Diperbaiki:** tampilan mode JLPT yang berantakan. Teks bacaan tidak lagi diulang di setiap soal; kotak kosong bernomor tampil benar; pilihan jawaban tidak terpotong di tengah kata (kolom menurut lebar teks, maksimal 2 di HP); 文章の文法 tanpa teks lengkap dikecualikan; 言い換え kalimat masuk もんだい yang benar; pilihan jenis ujian dan header HP dirapikan.
- **[PRD 005] Ditambah:** mode JLPT di `/jlpt` (MVC): pilih level, jenis ujian (JLPT 45/15/15, Quick 18/6/6), dan waktu sendiri; ujian dengan markup dan CSS reader astraJLPT, もんだい per jenis soal, timer, simpan otomatis per jawaban, kunci jawaban tidak dikirim sebelum dikumpulkan; hasil per bagian dan review per soal dengan penanda jawaban reader; listening dengan audio, gambar pilihan, dan transkrip. Riwayat ujian di halaman Progres. Link "Mode JLPT" di widget.
- **[PRD 005] Diperbaiki:** import membuang 694 kartu judul video, context yang hanya instruksi, label pilihan yang cuma angka, dan judul `Reading Passage N`; kata target kosakata digaris bawahi di dalam kalimat.
- **[PRD 005] Keputusan:** waktu ujian custom; template LyraPhi dipertahankan; soal bermasalah dikecualikan.
- **[PRD 005] Ditambah:** crate `astra-import` dan tabel `bank_passages`/`bank_questions`/`bank_options` (migrasi 0004). Bank soal LyraPhi (5.531 soal, 381 bacaan, 2.089 file aset) di-import ke database AstraRust dengan pembersihan: penanda kata dipulihkan dari catatan jawaban, karakter rusak dibersihkan, kotak kosong dan ★ dinormalkan, jenis soal dikenali, transkrip ditautkan ke audio.
- **[PRD 005] Keputusan:** data LyraPhi dipindah sekali ke AstraRust; mode JLPT memakai UI astraJLPT dan dibangun MVC dari database; listening hanya di mode JLPT; LyraPhi dipensiunkan; lisensi konten japanesetest4you ditunda.
- **[PRD 002] Ditambah:** Fase 1 selesai. Progres reader (jawaban, posisi, timer) tersimpan di akun dan mengikuti user antarperangkat. Server memuat indeks reader untuk menilai dengan kunci dan binding yang sama dengan reader. Halaman `/me/progress` menampilkan progres per level, akurasi per bagian (kosakata, tata bahasa, membaca), dan waktu. Menu akun punya link Progres dan indikator sinkronisasi.
- **[PRD 002] Keputusan:** konflik dinilai dari jawaban saja; versi yang tercakup versi pemenang tidak diarsip; server menolak kiriman dari versi usang (409) dan browser langsung memakai salinan server.
- **[PRD 002] Diperbaiki (saat pengembangan):** posisi scroll yang ditulis reader saat menutup halaman sempat dianggap perubahan terbaru dan membuat versi lama menang; kiriman posisi saja dari perangkat usang sempat menimpa jawaban perangkat lain; menu akun tertutup subbar reader di halaman paper.
- **[PRD 001] Ditambah:** tes browser di `e2e/` (reader + sinkronisasi dua perangkat).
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
