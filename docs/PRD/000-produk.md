# 000 — Produk: tujuan, pengguna, prinsip

Status: disepakati

## Tujuan

Platform belajar JLPT untuk pelajar umum dan komunitas Discord **Philia Space**, yaitu komunitas belajar bahasa Jepang lewat immersion dan metode tradisional.

Situs astraJLPT yang sekarang sudah bagus untuk latihan dan review. AstraRust **tidak menggantinya**, tapi menambahkan hal-hal yang butuh server:

- akun (login Discord) dan progres yang tersimpan lintas perangkat,
- flashcard dan mining kosakata ke Anki,
- tutor dan analisis oleh AI,
- integrasi dengan komunitas Discord.

## Pengguna

- **Pelajar JLPT** yang latihan soal per paper atau per section.
- **Anggota Philia Space** yang membaca dengan kamus popup (Yomitan, atau Hachidori sebagai penggantinya) dan mining kosakata ke Anki lewat AnkiConnect dengan note type Kiku, Lapis, atau Senren.
- **Admin** yang mengatur provider dan model AI, API key, serta batas pemakaian.

## Prinsip

1. **Reader astraJLPT adalah tampilan utama.** UI latihan tidak digambar ulang. Fitur baru menempel di reader lama atau memakai CSS, font, dan palet warnanya.
2. **Repo astraJLPT-Editorial tidak diubah oleh AstraRust.** File di sana terikat hash (`verify.py`). Semua tambahan (script sinkronisasi, terjemahan UI) disuntikkan oleh server Rust saat menyajikan halaman.
3. **Tanpa login tetap jalan seperti sekarang.** Login hanya menambah fitur.
4. **Fokus ke JLPT dulu.** Fitur komunitas disiapkan strukturnya, tapi belum dikerjakan.
5. **Ramah kamus popup.** Teks soal tetap berupa teks HTML biasa yang bisa di-hover dan diseleksi, tanpa ditutup overlay, canvas, atau gambar.

## Keputusan

| Topik | Keputusan |
|---|---|
| Latihan & review | Reader astraJLPT yang sekarang, apa adanya |
| Bahasa UI | Indonesia (default) dan Inggris, bisa diganti user, termasuk UI reader lama |
| Kamus popup | Yomitan dan Hachidori harus tetap bekerja di reader |
| Mining ke Anki | Prioritas, lewat AnkiConnect, dengan preset Kiku, Lapis, Senren dan pemetaan bebas |
| Flashcard | Mulai dengan deck dummy; nanti impor dari deck Anki milik sendiri |
| AI | Penjelasan soal, tutor, analisis kelemahan |
| Soal buatan AI | Di-pause |
| Discord | Login sekarang; role otomatis disiapkan nanti |
| Level / XP | Ditunda |
| Leaderboard | Dikerjakan 2026-11-29 (PRD 012): nilai ujian Mode JLPT per level (waktu hanya sebagai penentu urutan nilai sama), keaktifan minggu ini, kartu hafal |
| Backend | Rust (Axum) + SQLite |
| Frontend baru | Template server (Askama) + JavaScript vanilla, memakai CSS reader lama |
| Deploy | Lokal dulu; nanti VPS: satu binary + Caddy (HTTPS) + systemd |

## Pertanyaan terbuka

1. **Fairness nilai:** kunci jawaban publik dan reader menilai di browser. Karena itu papan nilai di leaderboard hanya memakai ujian Mode JLPT (dinilai di server, kunci tidak dikirim sebelum dikumpulkan). Papan mingguan menghitung jumlah jawaban, bukan benar-salah, jadi bisa digelembungkan dengan asal menjawab; diterima karena tujuannya mendorong keaktifan.
2. **Domain dan VPS:** spesifikasi VPS dan domain/subdomain yang akan dipakai.

## Riwayat

| Tanggal | Perubahan |
|---|---|
| 2026-11-28 | Dibuat dari diskusi pre-dev (sebelumnya `docs/PREDEV.md`) |
