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
# The helper for a graphics card starts in it: without a card it says so, and with one it has a name.
docker run --rm rrtisan:try machine | grep -E "graphics +(none: there is no NVIDIA (driver|card)|[A-Z].*)$"
docker run --rm -v "$PWD/examples:/maps:ro" rrtisan:try map check maze.rrtmap

# Under a name of its own, so that a rrtisan that runs here stays as it is.
compose() {
  RRTISAN_VERSION=try RRTISAN_LISTEN=127.0.0.1:18797 RRTISAN_NAME=lab.example.org docker compose -p rrtisan-try -f deploy/compose.yaml "$@"
}

# Through another port than the one inside.
it=$(docker run -d --rm -p 127.0.0.1:18797:8797 rrtisan:try)
name=ghcr.io/kanggu12/rrtisan:try
trap 'docker kill "$it" >/dev/null 2>&1 || :; compose down 2>/dev/null || :; docker rmi "$name" >/dev/null 2>&1 || :' EXIT
curl -fsS --retry 10 --retry-all-errors --retry-delay 1 http://localhost:18797/ | grep "<title>"
curl -fsS http://localhost:18797/api -H "Origin: http://localhost:18797" -d '{"op": "planners"}' | grep -q apex-rrt-star
# It ends when it is told to. Docker would end one that does not listen after ten seconds.
began=$(date +%s)
docker stop "$it" >/dev/null
test $(($(date +%s) - began)) -lt 5

# The same with Docker Compose, which finds this image under the name that it has in the registry.
docker tag rrtisan:try "$name"
compose up -d
curl -fsS --retry 10 --retry-all-errors --retry-delay 1 http://localhost:18797/ | grep "<title>"
# The names of the file: of the service, and of the one who opens it. No other.
for asked in rrtisan:200 lab.example.org:200 elsewhere.example.org:403; do
  test "$(curl -s -o /dev/null -w '%{http_code}' -H "Host: ${asked%:*}" http://localhost:18797/)" = "${asked#*:}"
done
compose down
echo "the image runs"
