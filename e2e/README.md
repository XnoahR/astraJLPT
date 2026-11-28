# Tes browser (e2e)

Tes yang membuka reader sungguhan di Chromium headless: terjemahan dan widget (Fase 0) serta sinkronisasi progres antarperangkat dan konflik (Fase 1).

```sh
cargo build -p astra-web          # dari folder AstraRust
cd e2e
npm install                       # hanya playwright-core, tanpa mengunduh browser
./run.sh                          # server sementara + database sementara, lalu semua tes
```

Browser: `ASTRA_E2E_CHROME=/path/ke/chrome`, atau otomatis memakai Chromium dari cache Playwright (`~/.cache/ms-playwright`). Kalau belum ada: `npx playwright-core install chromium`.

Tes ini tidak dijalankan oleh `cargo test` karena butuh browser.
