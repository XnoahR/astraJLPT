# PRD 008 — Media di S3

Status: siap dipakai (menunggu bucket dan kredensial) · Fase: 5

## Tujuan
Audio, gambar, dan klip (deck latihan ±1,2 GB, bank soal JLPT ±260 MB) tidak lagi bergantung pada disk dan bandwidth server.

## Keputusan
| Hal | Keputusan |
|---|---|
| Layanan | **Neo Object Storage (Biznet Gio)**, kompatibel S3: endpoint `https://nos.wjv-1.neo.id`, path style, bucket `astrajlpt-media`. Kode mendukung S3 apa pun (AWS secara default). Sempat dipilih Cloudflare R2, lalu diganti ke S3 |
| Akses | **Bucket publik** (baca saja). Media bisa dibuka tanpa login oleh siapa pun yang tahu URL-nya (dipilih sadar; lisensi klip anime dan audio japanesetest4you belum diputuskan) |
| Dipakai di | **Selalu cloud** begitu bucket dikonfigurasi, di lokal maupun VPS. Tanpa konfigurasi, media disajikan dari `data/` (cadangan) |

## Susunan bucket
| Kunci | Sumber |
|---|---|
| `deck/<file>` | `data/deck/` (deck Philia Space, `astra-import philia`) |
| `bank/<path>` | `data/bank/` (bank soal JLPT, `astra-import lyraphi`) |

`import-report.json` dan file berawalan titik tidak diunggah.

## Cara kerja
- `astra-import media-sync [deck|bank]` mengunggah folder ke bucket (16 file sekaligus, dicoba ulang 3 kali). File yang sudah ada dengan ukuran sama dilewati.
- `astra-import philia` dan `astra-import lyraphi` otomatis menjalankan sync untuk foldernya kalau `ASTRA_S3_*` sudah diisi.
- Halaman memakai `site::media_url(prefix, path)`: URL bucket (`ASTRA_MEDIA_URL`; kalau kosong, otomatis `https://<bucket>.s3.<region>.amazonaws.com` untuk AWS atau `<endpoint>/<bucket>` untuk endpoint path style seperti NOS). Route lama `/latihan/media/…` dan `/jlpt/media/…` mengalihkan (307) ke bucket.
- Objek diunggah dengan `Content-Type` sesuai ekstensi dan `Cache-Control: public, max-age=604800`.

## Akses publik di NOS
Bucket policy hanya mengizinkan baca publik (`s3:GetObject`) untuk `astrajlpt-media/deck/*` dan `astrajlpt-media/bank/*`. ACL bucket privat: daftar isi, upload, dan hapus tanpa key ditolak. Jangan pakai ACL "public read/write" di panel (pernah membuat bucket bisa ditulis siapa pun).

## Backup database
- `astra-import db-backup [--keep-days N]`: snapshot konsisten (`VACUUM INTO`, aman saat server jalan), gzip, ke `backups/astra-YYYYMMDD-HHMMSS.db.gz`. Snapshot lebih tua dari N hari (default 14) dihapus; 3 terbaru selalu disimpan.
- `backups/` **privat** (di luar policy publik).
- Di VPS dijalankan timer systemd `astrajlpt-backup.timer` tiap 6 jam (`deploy/`).
- `db-backups` menampilkan daftar, `db-restore KEY --out PATH` mengunduh satu snapshot.

## Biaya (AWS)
Penyimpanan ±1,5 GB sekitar $0,04/bulan. Yang perlu diawasi adalah **transfer keluar**: 100 GB/bulan gratis, setelah itu sekitar $0,09–0,12/GB tergantung region. CloudFront di depan bucket (`ASTRA_MEDIA_URL`) bisa menekan biaya dan mempercepat akses.

## Menyiapkan (dilakukan pemilik akun AWS)
1. S3 → Create bucket (mis. `astrajlpt-media`, region dekat user, mis. `ap-southeast-1` Singapura atau `ap-southeast-3` Jakarta).
2. Bucket → Permissions: matikan *Block all public access*, lalu tambah bucket policy `s3:GetObject` untuk `arn:aws:s3:::<bucket>/*` (baca publik).
3. IAM → buat user khusus dengan izin `s3:ListBucket` (bucket) serta `s3:GetObject`, `s3:PutObject` (`<bucket>/*`), lalu buat access key.
4. Isi `.env`: `ASTRA_S3_BUCKET`, `ASTRA_S3_REGION`, `ASTRA_S3_ACCESS_KEY_ID`, `ASTRA_S3_SECRET_ACCESS_KEY` (dan `ASTRA_MEDIA_URL` kalau memakai CloudFront). Kredensial tidak di-commit.
5. `./target/debug/astra-import media-sync`, lalu restart server.

## Riwayat
| Tanggal | Perubahan |
|---|---|
| 2026-11-28 | Dibuat: konfigurasi S3 (AWS atau kompatibel), `media-sync`, sync otomatis setelah import, URL media dari bucket |
| 2026-11-28 | Memakai Neo Object Storage; URL publik otomatis untuk endpoint path style |
| 2026-11-28 | Backup database ke `backups/` (privat) tiap 6 jam; policy publik dipersempit ke `deck/*` dan `bank/*` |
