#!/bin/sh
# Builds the program for one system and packs it for a release, into dist/.
#   sh scripts/release/package.sh linux-x64        or linux-arm64, macos-arm64, macos-x64, windows-x64; after scripts/web.sh
#   sh scripts/release/package.sh finish           the installers and the checksums, once all archives are in dist/
set -eu
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/Cargo.toml)
mkdir -p dist

if [ "$1" = finish ]; then
  # Each installs the release that it is part of.
  sed "s/^release=\"\"\$/release=\"$version\"/" scripts/release/install.sh > "dist/rrtisan-$version-installer.sh"
  sed "s/^  \\\$release = ''\$/  \$release = '$version'/" scripts/release/install.ps1 > "dist/rrtisan-$version-installer.ps1"
  grep -q "^release=\"$version\"" "dist/rrtisan-$version-installer.sh"
  grep -q "release = '$version'" "dist/rrtisan-$version-installer.ps1"
  cd dist
  rm -f "rrtisan-$version-checksums.txt"
  # macOS has the other of the two.
  if command -v sha256sum >/dev/null 2>&1; then sum=sha256sum; else sum="shasum -a 256"; fi
  # In text mode there are two spaces before the name on every system.
  $sum "rrtisan-$version"-* | sed 's/ \*/  /' > sums.tmp
  mv sums.tmp "rrtisan-$version-checksums.txt"
  cat "rrtisan-$version-checksums.txt"
  exit
fi

case $1 in
  # With musl the program needs no library of the system and runs on every distribution.
  linux-x64) target=x86_64-unknown-linux-musl ;;
  linux-arm64) target=aarch64-unknown-linux-musl ;;
  macos-arm64) target=aarch64-apple-darwin ;;
  macos-x64) target=x86_64-apple-darwin ;;
  windows-x64) target=x86_64-pc-windows-msvc ;;
  *)
    echo "no such system: $1" >&2
    exit 1
    ;;
esac
case $1 in
  linux-*)
    sh scripts/release/helper.sh "target/helper-$1"
    RRTISAN_HELPER=$PWD/target/helper-$1
    export RRTISAN_HELPER
    ;;
esac
(cd crates && cargo build --release --locked -p rrtisan --target "$target" --config 'profile.release.strip=true')

name=rrtisan-$version-$1
rm -rf "dist/$name"
mkdir -p "dist/$name"
cp -R examples "dist/$name/"
cp LICENSE docs/THIRD_PARTY_NOTICES.md "dist/$name/"
cd dist
if [ "$1" = windows-x64 ]; then
  cp "../target/$target/release/rrtisan.exe" "$name/"
  7z a -tzip -bso0 "$name.zip" "$name"
else
  cp "../target/$target/release/rrtisan" "$name/"
  # Without the names of the people and groups of this machine.
  tar --uid 0 --gid 0 --uname '' --gname '' -czf "$name.tar.gz" "$name" 2>/dev/null ||
    tar --owner=0 --group=0 --numeric-owner -czf "$name.tar.gz" "$name"
fi
rm -rf "$name"
ls -l "$name".*
