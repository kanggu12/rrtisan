#!/bin/sh
# Builds the engine for the browser and the web app around it.
set -eu
cd "$(dirname "$0")/.."
# Without the names of its functions, which are a tenth of the file and which nobody sees.
cargo build --release --locked -p rrtisan-wasm --target wasm32-unknown-unknown --target-dir target/wasm --config 'profile.release.strip=true'
cp target/wasm/wasm32-unknown-unknown/release/rrtisan_wasm.wasm web/src/engine/rrtisan.wasm
cd web
[ -d node_modules ] || npm ci --no-audit --no-fund
npx tsc --noEmit -p .
npx vite build --logLevel warn
# Whoever gets the pages gets the licenses of what is in them, from the program as well, which carries them.
cat ../LICENSE ../docs/THIRD_PARTY_NOTICES.md > dist/licenses.txt
