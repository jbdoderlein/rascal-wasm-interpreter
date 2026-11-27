# Extending ParseTree

A source module can extend the supported `ParseTree` declarations.
The existing module scopes export its tree constructors and parser helpers.
The tests check a second extension, qualified calls, and calls made by an importing module.
The supported declarations use the existing parser and reification paths.
The other library declarations remain outside this subset.

The [diagnostic load](checker-load-reduced.json) omits one rational declaration
in a temporary copy. It reaches `DefInfo` in `analysis::typepal::Collector`,
where `defType` has three constructors with one argument each.

```sh
python3 experiments/parsetree-extension/reference.py
cargo test --locked --release --test native_module_extensions --test tree_construction --test grammar_module
```
