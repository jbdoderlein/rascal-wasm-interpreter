# Relation library comparison

The [Relation report](../../docs/RELATION_LIBRARY.md) defines the subset and limits.
`cases.json` and `results.json` contain 33 pinned JVM observations.
The native test and `wasm-results.json` pass these observations.
`environment.json` records source and Wasm hashes.

Run `python3 experiments/relation-library/run.py`, `cargo test --release --test relation_library`,
and `node experiments/relation-library/wasm.cjs` from the repository root after building Wasm.
The checks use Rascal equality for unordered collections.
No relation closure operator is added by this library increment.
