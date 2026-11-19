# Real-number and Salix source task

Date: 2026-11-13.
Status: implemented and reviewed by the coordinating contributor.

## Decision and interfaces

D14 records confirmation of the BigInt coefficient and signed decimal scale.
The typed evaluator, scope store, collector, worker protocol, and default Content feature state remain unchanged.
The runtime adds a real value variant and real literal AST nodes.
The real type is distinct from int and is a subtype of num.
No JVM service or binary floating-point conversion is required.

## Changed files

- `src/decimal.rs`: decimal parsing, display, comparison, exact arithmetic, half-up division, and resource bounds.
- `src/lib.rs`: register the decimal module.
- `src/command.rs`: real type and literal grammar, including literal patterns.
- `src/types.rs`: real subtype, join, and intersection behavior.
- `src/value.rs`: immutable real values and scale-sensitive collection equality.
- `src/reification.rs`: real type symbols and reconstruction.
- `src/session.rs` and `src/session/numeric.rs`: typed numeric dispatch and real negation.
- `src/session/matching.rs` and `patterns.rs`: real literal and typed matching.
- `src/session/json_library.rs`: real reads, defaults, and selected serialization.
- `src/session/library.rs` and `salix_libraries.rs`: real extrema and precision inspection.
- `tests/real_numbers.rs` and `real_signatures.rs`: reference comparisons, type checks, interruption, limits, and source execution.
- `experiments/real-numbers/`: numeric and source reference inputs, results, diagnostics, environment, counter wrapper, and license.
- `betterrascal/tests/real-numbers.cjs` and its fixtures: shared numeric, source, and interruption checks.
- `betterrascal/tests/wasm.cjs`, `browser.cjs`, and `scripts/repl-wasm-smoke.cjs`: execute the new checks.
- The JSON and Salix library case files and their fixture copies: promote newly supported cases.
- Module sequence fixtures, runner, and `examples/module_parse_probe.rs`: supply dependencies and check successful initialization.
- LanguageExercise expectations and generated coverage: record two additional complete passes.
- D14, the plan, REPL guide, support reports, and `docs/REAL_NUMBERS.md`: record behavior and limits.
- Both ignored default Wasm artifacts are rebuilt.

## Checks

The numeric JVM run matches 105 recorded observations.
The fixture separates a reference ambiguity and a reference serializer failure.
Eleven exact reference diagnostics are recorded.
Four JVM source observations pass.

The unchanged Node, Core, and HTML sources load through explicit local sources.
The counter wrapper renders zero, handles ten increments and three decrements, and renders seven.
It also passes a real-valued event through the original handler and decoder functions.
This check passes in native code and both Wasm interfaces.

All 409 native tests pass with all targets and features.
Clippy with warnings denied and the format check pass.
The IDE Wasm suite passes 933 checks.
The terminal Wasm suite passes 1,652 checks.
Chromium passes 141 checks without page errors.
LanguageExercise has 57 complete passes and 25 explicit unsupported cases.
Its source remains unchanged. Native and Wasm results agree.
Both default Wasm artifacts are identical and contain 2,238,666 bytes.

## Limits and next work

Rationals, real ranges, transcendental functions, and additional numeric library signatures remain unsupported.
Global precision changes remain outside the selected binding.
Resource and library diagnostics retain the existing native conventions.
The whole-real JSON reference failure and dotted-exponent ambiguity remain explicit.

The counter fixture uses a test wrapper. It does not use the original App, Diff, or Index wrappers.
The next Salix work is their remaining source and dependency support.
No DOM event host or direct-Rust JSON adapter was added.
The reference submodules remain unchanged.
See [the implementation report](../REAL_NUMBERS.md) for commands and semantic evidence.
