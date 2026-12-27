#!/bin/sh
# Everything that has to hold before a change goes in, and what CI runs on every system.
set -eu
cd "$(dirname "$0")/.."
step() { printf '\n== %s\n' "$*"; }
[ -d web/node_modules ] || (cd web && npm ci --no-audit --no-fund)

step "layout of the code"
(cd crates && cargo fmt --all --check)
# Markdown is wrapped by hand.
node web/node_modules/prettier/bin/prettier.cjs --config web/.prettierrc.json --check --log-level warn .github scripts test web '!**/*.md' '!**/package-lock.json'
step "the pages"
sh scripts/web.sh
(cd web && npm run --silent lint && npm run --silent test)
node test/ui/words.mjs
step "the engine and the program"
# What runs on a graphics card is checked in as its compiler gave it.
sh scripts/gpu.sh check
(
  cd crates
  cargo clippy --locked --all-targets -- -D warnings
  # Without --release, so that an overflow is an error.
  cargo test --locked --quiet
  cargo build --release --locked -p rrtisan
)
step "the server"
node test/server/server.mjs
