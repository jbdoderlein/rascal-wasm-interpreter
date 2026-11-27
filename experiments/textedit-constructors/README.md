# TextEdits constructor overloads

`FileSystemChanges` declares `changed(loc file)`.
`TextEdits` extends the datatype with `changed(loc file, list[TextEdit] edits)`.
It also declares a helper function named `changed` with one list argument.
The pinned JVM passes all eight observations. They check the two constructor
arities, a qualified call, arity mismatch in a pattern, and the helper function.

The [diagnostic load record](checker-load-reduced.json) is from a temporary
workspace copy with one rational declaration omitted. It reaches
`UnsupportedOverloading` in `TextEdits.rsc` at line 37.
The unchanged checker still stops at the rational declaration.

```sh
python3 experiments/textedit-constructors/reference.py
```
