# Extending Content

A source module can extend the supported `Content` module.
It exports the supported functions, datatypes, aliases, and `mimeTypes`.
Importing a module that only imports Content keeps those names private to that module.
The pinned JVM cases cover both rules, qualified calls, and a second extension.

The [diagnostic load](checker-load-reduced.json) omits one rational declaration
in a temporary copy. It passes `IDEServices` and reaches `extend ParseTree;`.

```sh
python3 experiments/content-extension/reference.py
cargo test --locked --release --test native_module_extensions --test content_runtime --test ide_services
cargo build --locked --release --lib --target wasm32-unknown-unknown
node experiments/content-extension/wasm.cjs
```
