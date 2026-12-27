#!/bin/sh
# Builds the helper for the graphics card that the Linux archives carry, for the processor of this machine:
#   sh scripts/release/helper.sh target/helper
#
# The program itself needs no library of the system, and so it cannot load the one of the NVIDIA driver, which needs glibc. The helper
# can. It is linked against the glibc of 2018, in the image in which Python's packages for Linux are made, so every distribution since
# then runs it. Where one does not, the cores plan alone.
set -eu
cd "$(dirname "$0")/../.."
case $(uname -m) in
  x86_64) image=quay.io/pypa/manylinux_2_28_x86_64@sha256:277f0f39fe27975b3e40beaab66f459089f574bd0429b84baa319052a9fada8a ;;
  aarch64) image=quay.io/pypa/manylinux_2_28_aarch64@sha256:26d6f1dc5123defd732bff3c3684b6b641176f73f1fedd14bf232193169de671 ;;
  *) echo "there is no NVIDIA driver for $(uname -m)" >&2; exit 1 ;;
esac
# The compiler that crates/rust-toolchain.toml names, as it is here. Nothing is written but the program, which comes out of the pipe.
rust=$(cd crates && rustc --print sysroot)
mkdir -p "$(dirname "$1")"
docker run --rm --network none -v "$rust:/rust:ro" -v "$PWD/crates/gpu/src:/src:ro" -w /tmp "$image" sh -c '
  set -eu
  # What Rust takes from gcc goes into the program instead of a library that would have to be there.
  printf "%s\n" "#!/bin/bash" "exec cc \"\${@/-lgcc_s/-lgcc_eh}\"" > link
  chmod +x link
  # It uses nothing but the standard library, so the compiler alone is enough.
  set -- --edition 2024 -C opt-level=3 -C codegen-units=1 -C linker=./link -C linker-flavor=gcc -C strip=symbols
  /rust/bin/rustc "$@" --crate-type rlib --crate-name rrtisan_gpu /src/lib.rs
  /rust/bin/rustc "$@" --extern rrtisan_gpu=librrtisan_gpu.rlib -o helper /src/main.rs
  need=$(objdump -T helper | grep -o "GLIBC_[0-9.]*" | sort -uV | tail -1)
  echo "it needs $need" >&2
  test "$(printf "%s\nGLIBC_2.28\n" "$need" | sort -V | tail -1)" = GLIBC_2.28
  cat helper' > "$1.new"
chmod +x "$1.new"
mv "$1.new" "$1"
ls -l "$1"
