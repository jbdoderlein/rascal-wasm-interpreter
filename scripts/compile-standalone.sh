#!/bin/sh
# Compile a Rascal file with a `main` function to one executable.
# Usage: compile-standalone.sh [--wasm] [-O1 | -O3 | -Os] OUTPUT MODULE.rsc [SOURCE_DIRECTORY]...
#        compile-standalone.sh --application EXPRESSION [-O1 | -O3 | -Os] OUTPUT.wasm MODULE.rsc
#                              [SOURCE_DIRECTORY]...
# --application: a Wasm file for the browser host. EXPRESSION makes the Content value of a
# Salix application in the context of the module, for example `studioWebApp()`.
# -O3: speed, the default for a native program. -Os: small size, the default for Wasm.
# -O1: a quick build for development. The next build compiles only the changed parts.
# Cargo reads its usual variables, for example CARGO_PROFILE_RELEASE_STRIP.
set -eu
root=$(dirname "$(dirname "$(realpath "$0")")")
target=x86_64-unknown-linux-gnu
suffix=
level=
application=
while :; do
  case "$1" in
    --application)
      application=$2
      target=wasm32-unknown-unknown
      suffix=.wasm
      shift
      ;;
    --wasm) target=wasm32-unknown-unknown; suffix=.wasm ;;
    -O1) level=1 ;;
    -O3) level=3 ;;
    -Os) level=s ;;
    -*) echo "Unknown option $1" >&2; exit 2 ;;
    *) break ;;
  esac
  shift
done
if [ -z "$level" ]; then
  if [ -n "$suffix" ]; then level=s; else level=3; fi
fi
output=$1
shift
build=${CARGO_TARGET_DIR:-$root/target}/standalone
# Two builds use the same files. Without a lock, a program can get the code of another one.
mkdir -p "$build"
exec 9>"$build/lock"
flock 9
runtime=$build/runtime
lto=fat
units=1
incremental=0
if [ "$level" = 1 ]; then
  # Cargo compiles all packages again if these settings change in one directory.
  runtime=$build/quick
  lto=off
  units=256
  incremental=1
  # Level 3 makes smaller and faster code than level 1 in the same time.
  level=3
fi
program=$build/program
set -- "$program" "$@"
if [ -n "$application" ]; then
  # Cargo uses link-time optimization only for a library that is not also an `rlib`.
  set -- --application "$application" "$@"
  features=standalone,browser-salix
  kind="--lib --crate-type cdylib"
  result=rascal_wasm_interpreter.wasm
else
  features=standalone
  kind="--example standalone"
  result=examples/standalone$suffix
fi
cargo run --quiet --locked --release --manifest-path "$root/Cargo.toml" \
  --target-dir "$build/compiler" --example compile_program -- "$@"
# A program uses only some of the operations and imports for compiled code.
RUSTFLAGS="${RUSTFLAGS:-} -Adead_code -Aunused_imports" \
  RASCAL_STANDALONE=$program RASCAL_COMPILED=$program/compiled.rs \
  RASCAL_LIBRARY=$program/library.txt \
  CARGO_INCREMENTAL=$incremental CARGO_PROFILE_RELEASE_OPT_LEVEL=$level \
  CARGO_PROFILE_RELEASE_LTO=${CARGO_PROFILE_RELEASE_LTO:-$lto} \
  CARGO_PROFILE_RELEASE_CODEGEN_UNITS=${CARGO_PROFILE_RELEASE_CODEGEN_UNITS:-$units} \
  CARGO_PROFILE_RELEASE_PANIC=${CARGO_PROFILE_RELEASE_PANIC:-abort} \
  CARGO_PROFILE_RELEASE_STRIP=${CARGO_PROFILE_RELEASE_STRIP:-symbols} \
  cargo rustc --quiet --locked --release --manifest-path "$root/Cargo.toml" \
  --target-dir "$runtime" --target "$target" --features "$features" $kind
cp "$runtime/$target/release/$result" "$output"
