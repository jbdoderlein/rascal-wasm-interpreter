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
The [native initialization probe](checker-init-reduced.json) passes with the same
single omission and returns `true` from the command after initialization.

```sh
python3 experiments/extended-reification/reference.py
cargo test --locked --release --test extended_reification --test dsl_reification --test type_reification --test fields --test module_extensions
```
