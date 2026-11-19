# Text value input

Implemented: 2026-11-17.

`import ValueIO;` provides native `readTextValueString` through the existing library dispatcher.
It accepts a string, or a reified type and a string.
The reader handles data. It does not resolve names, call functions, or evaluate Rascal expressions.
No general FFI or resource interface is added.

## Supported values

- Integers, reals, Boolean values, and strings.
- Lists, sets, maps, tuples, binary and wider relations, and list relations.
- General nodes, positional arguments, and keyword arguments.
- Constructors and generic ADTs described by the supplied reified definitions.
- Source locations and selected source regions.

The reader uses the supplied definitions to select constructors.
It does not add constructors from the session to that type store.
An untyped `leaf(1)` becomes a node when the supplied definitions do not declare `leaf`.
Quoted constructor names produce nodes, as in the reference.

For a matching visible source declaration, the result retains the existing constructor metadata.
The reader checks positional types, labels, type parameters, and keyword types before it attaches that metadata.
This permits later keyword default evaluation in the defining scope.
The current scope store and collector retain that scope after module replacement.
No new value owner or global declaration registry is used.
If a visible source constructor has a different signature from the supplied definition,
reading that constructor reports `UnsupportedOperation` before field access can use the wrong schema.
This includes an old reified type whose constructor field labels changed during module reload.

Strings support the selected standard escapes, Unicode scalar values, and paired UTF-16 escapes.
Angle brackets in the input string are data. They do not start interpolation in the value reader.
When writing the containing Rascal string literal, escape those brackets as usual.

The reference reader removes whitespace outside strings, including inside numbers.
Thus, `readTextValueString(#int, "1 2")` returns `12`.
The implementation preserves this observed behavior.

## Errors and limits

Invalid data syntax throws `ParseError(loc)`.
The location uses `unknown:///` and a UTF-16 offset, as the pinned Prelude does.
Selected offsets, including end-of-input offsets, match the JVM checks.
Type mismatches throw `IO(str)` and can be caught by the unchanged SpaceTime hole code.
The native diagnostic identifies the Rascal call site.
Exact JVM message text is not claimed for every error.

Rationals, datetime values, obsolete annotations, unpaired Unicode surrogates,
and serialized concrete syntax trees remain unsupported.
Same-name constructor overload declarations remain a separate language limit.
The reader can identify multiple constructor alternatives in supplied definitions and reports a type error.

Limits: one million input characters, one million reader steps, 64 nested values,
and 8192 characters in a number token.
Input copying, value traversal, and string decoding check interruption.
Interruption and limits return explicit diagnostics. They do not return partial values.

File operations, including `getFileLength`, text file input, and binary image input/output,
report `UnsupportedOperation`. A resource backend is not implemented.
This does not select the resource bridge left open by D16.

## Verification

The [reference cases](../experiments/value-io/cases.json) contain 56 JVM observations.
They cover type validation, recursive and generic ADTs, keyword fields, aliases,
collection equality, numeric distinctions, Unicode, locations, error offsets, and data isolation.
The native comparison and production Wasm checks pass these observations.
Set and map checks use Rascal equality rather than display order.

Additional native tests check retained constructor defaults after module replacement,
module import visibility, reset, interruption, limits, and unsupported file operations.
The Wasm probe also checks interruption, reset, and explicit limits.

Commands:

```sh
python3 experiments/value-io/run.py
cargo test --release --test value_io
bash scripts/build-repl.sh --features browser-salix
node experiments/value-io/wasm.cjs
```

Reference entry points: `ValueIO.rsc`, `Prelude.readTextValueString`,
and the pinned vallang standard text reader loaded by the JVM comparison harness.
Runtime files: `src/text_value.rs` and `src/session/value_io.rs`.
The sibling SpaceTime source and reference revisions remain unchanged.
