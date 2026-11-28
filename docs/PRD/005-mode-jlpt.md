# 005 — Mode JLPT (bank soal dari LyraPhi)

Status: selesai · Fase: 4

## Latar belakang

LyraPhi (aplikasi Nuxt komunitas Philia Space) punya bank soal dan mode ujian acak, termasuk listening, tapi tampilannya kalah dari reader astraJLPT. Keputusannya: **data LyraPhi dipindah ke AstraRust**, mode JLPT dibangun dengan tampilan astraJLPT, dan **LyraPhi dipensiunkan**.

## Keputusan

| Topik | Keputusan |
|---|---|
| Sumber data | Import **sekali** dari LyraPhi; setelah itu AstraRust jadi sumber utama dan LyraPhi tidak lagi dipakai |
| Database | Bank soal disimpan di database AstraRust (SQLite, tabel baru); aset (audio, gambar, transkrip) disalin ke `data/` |
| Tampilan | Mode JLPT memakai markup, CSS, tema, dan font reader astraJLPT |
| Arsitektur halaman | Fitur baru dibuat **MVC**: route Axum → controller → model (database) → view Askama. 201 paper astraJLPT tetap statis dulu |
| Listening | Ikut, **hanya di mode JLPT**. Latihan biasa belum punya listening |
| LyraPhi | Pensiun setelah data pindah |
| Lisensi konten japanesetest4you | **Ditunda** (lihat pertanyaan terbuka). Sementara itu media bank soal hanya disajikan ke user yang login |
| Waktu ujian | **Custom**: user memilih sendiri sebelum mulai (saran awal JLPT 90 menit, Quick 35 menit), atau tanpa batas |
| Susunan ujian | Tetap seperti template LyraPhi: JLPT 45/15/15, Quick 18/6/6 |
| Soal bermasalah | Dikecualikan dari ujian |

## Data yang di-import

Dari ekspor `Philia-Space/tools/migrate-ayumu/output/*.sql` (data yang sama yang dulu di-import LyraPhi) dan file `LyraPhi/public/assets/`:

| | N5 | N4 | N3 | N2 | N1 |
|---|---|---|---|---|---|
| Tata bahasa (termasuk soal kosakata) | 690 | 800 | 835 | 734 | 714 |
| Membaca | 71 | 129 | 85 | 237 | 331 |
| Listening | 220 | 265 | 96 | 182 | 142 |

Total 5.531 soal, 22.001 pilihan, 381 bacaan, 896 audio, gambar, dan transkrip PDF.

### Pembersihan saat import
- **Soal kosakata tanpa penanda**: 1.216 soal kehilangan garis bawah kata yang ditanya. Kata itu dipulihkan dari catatan jawaban (`やま => 山`) dan diberi `<u>`. Yang tidak bisa dipulihkan ditandai.
- **Karakter rusak**: `\x81` di depan kotak kosong (635 kali, kebanyakan soal ★) dinormalkan.
- **Kotak kosong dan ★** dinormalkan ke gaya paper JLPT.
- **Listening**: teks `[No prompt available]` dibuang; audio, gambar pilihan, dan transkrip ditautkan. Label pilihan yang cuma angka dikosongkan (pilihannya ada di gambar atau diucapkan di audio).
- **Kartu judul** dari video sumber (GIF 593×441 / 593×285 dengan tiga baris teks rata tengah, mis. `JLPT N4 / LISTENING EXERCISE 14 / QUESTION 3`) dibuang: 694 gambar. Kartu pilihan asli (rata kiri) tetap.
- **`context`** yang hanya mengulang instruksi dibuang; untuk soal kosakata, kata target digaris bawahi di dalam kalimat context.
- Judul bacaan `Reading Passage N` dibuang.
- **Context bacaan** yang hanya mengulang teks bacaannya (830 soal) dibuang, sehingga teks bacaan tampil sekali per kelompok soal.
- **Kotak kosong bernomor** (`___５___`, `…５…`, 「５」) ditampilkan sebagai kotak nomor reader (`.cloze-slot`).
- **文章の文法** dikenali sebagai jenis `cloze`. Sumber hanya menyimpan paragraf di sekitar tiap kotak; soal yang context-nya tidak memuat kotaknya atau terlalu pendek (< 80 karakter) ditandai `missing_passage` dan dikecualikan (60 soal; 18 tetap dipakai).
- 言い換え berbentuk kalimat (catatan `kalimat => kalimat`, pilihan berupa kalimat) tidak lagi masuk もんだい kosakata.
- **Jenis soal** dikenali dari bentuknya, karena sumbernya mencampur semua soal 言語知識 di bagian "grammar": `vocab` (漢字読み/表記), `blank` (文法形式), `star` (文の組み立て), `paraphrase` (言い換え), `usage` (用法), plus `reading` dan `listening`.
- Setiap soal menyimpan daftar masalah yang ditemukan (`issues`), dan import menghasilkan laporan untuk ditinjau (`data/bank/import-report.json`).
- **Soal yang tidak dipakai di ujian**: yang punya masalah `no_marker`, `target_not_found`, `missing_audio`, `empty_prompt`, `answer_not_in_options`, atau `too_few_options`, serta soal bacaan yang bacaannya kosong. Soal-soal itu tetap disimpan untuk diperbaiki nanti.

### Hasil import (2026-11-28)

| | vocab | blank | star | paraphrase | usage | reading | listening | lainnya |
|---|---|---|---|---|---|---|---|---|
| N5 | 225 | 403 | 20 | 30 | 0 | 71 | 220 | 12 |
| N4 | 246 | 480 | 10 | 34 | 24 | 129 | 265 | 6 |
| N3 | 318 | 378 | 54 | 18 | 25 | 85 | 96 | 42 |
| N2 | 268 | 395 | 25 | 36 | 10 | 237 | 182 | 0 |
| N1 | 308 | 326 | 60 | 10 | 10 | 331 | 142 | 0 |

Masalah: 470 soal berkarakter rusak (sudah dibersihkan), 60 soal tanpa penanda kata (`no_marker`, kebanyakan 漢字読み N3 tanpa catatan), 1 kata tidak ditemukan, 9 listening tanpa audio, 2 bacaan kosong.

## Mode JLPT

- Pilih level dan jenis ujian, lalu sistem menyusun ujian acak dari bank per bagian. Soal yang berbagi bacaan atau audio selalu ikut bersama.
- Tampilan seperti paper astraJLPT: judul bagian, nomor soal, pilihan jawaban, bacaan, gambar, dan pemutar audio untuk listening.
- Dua tata letak, dipilih di form mulai dan bisa diganti kapan saja lewat tombol **Paper / Per soal** di bar ujian. Pilihan tersimpan di sesi (`exam_sessions.view`) dan menjadi pilihan awal ujian berikutnya:
  - **Paper Astra** (`paper`): semua soal dalam satu halaman, seperti paper astraJLPT.
  - **Exam LyraPhi** (`focus`): satu soal per layar bersama もんだい dan bacaannya, tombol Sebelumnya/Berikutnya, dan panel nomor soal per bagian (panel kanan di desktop, panel dari bawah di HP) yang menandai soal yang sudah dijawab. Ada tombol Keluar (jawaban sudah tersimpan, ujian bisa dilanjutkan). Warna tetap mengikuti tema, dan halaman hasil tetap review Astra.
  - Ganti tata letak tidak mengubah jawaban. Soal yang sedang dilihat dipertahankan, dan audio yang dipakai beberapa soal terus diputar saat pindah soal.
- Timer hitung mundur. Jawaban tidak dinilai sampai ujian dikumpulkan atau waktu habis.
- Kunci jawaban tidak dikirim ke browser sebelum ujian selesai.
- Hasil: nilai per bagian, lalu review per soal dengan kunci dan catatan jawaban.
- Riwayat ujian tersimpan di akun dan tampil di halaman Progres.
- Dua jenis awal: **JLPT** (tata bahasa 45, membaca 15, listening 15, seperti template LyraPhi) dan **Quick** (18/6/6).

## Di luar cakupan (untuk sekarang)

- Leaderboard, XP, streak, dan achievement (ditunda, sesuai PRD 000).
- Papan komunitas dan Tangogeki dari LyraPhi.
- Listening di latihan biasa.
- Memindahkan 201 paper astraJLPT ke MVC.

## Tahap

1. **Import dan pembersihan**: skema database, alat import, salinan aset, laporan kualitas. *(selesai)*
2. **Mode JLPT**: halaman pilih ujian, sesi ujian, pengumpulan dan penilaian, hasil dan review. *(selesai)*
3. **Listening**: pemutar audio, gambar pilihan, transkrip setelah ujian. *(selesai)*

## Pertanyaan terbuka

1. **Lisensi**: semua soal dan aset LyraPhi berasal dari japanesetest4you.com. Sebelum situs ini publik, perlu diputuskan apakah konten itu boleh ditampilkan ulang, atau hanya untuk anggota yang login.
2. **Data LyraPhi produksi**: kalau di server LyraPhi ada perubahan soal lewat admin setelah migrasi awal, perubahan itu belum ada di ekspor ini. Perlu dump database produksi kalau ingin ikut.
3. **Fitur LyraPhi lain** (papan komunitas, Tangogeki, leaderboard): ikut dipindah nanti, atau berhenti bersama LyraPhi?

## Riwayat

| Tanggal | Perubahan |
|---|---|
| 2026-11-28 | Dibuat dari keputusan: import sekali dari LyraPhi, UI astraJLPT, MVC untuk fitur baru, listening hanya di mode JLPT, LyraPhi pensiun, lisensi ditunda |
| 2026-11-28 | Tahap 1 selesai: `astra-import lyraphi`, tabel `bank_*`, aset di `data/bank/`, pengenalan jenis soal, laporan kualitas |
| 2026-11-28 | Keputusan: waktu custom, template LyraPhi, soal bermasalah dikecualikan |
| 2026-11-28 | Halaman ujian dan hasil memakai perabot reader yang sama dengan mode latihan: stylesheet, topbar, subbar, panel **pengaturan** (paper: ukuran teks, zoom, garis tepi, spasi; perilaku jawaban: penanda jawaban; tema; browser) dan `app.js`, diambil dari halaman paper reader saat server mulai. Pengaturan timer, mode jawaban, STAR, dan rubi disembunyikan karena tidak berlaku di ujian. Jawaban ujian dicegat `exam.js` supaya `app.js` tidak menilainya; kolom pilihan dihitung `app.js` dari `data-native-cols` seperti di reader |
| 2026-11-28 | Perapian tampilan: teks bacaan tidak berulang, kotak bernomor, kolom pilihan menurut lebar teks (4 kolom ≤ 4 karakter, 2 kolom ≤ 12) dan maksimal 2 kolom di HP, pilihan jenis ujian berupa kartu, header satu baris di HP |
| 2026-11-28 | Ditambah tata letak **Exam LyraPhi** (satu soal per layar, panel nomor soal), bisa dipilih di form mulai dan diganti saat ujian; kolom `exam_sessions.view` (migrasi `0007_exam_view.sql`), `POST /api/jlpt/{id}/view` |
| 2026-11-28 | Tahap 2 dan 3 selesai: halaman MVC `/jlpt` (pilih ujian, ujian, hasil + review), markup dan CSS reader, もんだい per jenis soal, timer, simpan otomatis, kunci tidak dikirim sebelum dikumpulkan, listening (audio dengan Range, gambar, transkrip di review). Pembersihan tambahan: kartu judul, context instruksi, label angka |
