# Tags on local functions

TypePal Solver.rsc declares a local function with a documentation tag.
The source parser now accepts the same supported function tags on local and module functions.
Documentation tags leave the function body as written.
A local memo tag uses the existing function cache and lexical scope.

The pinned grammar puts Tags in FunctionDeclaration.
Statement.functionDeclaration uses this rule inside a block.
The fixture checks nested documentation text, multiple tags, configured memoization, and local overload resolution.
The reference runner uses Rascal revision `92135ec11c531a9d92697ba4ea158f16a496d119`.

```sh
python3 experiments/local-tags/reference.py
cargo test --locked --release --test local_tags --test memo --test module_tags_reference
cargo build --locked --release --example checker_probe
```

All four JVM comparisons and five focused native tests passed.
The original checker now passes Solver.rsc and stops at the unregistered `util::IDEServices::browse` declaration.
See [the load record](checker-load.json).


The follow-up adds explicit private and public modifiers to local functions.
These functions remain in their lexical scope.
The fifth JVM case checks a documented public helper that calls a private function in the same scope.
The checker passes the private local declaration in TypePal ConfigurableScopeGraph.rsc.
See [the follow-up load record](checker-load-visibility.json).
