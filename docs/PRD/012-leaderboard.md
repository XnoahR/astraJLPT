# 012 — Leaderboard

Status: selesai · Fase: 5

## Latar belakang
Menjelang JLPT Desember 2026, komunitas Philia Space butuh dorongan untuk berlatih bersama. Sebelumnya leaderboard ditunda (PRD 000); sekarang diputuskan dibuat, dengan pilihan bagi user untuk tidak tampil.

## Cakupan
- Halaman `/leaderboard` ("Peringkat", kartu 順位 di menu awal) untuk user yang login, dengan tiga papan:
  - **Ujian JLPT**: nilai terbaik tiap orang di ujian Mode JLPT jenis JLPT (ujian lengkap), per level N5–N1. Nilai sama diurutkan dari waktu pengerjaan yang lebih cepat, lalu yang lebih dulu selesai. Ujian Quick tidak dihitung.
  - **Minggu ini**: jumlah soal paper, soal ujian, dan kartu latihan yang dijawab sejak Senin 00:00 WIB. Soal paper dan ujian dihitung saat pertama kali dijawab.
  - **Kartu hafal**: kartu Kotoba dan Bunpou yang terakhir kali dijawab benar.
- Hasil yang sama berbagi peringkat (1, 1, 3). Tampil 50 teratas; kalau peringkatmu di bawahnya, barismu ditampilkan di bawah daftar.
- Nama dan avatar Discord. User bisa memilih **Sembunyikan saya** / **Tampilkan saya**; hasilnya tetap tersimpan. User yang diblokir tidak tampil.

- **Bot Discord Ayumi**: `/leaderboard-astra` mengirim gambar top 10 sebuah papan (pilihan `papan` dan `level`; tanpa level dipakai level yang paling ramai). Gambar dibuat astraJLPT di `GET /api/bot/leaderboard.png` (juga `GET /api/bot/leaderboard` dalam JSON), dengan warna philia_dark dan font Noto Sans JP Bold (OFL). Endpoint hanya menjawab dengan `Authorization: Bearer <ASTRA_BOT_TOKEN>`; tanpa token yang diatur (minimal 32 karakter) endpoint tidak ada (404). Kode command untuk bot ada di `contrib/ayumi/`; bot dikelola terpisah.
- **API publik** untuk aplikasi lain di komunitas (misalnya tracker JLPT): `GET /api/public/leaderboard?board=&level=&limit=&lang=`, JSON berisi angka mentah (`score`) dan teks siap tampil (`display`). Tanpa key dan CORS terbuka, karena papannya memang publik. Hanya nama dan avatar; Discord ID dan id user tidak dikirim, user tersembunyi atau diblokir tidak ikut. Jawaban di-cache 60 detik, 60 permintaan per menit per IP. Referensi untuk pengembang: [`docs/API.md`](../API.md). Halaman leaderboard memberi tahu user bahwa peringkat juga bisa dibaca lewat API ini.

## Di luar cakupan
- Level/XP, hadiah, dan role Discord (masih ditunda).
- Papan per paper reader.

## Kebutuhan
- Tabel `answer_counts` (per user, hari WIB, sumber) dan kolom `users.leaderboard_hidden` (migrasi `0009_activity.sql`). Papan mingguan hanya berisi data sejak fitur ini dirilis.
- Tab dan level berupa tautan dengan query (`?board=jlpt&level=N4`), supaya bisa dibagikan.

## Kriteria selesai
- Tes unit: urutan dan penyembunyian di ketiga papan, peringkat bersama.
- Tes browser `e2e/leaderboard.test.cjs`: ujian JLPT muncul di papan N4, papan mingguan menghitung jawaban paper dan ujian, sembunyikan dan tampilkan lagi; API publik mengembalikan baris yang sama tanpa id, dengan CORS, dan menolak parameter yang salah.

## Pertanyaan terbuka
1. Perlu papan per minggu sebelumnya (arsip)?
2. Papan mingguan menghitung jumlah jawaban, jadi bisa digelembungkan dengan asal menjawab. Perlu batas atau bobot benar?

## Riwayat
| Tanggal | Perubahan |
|---|---|
| 2026-11-29 | Dibuat dan selesai |
| 2026-11-29 | Ditambah gambar top 10 untuk bot Discord (`/api/bot/leaderboard.png`) dan command `/leaderboard-astra` di `contrib/ayumi/` |
| 2026-12-01 | Ditambah API publik `GET /api/public/leaderboard` (tanpa key, `docs/API.md`) |
