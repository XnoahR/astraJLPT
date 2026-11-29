# Deploy ke VPS

Server: Ubuntu 22.04, user `philia`. astraJLPT berjalan sebagai service systemd di `127.0.0.1:8787`, Caddy (Docker, host network) menangani HTTPS untuk `astra.philiaspace.my.id`. Media dan backup database ada di bucket S3 (Neo Object Storage).

## Susunan di VPS
| Path | Isi |
|---|---|
| `~/astrajlpt` | repo ini, branch `main`, build `target/release/` |
| `~/astrajlpt/.env` | konfigurasi produksi (lihat `env.production.example`), `chmod 600` |
| `~/astrajlpt/data/` | `astra.db` (SQLite) dan `secret.key` |
| `~/astraJLPT-Editorial` | clone dangkal repo editorial (reader + editorial-json) |

## Pertama kali
1. `rustup` untuk user philia; `git clone https://github.com/XnoahR/astraJLPT ~/astrajlpt` (branch `main`); `git clone --depth 1 https://github.com/astraJLPT/astraJLPT-Editorial ~/astraJLPT-Editorial`.
2. `.env` dari `env.production.example`; database awal disalin (atau kosong, lalu `astra-import`).
3. `cargo build --release -p astra-web -p astra-import`.
4. Salin `astrajlpt.service`, `astrajlpt-backup.service`, `astrajlpt-backup.timer` ke `/etc/systemd/system/`, lalu `sudo systemctl daemon-reload && sudo systemctl enable --now astrajlpt astrajlpt-backup.timer`.
5. Caddy: perintah `docker run` di kepala `Caddyfile`.
6. DNS `astra.philiaspace.my.id` → IP VPS (Cloudflare: DNS only). Discord OAuth2 redirect `https://astra.philiaspace.my.id/auth/discord/callback`.

## Update
`~/astrajlpt/deploy/update.sh` (pull `main`, build, restart).

## Operasional
- Log: `journalctl -u astrajlpt -f`
- Backup manual: `cd ~/astrajlpt && ./target/release/astra-import db-backup`; daftar: `db-backups`; pulihkan: `db-restore <key> --out /tmp/x.db`, hentikan service, ganti `data/astra.db`, jalankan lagi.
- Jadwal backup: `systemctl list-timers astrajlpt-backup.timer`
- Konsol superadmin (`/admin/raychi`): jalankan `./target/release/astra-import admin-hash`, tempel baris yang dicetak ke `.env` (dengan tanda kutip tunggalnya), lalu `sudo systemctl restart astrajlpt`. Ganti password dengan cara yang sama.
