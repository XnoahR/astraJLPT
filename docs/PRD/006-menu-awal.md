# PRD 006 — Menu awal

Status: selesai · Fase: 4

## Tujuan
Halaman pertama yang dibuka user adalah menu untuk memilih mode belajar, bukan langsung katalog level reader.

## Keputusan
| Hal | Keputusan |
|---|---|
| Alamat | `/` menjadi menu (MVC, `routes/home.rs`). Katalog level reader tetap di `/index.html` |
| Menu aktif | **Latihan** (`/latihan`: Paper, Kotoba, Bunpou; lihat PRD 007) dan **Ujian** (`/jlpt`, bank soal) |
| Menu nanti | **Flashcard** dan **Review** tampil redup dengan label "segera", belum bisa diklik |
| Tampilan | Gaya halaman awal reader (judul, ornamen ✧, kartu, catatan kaki), kartu dengan kanji vertikal 練習 · 試験 · 単語 · 復習. Gambar hanafuda reader tidak dipakai karena label level (N5…N1) tercetak di gambarnya |
| Pengaturan | Panel pengaturan katalog reader (tema, timer, browser), diambil dari `index.html` saat server mulai |
| Logo | `astra.js` mengarahkan logo astraJLPT di semua halaman ke `/` |

## Menambah menu
Tambahkan baris di `MENU` (`crates/astra-web/src/routes/home.rs`) dan teks `home.<kunci>` serta `home.<kunci>_desc` di `i18n/app.json`. Menu tanpa link tampil sebagai "segera".

## Riwayat
| Tanggal | Perubahan |
|---|---|
| 2026-11-28 | Dibuat: menu Latihan dan Ujian; Flashcard dan Review sebagai "segera" |
| 2026-11-28 | Latihan membuka hub `/latihan` (Paper, Kotoba, Bunpou, Kanji segera) |
