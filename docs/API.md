# API publik astraJLPT

API baca-saja untuk aplikasi lain di komunitas, misalnya tracker JLPT. Isinya sama dengan halaman [`/leaderboard`](https://astra.philiaspace.my.id/leaderboard). Keputusan dan latar belakangnya ada di [PRD 012](PRD/012-leaderboard.md).

Untuk LLM atau coding agent (Claude, ChatGPT, Cursor, dan sejenisnya), tempelkan [`API-LLM.md`](API-LLM.md): versi bahasa Inggris yang lengkap dengan tipe TypeScript, aturan pemakaian, dan contoh client.

- **Base URL:** `https://astra.philiaspace.my.id`
- **Tanpa key.** CORS terbuka (`Access-Control-Allow-Origin: *`), jadi bisa dipanggil langsung dari browser.
- **Cache 60 detik.** Jawaban yang sama dipakai ulang selama 60 detik (`Cache-Control: public, max-age=60`). Memanggil lebih sering tidak membuat data lebih baru.
- **Batas:** 60 permintaan per menit per alamat IP. Kalau lewat, jawabannya `429` dengan header `Retry-After` (detik).
- **Privasi:** hanya nama tampilan dan avatar Discord. Discord ID dan id user internal tidak pernah dikirim. User yang memilih disembunyikan dari peringkat, atau diblokir, tidak muncul.

## `GET /api/public/leaderboard`

### Parameter query

| Parameter | Nilai | Default | Keterangan |
|---|---|---|---|
| `board` | `jlpt`, `week`, `cards` | `jlpt` | Papan yang diambil |
| `level` | `N5`, `N4`, `N3`, `N2`, `N1` (huruf kecil boleh) | level yang paling ramai | Hanya untuk `board=jlpt`; diabaikan di papan lain |
| `limit` | 1–100 | 50 | Jumlah baris |
| `lang` | `id`, `en` | `id` | Bahasa teks (`title`, `note`, `display`) |

Nilai yang tidak dikenal dijawab `400` dengan `{"error": "..."}`.

### Papan

| `board` | Isi | Urutan |
|---|---|---|
| `jlpt` | Nilai terbaik tiap orang di ujian Mode JLPT jenis JLPT (ujian lengkap), per level | persentase benar, lalu waktu tercepat |
| `week` | Jumlah soal yang dijawab sejak Senin 00:00 WIB: paper, ujian, dan kartu latihan | jumlah jawaban |
| `cards` | Kartu Kotoba dan Bunpou yang terakhir kali dijawab benar di kuis | jumlah kartu |

Peringkat memakai *competition ranking*: hasil yang sama berbagi peringkat (1, 2, 2, 4).

### Jawaban

```json
{
  "board": "jlpt",
  "level": "N4",
  "week_start": null,
  "lang": "id",
  "title": "Ujian JLPT · N4",
  "note": "Nilai terbaik tiap orang di ujian Mode JLPT jenis JLPT (ujian lengkap), level N4.",
  "url": "https://astra.philiaspace.my.id/leaderboard?board=jlpt&level=N4",
  "generated_at": 1796091768000,
  "total": 23,
  "rows": [
    {
      "rank": 1,
      "name": "Mavis",
      "avatar": "https://cdn.discordapp.com/avatars/…/….png?size=64",
      "score": { "correct": 60, "total": 77, "percent": 77.9, "time_ms": 3723000, "finished_at": 1796000000000 },
      "display": { "value": "78%", "detail": "60/77 benar · 1:02:03 · 2026-11-29" }
    }
  ]
}
```

| Field | Keterangan |
|---|---|
| `level` | Level papan `jlpt`; `null` di papan lain |
| `week_start` | Tanggal Senin awal minggu (WIB, `YYYY-MM-DD`) untuk papan `week`; `null` di papan lain |
| `url` | Halaman papan ini di situs, untuk tautan "lihat semua" |
| `generated_at` | Kapan jawaban dibuat (unix milidetik). Bisa sampai 60 detik lebih tua dari waktu permintaan |
| `total` | Jumlah orang di papan ini (bisa lebih dari `rows`) |
| `rows[].avatar` | URL avatar Discord, atau `null` |
| `rows[].score` | Angka mentah, bentuknya tergantung papan (lihat di bawah) |
| `rows[].display` | Teks siap tampil, sama seperti di situs, dalam bahasa `lang` |

`score` per papan:

| `board` | Field |
|---|---|
| `jlpt` | `correct`, `total` (jumlah soal ujian), `percent` (1 desimal), `time_ms` (waktu mengerjakan), `finished_at` (unix milidetik) |
| `week` | `answers` (total), `paper`, `exam`, `practice` |
| `cards` | `known` (total), `kotoba`, `bunpou` |

### Contoh

```js
const res = await fetch('https://astra.philiaspace.my.id/api/public/leaderboard?board=week&limit=10');
if (res.status === 429) {
  // coba lagi setelah res.headers.get('Retry-After') detik
}
const board = await res.json();
for (const r of board.rows) console.log(r.rank, r.name, r.score.answers);
```

```sh
curl 'https://astra.philiaspace.my.id/api/public/leaderboard?board=jlpt&level=N3&limit=5&lang=en'
```

Sebutkan sumbernya ("data dari astraJLPT") dan tautkan ke `url` kalau menampilkan papan ini.
