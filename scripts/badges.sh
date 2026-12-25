#!/bin/sh
# Writes the badges of the README into docs/assets/badges, and the newest release into the commands that name one.
# GitHub shows pictures from elsewhere through a proxy that gives up after a few seconds, and shields.io often takes
# longer. A file in the repository has no such wait. Run it once CHANGELOG.md has the section of a release: make badges
set -eu
cd "$(dirname "$0")/.."
dir=docs/assets/badges
mkdir -p "$dir"
# "Unreleased" has no digit after its bracket.
version=$(awk '/^## \[[0-9]/ { gsub(/[][]/, "", $2); print $2; exit }' CHANGELOG.md)
[ -n "$version" ] || { echo "CHANGELOG.md names no release" >&2; exit 1; }

# badge NAME LABEL-MESSAGE-COLOR
badge() {
  curl -fsS --retry 3 --max-time 30 -o "$dir/$1.tmp" "https://img.shields.io/badge/$2"
  # An error page must not take the place of the badge there is.
  grep -q '<svg' "$dir/$1.tmp" || { echo "no picture for $1" >&2; exit 1; }
  mv "$dir/$1.tmp" "$dir/$1.svg"
}
badge release "release-v$version-1f7a99"
badge license "license-MIT-555"
badge runs-on "runs%20on-Linux%20%7C%20macOS%20%7C%20Windows-555"
badge demo-dark "Try%20it%20in%20the%20browser-1f7a99?style=for-the-badge"
badge demo-light "Try%20it%20in%20the%20browser-14607a?style=for-the-badge"

for f in README.md docs/install.md; do
  sed -E -e "s/alt=\"Release v[0-9][0-9.]*\"/alt=\"Release v$version\"/" \
    -e "s|rrtisan/releases/download/v[0-9]+\.[0-9]+\.[0-9]+/|rrtisan/releases/download/v$version/|g" \
    -e "s|rrtisan-[0-9]+\.[0-9]+\.[0-9]+-|rrtisan-$version-|g" "$f" > "$f.tmp"
  mv "$f.tmp" "$f"
done
echo "badges and commands of $version"
