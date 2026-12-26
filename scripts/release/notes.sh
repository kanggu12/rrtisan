#!/bin/sh
# Prints the notes of a release, which are its section of CHANGELOG.md, and fails unless the tag, the program, the chart, the
# changelog and CITATION.cff name the same version.
#   sh scripts/release/notes.sh v1.2.3
set -eu
cd "$(dirname "$0")/../.."
version=${1#v}
program=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/Cargo.toml)
[ "$version" = "$program" ] || { echo "the tag is $1 and crates/Cargo.toml has $program" >&2; exit 1; }
for file in CITATION.cff deploy/helm/rrtisan/Chart.yaml; do
  grep -q "^version: $version\$" $file || { echo "$file has another version" >&2; exit 1; }
done
grep -q "^appVersion: \"$version\"\$" deploy/helm/rrtisan/Chart.yaml || { echo "the chart runs another version" >&2; exit 1; }
# The addresses at the end of the file belong to no section.
notes=$(awk -v v="[$version]" '/^## / { on = $2 == v; next } /^\[[^]]*\]: / { next } on' CHANGELOG.md)
[ -n "$notes" ] || { echo "CHANGELOG.md has no section for $version" >&2; exit 1; }
# GitHub breaks the lines of a release where they end in the file, so a paragraph has to be one line.
notes=$(printf '%s\n' "$notes" | awk '
  /^$/ || /^[-#|]/ { if (line != "") print line; line = $0; if (/^$/) print ""; next }
  { sub(/^ +/, ""); line = line == "" ? $0 : line " " $0 }
  END { if (line != "") print line }')
# Links that lead from the changelog into the repository have to be whole in a release. The others have a colon or begin
# with a number sign.
printf '%s\n' "$notes" | sed -e '/./,$!d' -e "s|](\([^):#][^):]*\))|](https://github.com/kanggu12/rrtisan/blob/v$version/\1)|g"
