# 003 — Flashcard & mining ke Anki

Status: draf · Fase: 2

## Latar belakang

Anggota Philia Space mining kosakata ke Anki saat membaca, memakai kamus popup (Yomitan atau Hachidori) dan AnkiConnect. Soal JLPT adalah sumber kalimat yang bagus untuk mining.

## Cakupan

- **Mining via AnkiConnect (prioritas):** dari soal di reader, tombol "Tambah ke Anki" membuat kartu langsung di Anki milik user.
  - Browser user yang memanggil AnkiConnect (`http://127.0.0.1:8765`), bukan server, karena Anki berjalan di komputer user.
  - User memilih deck dan note type, lalu memetakan field (kalimat soal, kata, bacaan, arti, sumber paper/soal).
  - Preset pemetaan untuk note type **Kiku, Lapis, Senren**; note type lain bisa dipetakan bebas.
  - Panduan setup: menambahkan origin situs ke `webCorsOriginList` di config AnkiConnect.
  - Kartu yang sudah ditambahkan ditandai supaya tidak dobel.
- **Review flashcard di web** dengan penjadwalan FSRS (crate `fsrs`) untuk yang tidak memakai Anki.
- **Deck dummy** (±50 kartu dari kosakata soal N5/N4) untuk menguji alur review.
- Model data kartu kompatibel dengan Anki (note type, field, tag) supaya impor deck asli nanti tinggal memetakan.

## Di luar cakupan

- Impor deck Anki asli.
- Export `.apkg`.

## Kebutuhan

- Mining tidak boleh mengganggu Yomitan atau Hachidori yang aktif di halaman yang sama.
- Kalau AnkiConnect tidak terjangkau, tampilkan pesan yang menjelaskan cara setup-nya, bukan error mentah.

## Kriteria selesai

- Dari satu soal, kartu Lapis/Kiku/Senren yang benar terbentuk di Anki user dengan satu klik setelah setup.
- Deck dummy bisa direview di web dan jadwalnya mengikuti FSRS.

## Pertanyaan terbuka

1. **Field Kiku, Lapis, Senren:** nama dan isi field tiap note type harus dicek dari sumber resminya sebelum preset dibuat, termasuk field mana yang wajib diisi supaya kartu tampil benar (kalimat, kata target, bacaan, audio, gambar).
2. **Impor deck Anki asli:** lewat file `.apkg`/`.colpkg` yang diunggah, atau dibaca langsung lewat AnkiConnect?

## Riwayat

| Tanggal | Perubahan |
|---|---|
| 2026-11-28 | Dibuat. AnkiConnect jadi prioritas; Hachidori dicatat sebagai pengganti Yomitan; preset Kiku, Lapis, Senren |
