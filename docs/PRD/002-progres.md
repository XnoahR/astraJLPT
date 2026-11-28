# 002 — Progres JLPT tersimpan

Status: selesai · Fase: 1

## Latar belakang

Reader lama menyimpan jawaban, timer, dan posisi baca di `localStorage`. Datanya hilang kalau pindah perangkat atau browser, dan tidak bisa dipakai untuk analisis AI.

## Cakupan

- Script sinkronisasi yang membaca dan menulis record progres reader (`AstraBrowserMemory`, key `paper2:<unit>`, juga `timer2:<unit>`) dan menyinkronkannya dengan server saat user login.
- Penyimpanan di server, per user: jawaban, nilai per paper dan per section, status selesai, waktu.
- Halaman **Progres**: penyelesaian dan nilai per level JLPT (N5–N1, plus level lama), tanggal terakhir diperbarui per paper, dan akurasi per bagian. Riwayat versi yang kalah konflik disimpan di server tapi belum ditampilkan.
- Impor sekali-jalan dari progres `localStorage` yang sudah ada saat user pertama kali login.

## Di luar cakupan

- Leaderboard dan level/XP (ditunda).

## Kebutuhan

- Format record reader dibaca apa adanya. Server menolak (400) record yang bentuknya tidak dikenal (paper harus objek dengan `answers` berupa objek; timer harus objek), dan jawaban dengan binding usang tidak dihitung.
- Kalau terjadi konflik antar perangkat, yang dipakai adalah progres yang **jawabannya** terakhir diubah. Progres yang kalah tetap disimpan di riwayat (`progress_history`).
  - Konflik hanya soal jawaban. Posisi scroll dan timer ikut disinkronkan, tapi tidak pernah menentukan pemenang.
  - Versi yang semua jawabannya sudah ada di versi pemenang (dengan pilihan yang sama) tidak perlu diarsip.
  - Server yang memutuskan kalau browser mengirim dari versi lama: browser yang tidak mengubah jawaban, atau mengubahnya lebih dulu, ditolak (409) dan menerima salinan server; halaman yang sedang terbuka langsung menampilkan jawaban terbaru.
  - Waktu perubahan memakai jam perangkat; selisih jam beberapa detik antarperangkat bisa memengaruhi konflik yang terjadi dalam rentang itu.
- Data yang disinkronkan akun lain di browser yang sama tidak dikirim ke akun yang sedang login.
- "Hapus semua data tersimpan" di pengaturan reader hanya mengosongkan browser itu, tidak menghapus progres di akun.
- Kalau user mematikan penyimpanan di pengaturan reader, tidak ada yang disinkronkan.
- Tanpa login, tidak ada data yang dikirim ke server.

## Kriteria selesai

- Mengerjakan paper di laptop lalu login di HP menampilkan progres dan nilai yang sama.
- Halaman Progres menampilkan penyelesaian per level dan akurasi per bagian yang benar.

## Risiko

- Format `localStorage` dihasilkan reader di repo lain dan bisa berubah. Mitigasinya tes otomatis yang membuka reader sungguhan dan memeriksa format record.

## Riwayat

| Tanggal | Perubahan |
|---|---|
| 2026-11-28 | Dibuat |
| 2026-11-28 | Selesai. Indeks reader (`page-data` + `assets/questions/*.js`) dipakai untuk menilai, sama seperti reader. Progres server disisipkan ke halaman paper dan dicocokkan oleh `progress.js` sebelum `app.js` berjalan. Aturan konflik dipertajam: hanya jawaban yang dihitung, versi yang tercakup tidak diarsip, server menolak kiriman usang (409). Halaman `/me/progress`. Diuji dengan tes unit dan tes browser dua perangkat (`e2e/`) |
| 2026-11-28 | Diperbaiki: setelah "forget all saved data" lalu "remember this browser" diaktifkan lagi, browser kosong menimpa jawaban di akun. Sekarang browser tanpa jawaban memuat jawaban dari akun, dan server mengarsipkan (`replaced`) versi yang jawabannya hilang |
