#!/usr/bin/env bash
# Update the VPS to the latest main: pull, build, restart. Run as philia in ~/astrajlpt.
set -euo pipefail
# Non-interactive SSH shells do not load rustup's PATH.
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
cd "$(dirname "$0")/.."
git fetch --quiet origin
git checkout --quiet main
git pull --ff-only --quiet origin main
(cd ../astraJLPT-Editorial && git pull --ff-only --quiet) || echo "editorial: pull skipped"
cargo build --release --quiet -p astra-web -p astra-import
sudo systemctl restart astrajlpt
sleep 2
systemctl --no-pager --lines=5 status astrajlpt | head -12
