# 010 — Konsol superadmin (kelola user)

Status: selesai · Fase: 5

## Latar belakang
Setelah situs dibuka untuk komunitas Philia Space, pemilik perlu melihat siapa saja yang memakai astraJLPT, menutup akses akun yang menyalahgunakan, dan memberi hak admin tanpa mengedit `.env` di VPS.

## Cakupan
- Konsol di `/admin/raychi`, khusus superadmin, terpisah dari `/admin` (pengaturan AI untuk admin).
- Login dengan password yang dicek ke hash Argon2id di `ASTRA_SUPERADMIN_PASSWORD_HASH`. Tanpa hash yang valid, semua route konsol menjawab 404.
- Daftar user: cari nama atau Discord ID, saring (semua, admin, diblokir), 50 per halaman, urut menurut login terakhir. Kolom: user, role, jumlah paper yang dikerjakan, ujian JLPT selesai, kartu latihan, tanggal daftar, login terakhir.
- Detail user: angka yang sama, jumlah sesi login aktif, progres paper, riwayat ujian JLPT, dan ringkasan latihan Kotoba/Bunpou.
- Role `user` / `admin`. Admin membuka `/admin` (pengaturan AI) sampai halaman admin sendiri dibuat. Admin dari `ASTRA_ADMIN_DISCORD_IDS` tetap berlaku dan ditandai `.env`.
- Blokir / buka blokir: user yang diblokir langsung keluar dari semua perangkat (sesinya dihapus) dan tidak bisa login lagi. Datanya tetap disimpan.

## Di luar cakupan
- Menghapus akun, paksa logout tanpa blokir, dan log audit di database.
- Lebih dari satu superadmin.
- Halaman khusus admin (menyusul).

## Kebutuhan
- Hash dibuat dengan `astra-import admin-hash` (password ditanya dua kali tanpa tampil, minimal 12 karakter). Hasilnya satu baris `.env` dengan tanda kutip tunggal, karena hash mengandung `$`.
- Sesi konsol hanya di memori: berlaku 12 jam, cookie `astra_super` (`HttpOnly`, `SameSite=Strict`, `Path=/admin/raychi`, `Secure` di https). Restart server mengeluarkan superadmin.
- Pembatasan login: 5 kali gagal dari satu alamat atau 20 kali gagal dari mana saja, lalu login dikunci 15 menit. Alamat diambil dari `X-Forwarded-For` yang diisi Caddy.
- Halaman konsol dikirim dengan `Cache-Control: no-store` dan `X-Robots-Tag: noindex`.
- Setiap login, login gagal, dan aksi (role, blokir) dicatat di log server (`journalctl -u astrajlpt`).
- Kolom baru `users.role` dan `users.blocked_at` (migrasi `0008_user_role.sql`).

## Kriteria selesai
- Tes unit: hash dan verifikasi Argon2id, sesi dan pembatasan login, hash di `.env` bertanda kutip tunggal, role/blokir/daftar di database.
- Tes browser `e2e/superadmin.test.cjs`: password salah, login, cari, jadikan admin (membuka `/admin`), blokir (sesi berakhir, login ditolak 403), buka blokir, keluar.

## Pertanyaan terbuka
1. Halaman admin sendiri berisi apa (moderasi soal, laporan bug, statistik)?

## Riwayat
| Tanggal | Perubahan |
|---|---|
| 2026-11-29 | Dibuat dan selesai: daftar dan detail user, role admin/user, blokir |
| 2026-11-29 | Detail user ditambah riwayat per soal, kartu, dan log aktivitas (PRD 011) |
