# ValueIO comparison

The [text reader report](../../docs/VALUE_IO.md) defines the subset and limits.
`cases.json` and `results.json` contain 56 pinned JVM observations.
`wasm-results.json` records those observations plus interruption, limits, reset, and schema mismatch checks.
`environment.json` records source and Wasm hashes.
`unsupported-cases.json` keeps the separate constructor-overload declaration limit.

Run `python3 experiments/value-io/run.py`, `cargo test --release --test value_io`,
and `node experiments/value-io/wasm.cjs` from the repository root after building Wasm.
No file backend or general FFI is implemented.
