# 002 — Progres JLPT tersimpan

Status: disepakati · Fase: 1

## Latar belakang

Reader lama menyimpan jawaban, timer, dan posisi baca di `localStorage`. Datanya hilang kalau pindah perangkat atau browser, dan tidak bisa dipakai untuk analisis AI.

## Cakupan

- Script sinkronisasi yang membaca dan menulis record progres reader (`AstraBrowserMemory`, key `paper2:<unit>`, juga `timer2:<unit>`) dan menyinkronkannya dengan server saat user login.
- Penyimpanan di server, per user: jawaban, nilai per paper dan per section, status selesai, waktu.
- Halaman **Progres**: penyelesaian dan nilai per level JLPT (N5–N1), riwayat percobaan, bagian yang lemah.
- Impor sekali-jalan dari progres `localStorage` yang sudah ada saat user pertama kali login.

## Di luar cakupan

- Leaderboard dan level/XP (ditunda).

## Kebutuhan

- Format record reader dibaca apa adanya; versi record (`version`) dicek, dan record yang tidak dikenal diabaikan dengan aman.
- Kalau terjadi konflik antar perangkat, yang dipakai adalah progres yang terakhir diubah. Progres yang kalah tetap disimpan di riwayat.
- Tanpa login, tidak ada data yang dikirim ke server.

## Kriteria selesai

- Mengerjakan paper di laptop lalu login di HP menampilkan progres dan nilai yang sama.
- Halaman Progres menampilkan penyelesaian per level dan riwayat yang benar.

## Risiko

- Format `localStorage` dihasilkan reader di repo lain dan bisa berubah. Mitigasinya tes otomatis yang membuka reader sungguhan dan memeriksa format record.

## Riwayat

| Tanggal | Perubahan |
|---|---|
| 2026-11-28 | Dibuat |
