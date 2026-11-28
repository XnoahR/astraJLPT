# PRD 007 — Latihan Kotoba dan Bunpou

Status: selesai (Kanji menyusul) · Fase: 5

## Tujuan
Latihan untuk mempelajari kosakata dan tata bahasa, terpisah dari paper. Bahannya isi deck Anki Philia Space (arti, audio, pitch, contoh kalimat, klip anime, rumus, nuansa), disajikan lebih nyaman daripada kartu Anki dan dilengkapi kuis.

## Keputusan
| Hal | Keputusan |
|---|---|
| Letak | Menu awal → **Latihan** (`/latihan`) → Paper (katalog reader), **Kotoba**, **Bunpou**, Kanji (segera) |
| Bentuk | Latihan sendiri, bukan model paper JLPT |
| Alur | Pilih level → pilih bab → **Pelajari** (kartu satu per satu) → **Kuis** |
| Jawaban kuis | Campuran: pilihan ganda (arti, kata dari arti, dengar, isi kalimat) dan **ketik** cara baca (romaji otomatis jadi kana, kana juga diterima) |
| Jawaban salah | Diulang di akhir sesi sampai benar; jawaban pertama per kartu dicatat di akun (`deck_progress`) untuk Review/Flashcard nanti |
| Sumber deck | Ekspor `.apkg` di `~/Immersion/Anki` (`astra-import philia`), bisa diulang setiap deck diekspor lagi |
| Kanji | Nanti, menunggu deck Kanji lebih lengkap (sekarang baru N5) |
| Tampilan | Desain web sendiri, **bukan salinan note type Anki**. Gaya Minimalism & Swiss (dipilih dengan skill UI/UX): grid, skala tipografi jelas, garis tipis, aksen hanya untuk status/progres/kata yang dipelajari. Semua warna dari variabel tema reader. Ikon SVG, fokus keyboard terlihat, target sentuh ≥ 44px di HP, `prefers-reduced-motion` dihormati |
| Klip anime | Disimpan lokal di `data/deck/` (±1,2 GB), hanya untuk user login. Akses lewat `/latihan/media/`, jadi bisa dipindah ke object storage (mis. Cloudflare R2) nanti tanpa mengubah halaman |

## Data
| Deck (.apkg) | Note type | Bab |
|---|---|---|
| Philia Space Kotoba Deck | Kotoba Philia | N5–N4, Minna 第N課 (25 per level) |
| Philia Space Kotoba Deck - N3 Soumatome | Kotoba N3 Philia | N3, 75 scene (外食 · Makan di luar, …) |
| Philia Space Bunpou Deck | Bunpo N3 | N5–N4 per 5 bab Minna (第1〜5課), N3 Soumatome per minggu (第一週) |
| Philia Space Bunpou - 日本語の森 N3・N2・N1 | Bunpo Mori | per 15 pola (パート1, …) |

Isi kartu dibersihkan saat import: hanya tag format sederhana yang disimpan, furigana Anki (`漢字[かんじ]`) jadi `<ruby>`, dan media yang dipakai kartu disalin. Kartu disimpan sebagai JSON (`astra_core::deck::Card`) di tabel `deck_notes`.

## Kuis
- 20 soal per sesi (atau sebanyak kartu di bab). Kartu yang belum pernah dijawab atau terakhir salah didahulukan.
- Kotoba: arti, kata dari arti, cara baca (ketik), dengar audio kata.
- Bunpou: arti, pola dari arti, isi kalimat (pola di contoh kalimat dikosongkan; pengecoh dari pola lain di level yang sama).
- Pengecoh diambil dari kartu lain di level yang sama.
- Setelah menjawab: kartu ringkas (kata, bacaan, arti, audio, satu contoh).

## Riwayat
| Tanggal | Perubahan |
|---|---|
| 2026-11-28 | Dibuat: import deck, hub Latihan, daftar bab dengan progres, halaman Pelajari, kuis, progres per kartu |
| 2026-11-28 | Diperbaiki: audio N3 dan klip 日本語の森 yang memakai `<audio src>` ikut di-import |
| 2026-11-28 | Tampilan dirancang ulang (Swiss): daftar bab dengan baris statistik; Pelajari dua kolom (panel kata sticky dengan notasi pitch garis atas, detail per bagian); kuis satu kolom dengan langkah, petunjuk tombol, umpan balik inline. Unsur desain note type (Ayumu, gelombang, kotak 原稿用紙, strip film) dibuang |
