# Tree constructor checks

The fixtures use Rascal revision `92135ec11c531a9d92697ba4ea158f16a496d119`.
`reference.py` runs the cases with the pinned JVM build.
`tests/tree_construction.rs` runs the same commands in native Rust.

The JVM factory specializes Tree constructors in `RascalValueFactory.java`.
The factory accepts an empty ambiguity set and collapses a singleton set.
It does not check the number of application arguments against the production.
The fixtures check constructor fields, nested applications, keyword values, and source updates.
They include the TypePal synthetic tree expression and rejection of writes to raw application fields.
They also check invalid argument types and values outside the JVM integer range.

The native evaluator rejects out-of-range tree integers with `UnsupportedOperation`.
The JVM throws `ArithmeticException` for those integers.
The fixtures check native diagnostic source paths and bounds.
They do not compare exact diagnostic ranges with the JVM.
Invalid Unicode integer values can be stored in a character tree.
The fixtures do not compare their text rendering or yield.

All 32 fixtures pass on the JVM and in the native and Wasm checks, with the error mappings above.

Run the focused checks from the repository root.

```sh
python3 experiments/tree-construction/reference.py
cargo test --locked --release --test tree_construction --test fields
cargo test --locked --release --test ambiguity
cargo build --locked --release --lib --target wasm32-unknown-unknown
node experiments/tree-construction/wasm.cjs
```
