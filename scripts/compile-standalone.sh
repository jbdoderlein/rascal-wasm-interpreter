#!/bin/sh
# Compile a Rascal file with a `main` function to one executable (prototype).
# Usage: compile-standalone.sh [--wasm] OUTPUT MODULE.rsc [SOURCE_DIRECTORY]...
# Cargo reads its usual variables, for example CARGO_PROFILE_RELEASE_OPT_LEVEL.
set -eu
root=$(dirname "$(dirname "$(realpath "$0")")")
target=x86_64-unknown-linux-gnu
suffix=
if [ "$1" = --wasm ]; then
  target=wasm32-unknown-unknown
  suffix=.wasm
  shift
fi
output=$1
shift
build=${CARGO_TARGET_DIR:-$root/target}/standalone
program=$build/program
cargo run --quiet --locked --release --manifest-path "$root/Cargo.toml" \
  --target-dir "$build/compiler" --example compile_program -- "$program" "$@"
# A program uses only some of the operations for compiled code.
RUSTFLAGS="${RUSTFLAGS:-} -Adead_code" \
  RASCAL_STANDALONE=$program RASCAL_COMPILED=$program/compiled.rs \
  RASCAL_LIBRARY=$program/library.txt \
  CARGO_PROFILE_RELEASE_LTO=${CARGO_PROFILE_RELEASE_LTO:-fat} \
  CARGO_PROFILE_RELEASE_CODEGEN_UNITS=${CARGO_PROFILE_RELEASE_CODEGEN_UNITS:-1} \
  CARGO_PROFILE_RELEASE_PANIC=${CARGO_PROFILE_RELEASE_PANIC:-abort} \
  CARGO_PROFILE_RELEASE_STRIP=${CARGO_PROFILE_RELEASE_STRIP:-symbols} \
  cargo build --quiet --locked --release --manifest-path "$root/Cargo.toml" \
  --target-dir "$build/runtime" --target "$target" --features standalone --example standalone
cp "$build/runtime/$target/release/examples/standalone$suffix" "$output"
