# Constructor overloads with the same arity

Constructor dispatch uses the dynamic types of the arguments.
It supports distinct parameter types within a datatype and across datatypes.
The result retains the selected declaration for field access and keyword defaults.
Patterns use the constructor name, the allowed datatypes, and the received child values.

Rascal's `TypeStore.checkOverloading` rejects distinct comparable parameter
tuples in the same datatype. The reduced JVM case verifies that diagnostic.
Its source range is the rejected constructor. Rust currently reports the data declaration.
[Extended datatype reification](../extended-reification/README.md) includes the overloads.
Fourteen pinned JVM cases match native Rust and Wasm under Node.
The [diagnostic load](checker-load-reduced.json) passes the constructor declarations.
It reaches single-element set subtraction in `BasicRascalConfig.rsc` at line 99.
The temporary load omits one rational declaration.

```sh
python3 experiments/constructor-overloads/reference.py
cargo test --locked --release --test constructor_overloads --test textedit_constructors --test qualified_constructors --test fields --test native_module_extensions --test content_runtime
```
