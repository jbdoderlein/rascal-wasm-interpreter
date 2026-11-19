# Portable libraries required by Salix

Implemented: 2026-11-09.
This increment adds selected native bindings to the existing library dispatcher.
It uses the approved typed values, module environments, scope store, collector, and reification encoder.
It adds no source resolver, protocol field, memory owner, or browser event host.

## Supported operations

| Import | Supported part |
| --- | --- |
| `util::Maybe` | `Maybe[&A]`, `nothing()`, and `just(&A val)` |
| `util::Math` | Two-argument `min` and `max` for current integer values |
| `Type` | `typeOf(value)`, `typeCast(type[&T], value)`, `typeCastException`, and selected `subtype` overloads |

The selected `subtype` overloads were added on 2026-11-17.
See [the dispatch and subtype report](IMPORTED_DISPATCH.md) for checks and limits.

Both qualified and unqualified calls are supported for these operations.
The qualified type name `util::Maybe::Maybe[int]` is also supported.
Other exports of these modules remain unsupported.

```rascal
import util::Maybe;
import util::Math;
import Type;

Maybe[int] model = just(3);
min(model.val, 7);
typeOf(model);
typeCast(#int, model.val);
```

The last three results are `3`, `adt("Maybe",[int()])`, and `3`.
The datatype supports existing field access, matching, collection keys, closures, and reification.
Imports work in workspace modules and the REPL.
Native schemas remain available when a module group finishes initialization.
A retained callback keeps its previous module context after a successful reload.

## Reference behavior

Sources are pinned by the repository submodules.

- [Maybe.rsc](../rascal/src/org/rascalmpl/library/util/Maybe.rsc) declares the generic datatype.
- [Math.rsc](../rascal/src/org/rascalmpl/library/util/Math.rsc:263) selects an argument with a strict comparison. Equal arguments select the second argument.
- [Type.java](../rascal/src/org/rascalmpl/library/Type.java:43) obtains the runtime type and converts it to a Symbol.
- [Type.rsc](../rascal/src/org/rascalmpl/library/Type.rsc:301) matches a value against the requested type and throws `typeCastException` on failure.
- [Expression.java](../rascal/src/org/rascalmpl/semantics/dynamic/Expression.java:507) rejects a positional argument with static type `void`.

`typeOf` returns a Symbol. It does not collect datatype definitions.
A constructor value such as `leaf(1)` reports its ADT type.
A constructor function reports a function symbol with labeled positional and local keyword fields.
Common ADT keyword fields do not occur in that function symbol.
An ordinary function reports positional types and keyword types without field labels.
Tuple runtime values do not retain declared tuple labels.
Values declared as `value` still report their runtime types.
This also applies to generic ADTs built from those values.

`typeCast` preserves the value and supplies the requested static type on success.
For example, a cast to a labeled tuple permits field access through the supplied labels.
Function values remain callable after a successful cast.

## Limits and diagnostics

The library comparison suite has 75 reference commands.
The runtime supports 73 of these commands.
Two accepted JVM cases remain explicit unsupported checks:

- Catch a failed cast with a typed exception handler.
- Inspect a collection that contains a function with keyword parameters.

The current type representation does not store function keyword metadata in container types.
Type inspection rejects nested callable forms that need this metadata.
This also applies to nested constructor function values.
It does not return a function symbol with missing fields.
Direct singleton functions and constructor functions use declaration metadata.
Native callable type inspection and overloaded function type inspection remain unsupported.

Rational values, the complete Math module, other Type functions, and source execution of these complete library modules remain outside this binding.
Unqualified one-argument List and Set extrema keep their existing selected signatures.

A failed cast reports a `Throw` diagnostic with the reference exception value.
The current execution error model does not retain a catchable exception object.
General exception handlers remain unsupported.
Native cast errors point to the call site. The JVM points to the throw statement in Type.rsc.
An incompatible Maybe initializer points to its initializer expression here. The JVM points to its complete variable declarator.
Math dispatch errors use the existing `CallFailed` diagnostic kind. The JVM wraps that value in `Throw`.
The native REPL function display still omits keyword parameters. The fixture records this presentation difference separately.

The six reference error observations include exact exception values and locations.
Native checks verify diagnostic kinds, call-site spans, and cast exception values.
These checks do not claim that all native messages and locations equal JVM messages and locations.

## Verification

Reference commands, observations, exact diagnostics, and environment records are in [the comparison directory](../experiments/salix-libraries).
The runner checks the evaluator class origin before comparison.

```sh
python3 experiments/salix-libraries/run-reference.py
cargo test --all-targets --all-features
cargo clippy --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
npm run build --prefix betterrascal
cp betterrascal/src/rascal_wasm_interpreter.wasm web/rascal_wasm_interpreter.wasm
npm test --prefix betterrascal
node scripts/repl-wasm-smoke.cjs
python3 experiments/language-exercise/run.py --check
```

Both Wasm suites execute the selected library cases and a module dependency/reload case.
The Chromium suite checks these imports and operations through the browser REPL.
Executed results:

| Check | Result |
| --- | --- |
| Native suite, all targets and features | 395 tests pass |
| Pinned reference library commands | 75 observations match |
| Exact reference error observations | 6 match |
| IDE Wasm | 710 checks pass |
| Terminal Wasm | 1,429 checks pass |
| Chromium | 130 checks pass |
| LanguageExercise | 55 pass, 27 unsupported; native and Wasm agree |
| Clippy and format | Pass |

Both default Wasm files are identical and contain 2,096,712 bytes.
The browser-content feature is disabled.

The unchanged LanguageExercise suite remains a separate language coverage measure.
This increment does not establish complete Salix or Counter execution.

## Next Salix work

Continue with source execution of Core, HTML, Diff, and the App request/response path.
App also imports Webserver and JSON interfaces. These bindings require separate work.
Resolve source-language blockers before selecting an interactive browser host.
The next milestone remains Counter execution in Wasm without a DOM.

Real operands and declared-num division are now supported. See [the later real-number increment](REAL_NUMBERS.md).
