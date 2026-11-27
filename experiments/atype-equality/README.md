# Checker structural equality

`AType::eq` uses the same structural comparison as collection keys.
The pinned `org.rascalmpl.library.Type.eq` calls `IValue.equals`.
It compares values without numeric coercion.

The [JVM observations](reference-results.json) come from the original
`AType` module with TypePal 0.17.3 on its search path.
The native test uses the same declaration and two representative
`AType` constructors. It checks numeric types, unordered collections,
constructor names, and keyword fields.

```sh
cargo test --locked --release --test atype_equality --test callable_equality
```

See the [checker load record](checker-load.json) for the result of the
unchanged workspace probe.
