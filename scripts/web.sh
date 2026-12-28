#!/bin/sh
# Builds the pages into web/dist, from where the program takes them.
set -eu
cd "$(dirname "$0")/../web"
[ -d node_modules ] || npm ci --no-audit --no-fund
npx tsc --noEmit -p .
npx vite build --logLevel warn
# Whoever gets the pages gets the licenses of what is in them, from the program as well, which carries them.
cat ../LICENSE ../docs/THIRD_PARTY_NOTICES.md | gzip -9n > dist/licenses.txt.gz
