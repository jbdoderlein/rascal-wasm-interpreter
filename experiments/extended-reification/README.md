# Reifying extended datatypes

The reifier includes the keyword types that a visible datatype extension declares.
It includes a production for each constructor overload.
The existing keyword ordering rules apply to each production.
This change records extension keyword types for reification.
It leaves evaluation of defaults from a separate extension outside this increment.

Nine reduced JVM cases match native Rust and Wasm under Node. They include an exact definitions
comparison for two same-arity constructor alternatives and a keyword-only extension.
The existing distributed keyword case now passes.
Fourteen focused native tests pass across reification, fields, and module extensions.

The [diagnostic load](checker-load-reduced.json) passes `#TModel` and reaches a
repeated keyword name in `vis::Graphs`. The temporary load omits one rational declaration.
The runtime now permits a datatype keyword and a constructor keyword to share a name.
The datatype default applies to a direct read. A later constructor default sees the
constructor's value. Reification contains one declaration for the shared name.
The [native initialization probe](checker-init-reduced.json) returns `true`
after it initializes the modified workspace. The
[Wasm initialization probe](checker-init-reduced-wasm.json) gives the same result
under Node. The [unchanged workspace](checker-load-original-wasm.json) stops at
the rational pattern in muRascal/AST.rsc at line 1865.

```sh
python3 experiments/extended-reification/reference.py
cargo test --locked --release --test extended_reification --test dsl_reification --test type_reification --test fields --test module_extensions
```

Prepare the workspace as described in the [checker study](../checker-feasibility/README.md).
For the diagnostic copy, replace line 1865 of muRascal/AST.rsc in the generated
workspace with a blank line. Run the same Wasm probe for both workspace files.

```sh
cargo build --locked --release --lib --target wasm32-unknown-unknown
sed 's/180_000_000/300_000_000/' experiments/repeated-syntax-types/wasm.cjs > /tmp/checker-reduced-init-wasm.cjs
timeout 110s node --wasm-max-mem-pages=32768 /tmp/checker-reduced-init-wasm.cjs experiments/checker-feasibility/build/checker-workspace.json
timeout 110s node --wasm-max-mem-pages=32768 /tmp/checker-reduced-init-wasm.cjs /tmp/checker-one-rational-clause-omitted.json
```
