# Real values and Salix source execution

Implemented: 2026-11-13.
D14 confirms the decimal representation.
The runtime stores a BigInt coefficient and a signed decimal scale.
It uses the existing evaluator, scope store, collector, and browser protocol.

## Supported behavior

The parser accepts `real` types and the selected Rascal real literal forms.
Examples include `1.`, `.5`, `1.20`, `1d`, `1D`, and `1.25e+2D`.
Decimal literals preserve their scale. Negative zero preserves the scale but loses its sign, as in the reference.

```rascal
real distance=1.20;
distance+0.30;           // 1.50
1.0/3.0;                 // 0.3333333333
1.0==1.00;               // true
[1.0]==[1.00];           // false
```

Addition, subtraction, multiplication, division, negation, and numeric comparisons support current integer and real operands.
Integers convert exactly for mixed arithmetic.
A declared `num` result keeps its static type.
Division through declared `num` operands produces a real value, even when both stored operands are integers.

Division uses half-up rounding.
Its working precision is the maximum of ten digits and both operand precisions.
Exact results retain the reference's preferred scale.
For example, `1.0000/2.0` returns `0.500`.
Literal parsing and exact addition do not round to ten digits.

Real values remain distinct from integers in type checks.
Both types are subtypes of `num`.
An integer initializer for a `real` variable is rejected.
An integer argument does not satisfy a real parameter.
Generic functions, ADT fields, closures, type casts, reified types, and `typeOf` use the real type.

Numeric equality ignores scale.
Collection equality, map keys, and membership retain coefficient-and-scale equality.
Integer and real keys also remain distinct.
Real literal patterns use numeric matching.
The reference's declared-`value` equality dispatch is covered separately by the comparison cases.

The selected Math bindings now include real extrema and one-argument `precision(num)`.
Equal extrema select the second argument, including its original scale.

## JSON

The existing Rust JSON bindings now read real values.
A decimal or exponent token read as `value` becomes a real.
A numeric token read as `real` becomes a real even when its spelling has no decimal point.
The default null value for `real` and `num` is `-1.0`.

Real serialization preserves the decimal spelling and scale.
It does not convert through binary floating point.
The current Rascal decoder and mapping path remains in use.
The possible direct-Rust handler remains [deferred](JSON_LIBRARY.md#possible-later-json-handler).

## Salix evidence

The unchanged pinned Node, Core, and HTML sources now load through supplied source dependencies.
No reference source or revision changed.

[CoreCounter](../experiments/real-numbers/modules/CoreCounter.rsc) is a test wrapper around those modules.
It renders an initial count of zero.
It decodes ten increment events and three decrement events through the original Core handler path.
It then renders seven.
The fixture also passes a real-valued event through HTML's `targetReal` handler and Core's decoder.

This fixture does not use the original Counter App/Index wrappers or Diff.
It does not implement a DOM event host.
App and Diff dependencies and their remaining source requirements are the next Salix work.

## Explicit limits

Rational values, real-valued ranges, transcendental functions, and additional numeric library operations remain unsupported.
The selected runtime uses the reference's default division precision.
Changing global precision and the two-argument precision conversion are outside this increment.

The coefficient limit is 100,000 decimal digits.
Scale uses a signed 32-bit value.
Operations that exceed the supported allocation or scale range report a resource diagnostic.
Interruption preserves completed real-valued assignments.
Individual bounded integer operations run between cooperative checkpoints.

The pinned interpreter rejects `f` and `F` suffixes during numeric conversion.
The native runtime also reports `NumberFormatException` for these spellings.
The form `1.e2` is ambiguous in the reference. The native parser reports ambiguity and does not select a parse.

The reference JSON writer fails on whole-real spellings such as `3.`.
The native writer reports an explicit unsupported diagnostic for that case.
It does not change the value to `3.0`.
Other supported JSON real values retain their exact coefficient and scale.

Native library diagnostics use the existing call-site convention.
Reference library exceptions can point into a standard-library source file.
General catchable exception objects remain outside the runtime.

## Verification

The [comparison directory](../experiments/real-numbers) contains 105 reference commands.
It separates 103 regular commands, one reference ambiguity, and one JSON writer failure.
Eleven exact reference diagnostic observations are recorded separately.
The source fixture has four matching JVM observations.
Both native and Wasm checks execute the numeric cases and the source fixture.

```sh
python3 experiments/real-numbers/run-reference.py
python3 experiments/real-numbers/run-source.py
cargo test --all-targets --all-features
cargo clippy --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
npm run build --prefix betterrascal
cp betterrascal/src/rascal_wasm_interpreter.wasm web/rascal_wasm_interpreter.wasm
npm test --prefix betterrascal
node scripts/repl-wasm-smoke.cjs
python3 experiments/language-exercise/run.py --check
```

The original LanguageExercise source remains unchanged.
The complete real-literal and comparison cases now pass.

Executed results:

| Check | Result |
| --- | --- |
| Native, all targets and features | 409 tests pass |
| Numeric JVM observations | 105 match |
| Source JVM observations | 4 match |
| IDE Wasm | 933 checks pass |
| Terminal Wasm | 1,652 checks pass |
| Chromium | 141 checks pass, no page errors |
| LanguageExercise | 57 pass, 25 unsupported, native and Wasm agree |
| Clippy and format | Pass |

Both default Wasm artifacts are identical and contain 2,238,666 bytes.
The browser-content feature remains disabled.

## Reference sources

- `vallang-1.1.1.jar`: BigDecimalValue and integer `toReal` methods, inspected with javap.
- [Literal interpretation](../rascal/src/org/rascalmpl/semantics/dynamic/Literal.java:149).
- [Real result dispatch](../rascal/src/org/rascalmpl/interpreter/result/RealResult.java).
- [Number result dispatch](../rascal/src/org/rascalmpl/interpreter/result/NumberResult.java).
- [Value equality dispatch](../rascal/src/org/rascalmpl/interpreter/result/ValueResult.java:132).
- [Math precision](../rascal/src/org/rascalmpl/library/util/Math.java:157).
- [JSON number reading](../rascal/src/org/rascalmpl/library/lang/json/internal/JsonValueReader.java).
- [JSON number writing](../rascal/src/org/rascalmpl/library/lang/json/internal/JsonValueWriter.java).
