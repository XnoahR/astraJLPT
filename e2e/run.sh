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

# Imports into the throwaway folder never touch the media bucket
# (ASTRA_S3_BUCKET empty overrides .env).

# The practice test needs the Philia Space decks (cards only, no media).
if [ -d "${ASTRA_PHILIA_DIR:-$HOME/Immersion/Anki}" ]; then
  (cd "$root" && ASTRA_DATA_DIR="$data" ASTRA_S3_BUCKET= ./target/debug/astra-import philia --no-media >/dev/null)
fi

# The JLPT mode test needs the question bank; import it when the source is here.
if [ -f "$root/../Philia-Space/tools/migrate-ayumu/output/mondaiPhi_questions.sql" ]; then
  (cd "$root" && ASTRA_DATA_DIR="$data" ASTRA_S3_BUCKET= ./target/debug/astra-import lyraphi >/dev/null)
fi

# Superadmin console: a throwaway password for this run only.
export ASTRA_E2E_SUPER_PASSWORD="e2e-$(head -c 12 /dev/urandom | od -An -tx1 | tr -d ' \n')"
# Community bot endpoints: a throwaway token for this run only.
export ASTRA_E2E_BOT_TOKEN="e2e-bot-$(head -c 24 /dev/urandom | od -An -tx1 | tr -d ' \n')"
super_hash="$(cd "$root" && printf '%s\n' "$ASTRA_E2E_SUPER_PASSWORD" | ./target/debug/astra-import admin-hash | sed "s/^ASTRA_SUPERADMIN_PASSWORD_HASH='//; s/'$//")"

(cd "$root" && ASTRA_BIND="127.0.0.1:$port" ASTRA_PUBLIC_URL="http://127.0.0.1:$port" \
  ASTRA_DATA_DIR="$data" ASTRA_DEV_LOGIN=1 ASTRA_ADMIN_DISCORD_IDS=dev:admin RUST_LOG=warn \
  ASTRA_SUPERADMIN_PASSWORD_HASH="$super_hash" ASTRA_BOT_TOKEN="$ASTRA_E2E_BOT_TOKEN" \
  ./target/debug/astra-web) &
server=$!
for _ in $(seq 1 60); do curl -fs -o /dev/null "http://127.0.0.1:$port/" && break; sleep 0.5; done

ASTRA_E2E_URL="http://127.0.0.1:$port" node --test ${ASTRA_E2E_TESTS:-./*.test.cjs}
