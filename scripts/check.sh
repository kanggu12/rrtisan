#!/bin/sh
# Everything that has to hold before a change goes in, and what CI runs on every system.
set -eu
cd "$(dirname "$0")/.."
step() { printf '\n== %s\n' "$*"; }
[ -d web/node_modules ] || (cd web && npm ci --no-audit --no-fund)

step "layout of the code"
cargo fmt --all --check
node web/node_modules/prettier/bin/prettier.cjs --check --log-level warn .
step "the pages, and the engine for browsers"
sh scripts/web.sh
(cd web && npm run --silent lint && npm run --silent test)
node test/ui/words.mjs
step "the engine and the program"
cargo clippy --locked --all-targets -- -D warnings
# Without --release, so that an overflow is an error.
cargo test --locked --quiet
cargo build --release --locked -p rrtisan
step "the program and WebAssembly give the same runs"
node test/engine/same.mjs
step "the server"
node test/server/server.mjs
