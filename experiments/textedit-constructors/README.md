# TextEdits constructor overloads

`FileSystemChanges` declares `changed(loc file)`.
`TextEdits` extends the datatype with `changed(loc file, list[TextEdit] edits)`.
It also declares a helper function named `changed` with one list argument.
Ten observations pass on the pinned JVM and native Rust. They check both arities,
qualified calls, arity mismatch in a pattern, the helper function, and assignment.
Forty focused native tests pass. One covers constructor defaults after module reload.
The [same-arity work](../constructor-overloads/README.md) builds on this dispatch.
[Extended datatype reification](../extended-reification/README.md) includes the overloads.

The [diagnostic load record](checker-load-reduced.json) is from a temporary
workspace copy with one rational declaration omitted. It reaches
`UnsupportedOverloading` in `TextEdits.rsc` at line 37.
The [follow-up load](checker-load-after.json) passes that declaration and stops at
`extend Content;` in the original `util::IDEServices` module.
The unchanged checker still stops at the rational declaration.

```sh
python3 experiments/textedit-constructors/reference.py
cargo test --locked --release --test textedit_constructors --test qualified_constructors --test module_extensions --test module_dependencies --test imported_dispatch --test fields --test content_runtime --test repeated_syntax_types --test separated_holes
```
