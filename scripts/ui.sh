#!/bin/sh
# Runs the tests of the pages in one browser on this machine, against a server of their own.
#   sh scripts/ui.sh [test ...]        tests of test/ui without the ending; BROWSER=firefox or webkit for another one
set -eu
cd "$(dirname "$0")/.."
log=$(mktemp)
target/release/rrtisan serve --no-open --port 0 > "$log" &
server=$!
trap 'kill $server 2>/dev/null || true; rm -f "$log"' EXIT
# The first line has the address, with the port that was free.
for _ in 1 2 3 4 5 6 7 8 9 10; do
  URL=$(sed -n 's/^rrtisan .* at \(http.*\)$/\1/p' "$log")
  [ -n "$URL" ] && break
  sleep 0.3
done
export URL
bad=0
[ $# -gt 0 ] || set -- first runs cores turns marks view editor pages study figure race paths gone layout plain agent
for t in "$@"; do
  echo "== $t"
  node "test/ui/$t.mjs" || bad=1
done
exit $bad
