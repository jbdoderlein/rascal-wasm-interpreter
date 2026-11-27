# Constructor names and inherited variables

TypePal's Collector declares a private set named `ignored`.
CheckerCommon extends Collector and declares a constructor named `ignored`.
The runtime now keeps the constructor and inherited variable in the existing module scope.

The reduced JVM cases use a private inherited set and a constructor with the
same spelling. An existing function can still read the set. Inside the extending
module, the bare name resolves to the set, and a bare call reports
`UnsupportedOperation`. A type-qualified call selects the constructor.
An importing module can call the constructor by its bare name.
A public inherited variable keeps its bare name in the importing module.

The focal cases and 43 related native tests pass. For a bare call that finds
the variable, Rust reports `UnexpectedType` at the name. The JVM reports
`UnsupportedOperation` at the whole call.

The [diagnostic load](checker-load-reduced.json) omits one rational declaration.
It passes the name collision and reaches the `#TModel` initializer.
The reifier rejects an incomplete datatype definition.

```sh
python3 experiments/constructor-variable-names/reference.py
cargo test --locked --release --test constructor_variable_names --test qualified_constructors --test module_extensions --test module_dependencies --test callable_lifetime --test native_module_extensions --test imported_dispatch --test session
```
