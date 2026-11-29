# 011 — Riwayat pengerjaan dan log aktivitas (superadmin)

Status: selesai · Fase: 5

## Latar belakang
Konsol superadmin (PRD 010) baru menampilkan angka ringkasan. Pemilik ingin melihat apa yang dikerjakan tiap user: jawaban benar dan salah per soal, kartu mana yang lemah, dan materi apa saja yang dipelajari atau direview.

## Cakupan
- **Paper** (`/admin/raychi/u/{id}/paper/{unit}`): semua soal paper dengan jawaban user, kunci, hasil (benar, salah, belum dijawab, tanpa kunci, soal sudah berubah), dan hasil percobaan pertama. Memakai data progres yang sudah ada, jadi riwayat lama ikut tampil.
- **Ujian JLPT** (`/admin/raychi/u/{id}/exam/{id}`): halaman review yang sama dengan milik user, berisi soal, jawaban, kunci, dan catatan.
- **Kartu latihan** (`/admin/raychi/u/{id}/kartu`): setiap kartu Kotoba/Bunpou yang pernah dikuis, dengan jumlah benar dan salah, hasil terakhir, dan waktu terakhir. Bisa disaring per latihan.
- **Log aktivitas** di halaman user, 100 baris terbaru dalam waktu WIB, dicatat sejak fitur ini dirilis:
  - **Pelajari**: halaman pelajari per bab yang dibuka.
  - **Kuis**: jawaban kuis per bab, dengan jumlah benar dan salah.
  - **Paper**: jumlah soal dijawab dan benar.
  - **Mulai ujian**, **Selesai ujian** (dengan nilai), dan **Buka pembahasan**.
  - Kegiatan yang sama (jenis dan bab/paper/ujian yang sama) dalam 30 menit digabung jadi satu baris.

## Di luar cakupan
- Log per jawaban paper (reader hanya menyimpan jawaban terakhir dan hasil percobaan pertama).
- Log aktivitas yang terlihat oleh user sendiri.

## Kebutuhan
- Tabel `activity` (migrasi `0009_activity.sql`). Baris lebih tua dari 180 hari dihapus sesekali.
- Pencatatan tidak boleh menggagalkan request: kalau gagal, hanya muncul peringatan di log server.
- Membuka review ujian dari konsol tidak dicatat sebagai aktivitas user.

## Kriteria selesai
- Tes unit: penggabungan aktivitas, jawaban per soal paper.
- Tes browser `e2e/leaderboard.test.cjs`: aktivitas paper dan ujian muncul, halaman paper menilai jawaban, review ujian tampil dengan jawaban user.

## Riwayat
| Tanggal | Perubahan |
|---|---|
| 2026-11-29 | Dibuat dan selesai |
