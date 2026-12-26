#!/bin/sh
# Installs the archive in dist/ with the install script for this system, the way people do, from a server on this machine.
# It writes into the home folder and, on Windows, into the user's path: for machines of CI and containers.
#   sh scripts/release/tryinstall.sh        after scripts/release/package.sh
set -eu
[ "${CI:-}" = true ] || { echo "this installs rrtisan for the user; set CI=true in a container" >&2; exit 1; }
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/Cargo.toml)
try=$(mktemp -d)
mkdir "$try/dist"
cp dist/rrtisan-* "$try/dist/"
sh scripts/release/package.sh finish
python=$(command -v python3 || command -v python)
"$python" -m http.server 8011 --bind 127.0.0.1 --directory dist > "$try/log" 2>&1 &
server=$!
trap 'kill $server 2>/dev/null || true' EXIT
RRTISAN_BASE_URL=http://127.0.0.1:8011
export RRTISAN_BASE_URL
script=$RRTISAN_BASE_URL/rrtisan-$version-installer
curl -fsS --retry 10 --retry-connrefused -o /dev/null "$script.sh"

if [ "${OS:-}" = Windows_NT ]; then
  # In both shells that people have. The second time there is a program to replace, and it runs.
  for shell in powershell pwsh; do
    "$shell" -NoProfile -Command "irm $script.ps1 | iex; if ((rrtisan --version) -ne 'rrtisan $version') { exit 1 }; Start-Process -WindowStyle Hidden rrtisan 'serve --no-open'"
  done
  # What a new window gets.
  pwsh -NoProfile -Command "\$env:Path = [Environment]::GetEnvironmentVariable('Path', 'User'); if ((rrtisan --version) -ne 'rrtisan $version') { exit 1 }"
  taskkill //F //IM rrtisan.exe
  # Into a folder whose name means something to PowerShell, and a second time over what is there.
  for _ in 1 2; do
    RRTISAN_BIN_DIR='a b [x]' powershell -NoProfile -Command "cd '$(cygpath -w "$try")'; irm $script.ps1 | iex; if ((& (Convert-Path -LiteralPath 'a b [x]\rrtisan.exe') --version) -ne 'rrtisan $version') { exit 1 }"
  done
else
  # A shell that does not find the folder yet is told of it once, however often this is done.
  export SHELL=/bin/bash
  file=$HOME/.bashrc
  if [ "$(uname -s)" = Darwin ]; then
    # A bash with a file of the older name keeps it.
    file=$HOME/.profile
    rm -f "$HOME/.bash_profile" "$HOME/.bash_login"
    touch "$file"
  fi
  for _ in 1 2; do curl -fsSL "$script.sh" | PATH=/usr/bin:/bin:/usr/sbin:/sbin sh; done
  # shellcheck disable=SC2016
  test "$(grep -cxF 'export PATH="$HOME/.local/bin:$PATH"' "$file")" = 1
  test "$("$HOME/.local/bin/rrtisan" --version)" = "rrtisan $version"
  "$python" scripts/release/tryterminal.py "$script.sh"
  # Over one that runs.
  "$HOME/.local/bin/rrtisan" serve --no-open > /dev/null &
  running=$!
  curl -fsSL "$script.sh" | sh
  kill $running
  # What cannot work says why, and changes nothing. A script that was cut off does nothing at all.
  mkdir -p "$try/folder/rrtisan"
  refuses() {
    if curl -fsSL "$script.sh" | env "$2" "$3" sh > "$try/said" 2>&1; then echo "it went on where $1" >&2; exit 1; fi
    grep -q "$1" "$try/said" || { cat "$try/said" >&2; exit 1; }
  }
  refuses "is a folder" -- "RRTISAN_BIN_DIR=$try/folder"
  refuses "there is no HOME" -u HOME
  refuses "there is no such file" -- "RRTISAN_BASE_URL=$RRTISAN_BASE_URL/nowhere"
  test -z "$(ls "$try/folder/rrtisan")"
  curl -fsSL "$script.sh" | head -c 2500 | RRTISAN_BIN_DIR=$try/cut sh > /dev/null 2>&1 || :
  test ! -e "$try/cut"
  # A file that has been changed on the way is not installed.
  for f in dist/*.tar.gz; do printf x >> "$f"; done
  if curl -fsSL "$script.sh" | RRTISAN_BIN_DIR=$try/no sh; then echo "it took a changed file" >&2; exit 1; fi
  test ! -e "$try/no"
fi
# The archives as they were: the release makes its own checksums over all of them.
rm -f dist/rrtisan-*
cp "$try"/dist/* dist/
echo "installed as people would"
