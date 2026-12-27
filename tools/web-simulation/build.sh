#!/usr/bin/env bash
# Compiles the simulation for the browser: target/wasm32-wasip1/release/simulation.wasm. The page of tools/build-editor hands it out.
#
# On Debian and Ubuntu it needs: apt-get install clang llvm wasi-libc
# SQLite is written in C, so this compiles it with clang. On Windows it can run in WSL.
set -euo pipefail

cd "$(dirname "$0")/../.."
target=wasm32-wasip1
headers=/usr/include/wasm32-wasi
for program in clang llvm-ar; do
    command -v "$program" >/dev/null || { echo "$program is missing: apt-get install clang llvm" >&2; exit 1; }
done
[ -d "$headers" ] || { echo "$headers is missing: apt-get install wasi-libc" >&2; exit 1; }
rustup target add "$target"

export CC_wasm32_wasip1=clang AR_wasm32_wasip1=llvm-ar
export CFLAGS_wasm32_wasip1="--sysroot=/usr -isystem $headers"
# The names of functions would make it a fifth larger
export CARGO_PROFILE_RELEASE_STRIP=true
cargo build --release --package web-simulation --target "$target" "$@"
