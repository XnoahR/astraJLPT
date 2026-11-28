#!/usr/bin/env bash
# Start a throwaway AstraRust server (dev login, temporary database), run the
# browser tests against it, and stop it. Run from anywhere; needs a built
# astra-web (cargo build -p astra-web) and `npm install` in this folder.
set -euo pipefail
cd "$(dirname "$0")"
root="$(cd .. && pwd)"
port="${ASTRA_E2E_PORT:-8790}"
data="$(mktemp -d)"
trap 'kill "$server" 2>/dev/null || true; rm -rf "$data"' EXIT

(cd "$root" && ASTRA_BIND="127.0.0.1:$port" ASTRA_PUBLIC_URL="http://127.0.0.1:$port" \
  ASTRA_DATA_DIR="$data" ASTRA_DEV_LOGIN=1 ASTRA_ADMIN_DISCORD_IDS=dev:admin RUST_LOG=warn \
  ./target/debug/astra-web) &
server=$!
for _ in $(seq 1 60); do curl -fs -o /dev/null "http://127.0.0.1:$port/" && break; sleep 0.5; done

ASTRA_E2E_URL="http://127.0.0.1:$port" node --test ./*.test.cjs
