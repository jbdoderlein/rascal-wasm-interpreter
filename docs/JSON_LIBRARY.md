# String JSON operations

Implemented: 2026-11-10.
This increment extends the D5 native library bindings.
It uses the existing typed results, parser, scope store, collector, and module source interface.
It adds no host protocol or source resolver.

## Supported interface

`import lang::json::IO;` supplies these selected functions:

- `parseJSON(type[&T] expected, str input)`
- `asJSON(value input)`
- `readJSON(type[&T] expected, loc src)` (D53)
- `writeJSON(loc target, value val)` (D53)

The file functions use the session file system of D52.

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

The `nulls` keyword argument maps types to the value for a JSON `null`.
Its default is `defaultJSONNULLValues`. The reader uses the entry of the most specific
supertype of the expected type, ordered as vallang `Type.compareTo` orders types.
The value must have the expected type. Otherwise, the null is not replaced:
a list or set element is dropped, a keyword field keeps its default, and a
top-level null gives `ParseError`.

## Reader parity (D53)

The reader follows `JsonValueReader` of the pinned interpreter.
`src/json_cursor.rs` reads tokens with the lenient rules of the Gson `JsonReader`.
The pinned interpreter reads leniently also when `lenient=false`.
Thus the reader accepts comments, unquoted names and values, single-quoted strings,
`=` and `=>` after names, `;` between values, and a missing array element (read as `null`).
`01` is a string token, so `parseJSON(#int, "01")` gives `1`.

- ADT objects: positional fields by label, keyword fields, `_constructor` and `_type`
  (required first when `explicitConstructorNames` or `explicitDataTypes` is true).
  A missing argument or an unknown field gives `ParseError`.
- ADT strings: the `parser` function first, then a nullary constructor with that name.
- `Maybe[T]`: `null` gives `nothing()`, another value gives `just(...)`.
- Rationals: `[n,d]` or a string such as `"2r4"`.
- Locations: Rascal location text, an encoded URI, a file path, or an object with
  `scheme`, `authority`, `path`, `fragment`, `query`, `offset`, `length`, `begin`, and `end`.
- Datetimes: a number is milliseconds since the epoch. A string is parsed with
  `dateTimeFormat`. The result is in UTC.
- `trackOrigins=true` adds `src` (or `rascal-src` when `src` exists) to ADT values and nodes.
  The root is `|unknown:///|` for `parseJSON` and the file for `readJSON`.
- A `ParseError` has the input position and the `reason` and `path` keyword fields.

Differences from the JVM:

- When the data type has several constructors, the JVM reads an object with an arbitrary
  one (hash-set order). The reader uses the first declared constructor (user decision, D53).
- A date format without a zone letter uses UTC. The JVM uses the time zone of the host.
- The date parser supports the letters `y M d H k h m s S Z X` and quoted text.
  Other letters give `UnsupportedOperation`.
- The error offset of the JVM uses the internal Gson buffer position. For some tokens it
  is one smaller than the column. The reader uses the character offset.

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
| `dateTimeFormat=str`, `dateTimeAsInt=bool` | Datetime text or the instant in milliseconds. |
| `rationalsAsString=bool` | `"1r3"` instead of `[1,3]`. |
| `unpackedLocations=bool`, `fileLocationsAsPathOnly=bool` | Location objects, and file paths. |
| `formatter=str(value)` | Applied to constructors. A Rascal exception in it is ignored. |

Indentation outside the signed 32-bit range is unsupported.
Unknown keyword arguments are ignored, as in the pinned functions.
A datetime without a date writes in UTC. The JVM uses the time zone of the host.

## Limits and errors

The comparison suite has 99 reference commands.
It supports 97 commands and records two reference failures separately.
For `json-parse-adt` the JVM chose another constructor; the expected value follows D53.
The reference fails when it serializes `just(3)` or `nothing()`.
The native writer reports an explicit unsupported diagnostic for generic Maybe values.

Incomplete JSON and type mismatches receive `ParseError`.
Function values cannot be serialized.

A JSON read error throws the `ParseError` value of the JVM, which a `catch` clause can match.
Unsupported operations remain explicit and do not activate a fallback.

Recursive conversion and serialization check interruption.
JSON nesting is limited to 64 conversion frames. Dynamic value dispatch also consumes a frame.
The lexical decoder and individual scalar encoders perform finite operations between these checks.
The lexer does not poll the interpreter interrupt flag inside a single token scan.
Reset removes the import. Interrupt preserves existing session bindings.

`defaultJSONNULLValues` is not a binding. The reader uses its value when `nulls` is not given.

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
