# 009 — Tema Philia

Status: selesai · Fase: 5

## Latar belakang
astraJLPT dipakai komunitas Philia Space. Reader hanya punya tiga tema asli (jlpt_paper, astraJLPT_dark, astraJLPT_sepia) ditambah palet Monkeytype. Komunitas perlu tema dengan warna Philia Space.

## Cakupan
- Dua tema baru di daftar tema reader (pengaturan → tema), sejajar dengan tema asli:
  - **philia_light**: latar putih kebiruan, teks navy, aksen biru langit.
  - **philia_dark**: latar navy, teks putih kebiruan, aksen cyan.
- Berlaku di semua halaman: paper reader, katalog, mode JLPT, latihan, menu, dan admin.
- Editor warna reader berfungsi untuk tema ini (warna bisa diubah per pengguna, seperti tema lain).

## Di luar cakupan
- Mengubah repo reader (`astraJLPT-Editorial`). Tema ditambahkan dari sisi AstraRust.
- Logo atau ikon Philia.

## Kebutuhan
- `assets/philia-theme.js` dimuat di `<head>` setiap halaman sebelum `theme-data.js` reader. Script ini menambahkan kedua tema ke `AstraThemes.originals` saat reader mengisinya, lalu menambahkan kartu temanya ke panel pengaturan. `app.js` membaca daftar itu tanpa perubahan.
- Aturan `[data-theme="philia_*"]` di `astra.css` mewarnai halaman sebelum `app.js` berjalan, termasuk halaman tanpa `app.js` (menu, admin).
- Kontras teks terhadap latar minimal 4.5:1. Di tema terang, aksen, benar, dan salah sedikit digelapkan dari usulan awal (#2f8fd8 → #1d6db5, #2e9d6a → #1e7a52, #d9485f → #c0364e).

| Peran | philia_light | philia_dark |
|---|---|---|
| latar | #f3f8fd | #0b1430 |
| permukaan | #e2edf8 | #13214a |
| teks | #13284a | #e6eefc |
| teks sekunder | #4c6285 | #9fb3d8 |
| aksen | #1d6db5 | #8ee8ff |
| benar | #1e7a52 | #7ee0a8 |
| salah | #c0364e | #ff8a9a |
| garis | #8faacb | #3b5288 |
| garis halus | #cddcec | #1f2e5c |

## Kriteria selesai
- Kedua tema muncul di pengaturan → tema, bisa dipilih, tersimpan, dan tetap terpasang setelah reload.
- Menu dan halaman lain memakai tema yang dipilih.
- Tes browser `e2e/jlpt.test.cjs` memeriksa daftar tema dan warna latar.

## Pertanyaan terbuka
1. Perlu tema Philia untuk jenis tampilan lain (misalnya kontras tinggi)?

## Riwayat
| Tanggal | Perubahan |
|---|---|
| 2026-11-28 | Dibuat dan selesai: palet "Langit Philia" (terang dan malam) |
