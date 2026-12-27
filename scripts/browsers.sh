#!/bin/sh
# Runs the tests of the page in Firefox and WebKit. Both need libraries and a screen that few machines have, so they
# run in a container that is thrown away; it gets copies and can change nothing here.
#   sh scripts/browsers.sh [test ...]        tests of test/ui without the ending, such as editor or paths; without any, all of them
set -eu
cd "$(dirname "$0")/.."
version=$(node -p 'require("./test/ui/package.json").devDependencies.playwright')
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
cp target/release/rrtisan "$work/"
cp -r test/ui "$work/ui"
failed=0
for browser in ${BROWSERS:-firefox webkit}; do
  docker run --rm -v "$work:/in:ro" -e PROGRAM=/in/rrtisan -e BROWSER="$browser" -e PEN="${PEN:-}" -e TESTS="${*:-first runs cores turns marks view editor pages study figure race paths gone plain agent}" "mcr.microsoft.com/playwright:v$version-noble" sh -c '
    cp -r /in/ui /tmp/ui && cd /tmp/ui
    /in/rrtisan serve --no-open --port 8797 > /tmp/serve.log 2>&1 &
    sleep 1
    bad=0
    for t in $TESTS; do
      echo "== $BROWSER, $t"
      xvfb-run -a node "$t.mjs" > /tmp/out 2>&1 || bad=1
      grep -v "^ok" /tmp/out | tail -25
      echo "$(grep -c "^ok" /tmp/out) checks passed"
    done
    exit $bad' || { echo "$browser failed"; failed=1; }
done
exit $failed
