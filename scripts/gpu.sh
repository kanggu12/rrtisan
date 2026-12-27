#!/bin/sh
# Makes crates/gpu/src/graph.ptx, the code for the graphics card, from graph.cu. Only needed after a change of that file, and only this
# needs the CUDA toolkit (13 or later). With "check" it only tells whether the two belong together, which needs nothing.
set -eu
cd "$(dirname "$0")/../crates/gpu/src"
# The text of the source, whatever the ends of its lines are.
sum=$(tr -d '\r' <graph.cu | { sha256sum 2>/dev/null || shasum -a 256; } | cut -c1-64)
if [ "${1:-}" = check ]; then
  grep -qx "// graph.cu $sum" graph.ptx || { echo "graph.ptx is not that of graph.cu: run scripts/gpu.sh" >&2; exit 1; }
  exit 0
fi
nvcc=$(command -v nvcc || echo /usr/local/cuda/bin/nvcc)
tmp=$(mktemp -d)
trap 'rm -r "$tmp"' EXIT
# For every card since Turing (2018). Nothing in it is newer than PTX 7.0, so drivers since CUDA 11 can read it.
"$nvcc" -ptx -O3 -std=c++17 -arch=compute_75 -fmad=false -o "$tmp/graph.ptx" graph.cu
sed -i 's/^\.version .*/.version 7.0/; /^\/\//d; /^$/d' "$tmp/graph.ptx"
# The assembler tells whether that is true.
"$(dirname "$nvcc")/ptxas" -arch=sm_75 -o /dev/null "$tmp/graph.ptx"
{ echo "// graph.cu $sum"; cat "$tmp/graph.ptx"; } >graph.ptx
wc -c graph.ptx
