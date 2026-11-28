# 001 — Fondasi: reader, login, i18n

Status: selesai · Fase: 0

## Latar belakang

Eksperimen pertama membuat UI latihan sendiri dan hasilnya jauh di bawah reader astraJLPT. Fondasi yang benar adalah reader lama yang disajikan oleh server Rust, ditambah login dan bahasa Indonesia.

## Cakupan

- Server Rust menyajikan situs astraJLPT (`../astraJLPT-Editorial/astraJLPT/`) sebagai halaman utama, tanpa perubahan visual.
- Login Discord dan dev login (kodenya sudah ada dari eksperimen).
- Widget akun kecil di reader (login/logout, nama, avatar), disuntikkan server.
- i18n ID/EN dengan bahasa Indonesia sebagai default:
  - semua teks yang ditambahkan AstraRust,
  - teks UI reader lama (tombol, label, dialog seperti "Grade now", "Clear answers", "Review"), diterjemahkan lewat kamus yang disuntikkan server,
  - tombol ganti bahasa; pilihannya disimpan di cookie/browser, dan di akun kalau user login.
- Menghapus halaman eksperimen (`/units/...`, leaderboard, profil, CSS baru).

## Di luar cakupan

- Menerjemahkan isi soal (bahasa Jepang) dan pembahasan editorial.
- Sinkronisasi progres (PRD 002).

## Kebutuhan

- File di repo astraJLPT-Editorial tidak diedit. Suntikan dilakukan saat respons HTML dikirim.
- Kamus popup (Yomitan, Hachidori) tetap bekerja di teks soal.
- Tanpa login, reader berfungsi sama seperti versi statisnya.
- Ada tes yang mendaftar semua teks UI reader dan gagal kalau ada yang belum punya terjemahan ID.

## Kriteria selesai

- Membuka `/` di AstraRust terlihat sama dengan situs astraJLPT, tapi UI-nya berbahasa Indonesia.
- Tombol bahasa mengganti UI ke Inggris dan pilihannya bertahan setelah reload.
- Login Discord/dev berfungsi dari reader, dan widget menampilkan user yang login.
- `verify.py` di repo editorial tetap lulus.

## Risiko

- Kamus terjemahan bergantung pada teks dan elemen reader. Teks UI baru yang ditambahkan ke reader akan tampil dalam bahasa Inggris sampai kamusnya diperbarui. Ini ditangkap oleh tes di atas. Alternatif jangka panjang: menambahkan i18n langsung di `pdf-render/web-src` astraJLPT-Editorial.

## Riwayat

| Tanggal | Perubahan |
|---|---|
| 2026-11-28 | Dibuat. Bahasa default Indonesia, termasuk UI reader lama |
| 2026-11-28 | Selesai. Reader disajikan di `/` dengan snippet yang disisipkan server; terjemahan di browser (`assets/i18n.js`) dengan whitelist untuk `.paper`; teks soal terverifikasi identik di mode ID dan EN; tes cakupan memeriksa ±42.000 teks UI dari HTML reader asli. Endpoint API eksperimen (attempt, penilaian, leaderboard, explain) dikeluarkan dari router |
