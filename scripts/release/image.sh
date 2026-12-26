#!/bin/sh
# The image of scripts/release/Dockerfile, from the Linux archives in dist/. It lays out target/image for docker, with one folder
# for each processor, and tries the image of this machine the way people use it.
#   sh scripts/release/image.sh          after scripts/release/package.sh linux-x64 or linux-arm64, or both
#   sh scripts/release/image.sh lay      only the folder
set -eu
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/Cargo.toml)
rm -rf target/image
mkdir -p target/image
cp scripts/release/Dockerfile target/image/
for pair in x64:amd64 arm64:arm64; do
  name=rrtisan-$version-linux-${pair%:*}
  [ -f "dist/$name.tar.gz" ] || continue
  mkdir "target/image/${pair#*:}"
  # The examples are in the program as well.
  tar -xzf "dist/$name.tar.gz" -C "target/image/${pair#*:}" --strip-components=1 --exclude "$name/examples"
done
[ "${1:-}" != lay ] || exit 0

docker build -q -t rrtisan:try target/image
test "$(docker run --rm rrtisan:try --version)" = "rrtisan $version"
docker run --rm rrtisan:try run city -p apex-rrt-star
docker run --rm -v "$PWD/examples:/maps:ro" rrtisan:try map check maze.rrtmap

# Through another port than the one inside.
it=$(docker run -d --rm -p 127.0.0.1:18797:8797 rrtisan:try)
trap 'docker kill "$it" >/dev/null 2>&1 || :' EXIT
curl -fsS --retry 10 --retry-all-errors --retry-delay 1 http://localhost:18797/ | grep "<title>"
curl -fsS http://localhost:18797/api -H "Origin: http://localhost:18797" -d '{"op": "planners"}' | grep -q apex-rrt-star
# It ends when it is told to. Docker would end one that does not listen after ten seconds.
began=$(date +%s)
docker stop "$it" >/dev/null
test $(($(date +%s) - began)) -lt 5
echo "the image runs"
