# Source-module native binding comparison

The [D20 report](../../docs/SOURCE_NATIVE_BINDINGS.md) defines the implemented binding path and limits.
`cases.json` and `results.json` contain 27 pinned JVM observations.
Native Rust and production Wasm pass those observations.
The tests use the original bundled Graph module, including its alias and ordinary functions.

`fixtures/Graph.rsc` is an explicit-source test fixture for reload and scope retention.
It does not replace the Graph source used by the JVM comparison.
Additional native tests cover unknown mappings, invalid signatures, initialization order,
retained functions, generic parameter renaming, reset, and interruption.
The Wasm probe also checks failed reload, retained wrappers, reset, and interruption.

`reference-limits.json` records a separate JVM function-type inspection run that exceeded 120 seconds.
It produced no result for that case and is excluded from the passing comparison count.
Native-function reflection is outside the verified comparison scope.

Run these commands from the repository root:

```sh
python3 experiments/source-native/run.py
cargo test --release --test source_native
bash scripts/build-repl.sh --features browser-salix
node experiments/source-native/wasm.cjs
```

`environment.json` records source and Wasm hashes.
No reference source or revision is changed by these checks.
