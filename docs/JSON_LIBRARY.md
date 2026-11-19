# String JSON operations

Implemented: 2026-11-10.
This increment extends the D5 native library bindings.
It uses the existing typed results, parser, scope store, collector, and module source interface.
It adds no host protocol or source resolver.

## Supported interface

`import lang::json::IO;` supplies these selected functions:

- `parseJSON(type[&T] expected, str input)`
- `asJSON(value input)`

Qualified calls such as `lang::json::IO::parseJSON` also work.
The functions are available in the REPL and in importing workspace modules.
Native imports do not become exports of the importing module.

```rascal
import lang::json::IO;
map[str,int] counters = parseJSON(#map[str,int], "{\"count\":3}");
counters["count"] + 1;
asJSON(counters);
```

The addition returns `4`.
JSON object member order is not a value comparison rule.

## Parsing

The selected reader supports integers, reals, `num`, booleans, strings, lists, sets, maps, tuples, nodes, and dynamic `value`.
Aliases resolve through the existing reified type value.
The result keeps the requested static type. Labeled tuple fields remain available after parsing.

An object read as `value` becomes an `"object"` node with keyword fields.
An object read as `map[str,value]` becomes a map at that level.
Nested object values still become nodes unless a more specific map type requests maps.
This behavior follows the pinned implementation.

Arrays supply lists, sets, tuples, or maps encoded as key/value pairs.
Objects supply maps with string keys.
An empty object can supply an empty map with another key type.
Set equality and map equality follow Rascal semantics.
A repeated object or map-pair key replaces the previous value.
Each occurrence is checked against the expected type before replacement.

A node object can use `_name` for its name and `__arg...` fields for positional children.
The reader sorts positional field names lexicographically, as the reference does.
Other fields become node keyword parameters.

Selected default null values:

| Expected type | Result |
| --- | --- |
| `int` | `-1` |
| `bool` | `false` |
| `str` | `""` |
| `value` or `node` | `"null"()` |
| `list[T]` | `[]` |
| `set[T]` | `{}` |
| `map[K,V]` | `()` |

The reader accepts integer strings when an integer is expected.
A number read as a string keeps its JSON token text.
Integer values retain arbitrary precision.
The reader consumes the first JSON document, as the reference does.
Trailing input does not become a second result.

## Serialization

Current scalar values serialize to JSON scalars.
Lists, sets, and tuples serialize to arrays.
String-keyed maps serialize to objects. Other nonempty maps serialize to arrays of key/value pairs.
An empty map serializes to an object.

Nodes encode their name as `_name` and their positional children as `__arg0`, `__arg1`, and subsequent fields.
ADT values encode labeled positional fields and explicitly supplied keyword fields.
Lazy keyword defaults are not evaluated for serialization.
A constructor with no positional or explicit keyword fields serializes as its name unless explicit names are requested.

Supported writer options:

| Option | Behavior |
| --- | --- |
| `indent=int` | Positive indentation uses the reference width modulo nine. Zero and negative values use compact output. |
| `dropOrigins=bool` | Default: true. Drop the selected node origin field. Prefer `rascal-src` when that field exists, otherwise `src`. |
| `explicitConstructorNames=bool` | Include `_constructor` for ADTs. |
| `explicitDataTypes=bool` | Include `_constructor` and `_type` for ADTs. |

Indentation outside the signed 32-bit range is unsupported.
Date, location, and rational formatting flags are type-checked but do not affect current value types.
Unknown keyword arguments are ignored, as in the pinned functions.
Custom parsers, formatters, and null mappings remain unsupported.

## Limits and errors

The comparison suite has 99 reference commands.
It supports 90 commands, marks seven unsupported cases, and records two reference failures separately.
The reference fails when it serializes `just(3)` or `nothing()`.
The native writer reports an explicit unsupported diagnostic for generic Maybe values.

The reader does not yet support ADT construction, rational values, source locations, dates, origin tracking, explicit constructor parsing, or lenient mode.
Common legacy JSON forms, including comments, single-quoted strings, and leading-zero numbers, remain unsupported.
Lexical forms outside the strict decoder receive `UnsupportedOperation`.
Incomplete JSON and supported type mismatches receive `ParseError`.
External callable values cannot be serialized and receive `IO`.

The native diagnostics use the Rascal call site.
The JVM throws a runtime value from the library and includes a JSON input location.
This increment does not retain those exception objects or implement general exception handlers.
Fallback and definedness handle the supported JSON runtime errors.
Unsupported operations remain explicit and do not activate a fallback.

Recursive conversion and serialization check interruption.
JSON nesting is limited to 64 conversion frames. Dynamic value dispatch also consumes a frame.
The lexical decoder and individual scalar encoders perform finite operations between these checks.
The lexer does not poll the interpreter interrupt flag inside a single token scan.
Reset removes the import. Interrupt preserves existing session bindings.

Only the string operations are exported.
File JSON operations and `defaultJSONNULLValues` remain outside this binding.

## Salix evidence and remaining blockers

[SalixForm](../experiments/json-library/modules/SalixForm.rsc) contains unchanged excerpts from pinned Core:
`_decode`, both `decode` functions, the form-data `parseMsg` clause, and `applyMaps`.
The surrounding module supplies test message constructors and a handler registry.
Its check serializes form fields, retrieves a typed message constructor, parses the fields, and applies a message mapper.
It returns true on the reference, native runtime, and both Wasm interfaces.
This is an adapted fixture, not execution of the complete Core module.

The fixture exposed missing parenthesized types such as `#(Msg(Msg))`.
The existing parser now accepts this type syntax.
Lowering preserves the enclosed type. No runtime type variant was added.

A native debug probe of the unchanged Core/HTML source group reached approximately 4 GiB of resident memory.
The probe was stopped.
A bounded regression now interrupts loading after 50,000 checks and preserves a previous REPL binding.
The regression checks the diagnostic against the supplied source that parsing identifies.
Wasm memory use for the complete source group remains unmeasured.
The subsequent [sequence fix](MODULE_SEQUENCE_PARSING.md) removes the observed suffix growth and reaches explicit real-type syntax errors.
Core and HTML also contain real-type signatures that remain outside the current language subset.

This increment does not establish full Core, HTML, or Counter execution.
Real type support is now implemented. See [the real-number report](REAL_NUMBERS.md) for the current source checks.
Use measured evidence before proposing an architectural change.

## Verification

The cases, observations, exact reference diagnostics, and environment record are in [the comparison directory](../experiments/json-library).
The runner checks the reference evaluator class origin.
It reuses the existing diagnostic probe without changing the shared harness.

```sh
python3 experiments/json-library/run-reference.py
cargo test --all-targets --all-features
cargo clippy --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
npm run build --prefix betterrascal
cp betterrascal/src/rascal_wasm_interpreter.wasm web/rascal_wasm_interpreter.wasm
npm test --prefix betterrascal
node scripts/repl-wasm-smoke.cjs
python3 experiments/language-exercise/run.py --check
```

Executed results:

| Check | Result |
| --- | --- |
| Native suite, all targets and features | 399 tests pass |
| Reference commands | 99 observations match |
| Exact reference error observations | 17 match |
| IDE Wasm | 819 checks pass |
| Terminal Wasm | 1,538 checks pass |
| Chromium | 136 checks pass, no page errors |
| LanguageExercise | 55 pass, 27 unsupported, native and Wasm agree |
| Clippy and format | Pass |

The two default Wasm files are identical and contain 2,181,200 bytes.
The browser-content feature remains disabled.

## Reference sources

- [JSON signatures and defaults](../rascal/src/org/rascalmpl/library/lang/json/IO.rsc)
- [JSON type dispatch and null handling](../rascal/src/org/rascalmpl/library/lang/json/internal/JsonValueReader.java)
- [JSON value serialization](../rascal/src/org/rascalmpl/library/lang/json/internal/JsonValueWriter.java)
- [String entry points and indentation](../rascal/src/org/rascalmpl/library/lang/json/IO.java)
- [Parenthesized type syntax](../rascal/src/org/rascalmpl/library/lang/rascal/syntax/Rascal.rsc:742)
- [Salix event decoding](../salix-core/src/main/rascal/salix/Core.rsc:451)


## Possible later JSON handler

On 2026-11-10, the user suggested a custom JSON handler that calls Rust directly and avoids interpreted Rascal adapter work.
Keep the current JSON path for now.
The string operations already use Rust bindings. A later handler can assess the remaining decode and conversion work around them.
This note records a possible optimization. It does not select a new host interface or authorize replacement of the current path.
