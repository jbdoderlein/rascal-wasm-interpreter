#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
cargo build --locked --release --target wasm32-unknown-unknown --lib "$@"
cp target/wasm32-unknown-unknown/release/rascal_wasm_interpreter.wasm web/rascal_wasm_interpreter.wasm
