# SpaceTime DSL grammar prerequisites

Status: ready for the coordinator's whole-application browser build.
No commit was created.

## Changes

- Parse parenthesized sequences with two or more symbols.
- Retain the reified `seq` symbol and the regular UPTR application.
- Normalize nested sequences as the pinned reference does.
- Parse chained label exclusions before a field, including `Type!ref!multi type`.
- Convert `Condition::Except(String)` to explicit forbidden child productions during grammar preparation.
- Match excluded productions by their nonterminal head and production label.
- Retain semantic production labels in the value compiler.
- Parse separated repetition, including `{Formal ","}* formals` and `{Expr ","}+ args`.
- Reify separated repetition as `iter-star-seps` or `iter-seps`.
- Include layout before and after an explicit separator in syntax declarations.
- Use the existing value compiler for separated repetition.
- Construct a regular UPTR application for an empty symbol inside a sequence.

The parser algorithm did not change.

## Reference evidence

The JVM evaluator loaded from `references/rascal/target/classes`.
The pinned revision is `92135ec11c531a9d92697ba4ea158f16a496d119`.

Reference sources:

- `references/rascal/src/org/rascalmpl/library/lang/rascal/grammar/definition/Symbols.rsc`:
  sequence conversion, separated repetition, label exclusions, and nested-sequence normalization.
- `references/rascal/src/org/rascalmpl/library/lang/rascal/grammar/definition/Regular.rsc`:
  sequence and repetition expansion.
- `references/rascal/src/org/rascalmpl/library/lang/rascal/grammar/definition/Priorities.rsc`:
  forbidden child productions for label exclusions.

Run the JVM comparison with:

```sh
python3 experiments/spacetime-dsls/grammar-reference.py
```

The runner uses the existing checker classpath and ReferenceProbe helper.
Generated classes and logs use the ignored `experiments/spacetime-dsls/build/grammar/` directory.
The case file and recorded results contain 41 passing JVM observations.
The Rust integration test executes the same commands and checks the same results.

Checks include reified symbols, regular trees, field labels, source locations,
nested sequences, empty symbols, exclusions inside sequences and repeated sequences,
separator layout, empty lists, nonempty lists, and invalid trailing separators.
A separate test loads the unchanged owned Logo grammar and parses a gallery command.

## Writable files changed

- `src/grammar_module.rs`
- `src/grammar_values.rs`
- `src/restrictions.rs`
- `src/grammar.rs`
- `tests/dsl_grammar.rs`
- `experiments/spacetime-dsls/grammar-cases.json`
- `experiments/spacetime-dsls/grammar-reference-results.json`
- `experiments/spacetime-dsls/grammar-reference.py`
- `experiments/spacetime-dsls/grammar-report.md`

## Interface changes

`Condition` has the new public variant `Except(String)`.
The internal `Atom` type retains nested sequences and separated element/separator pairs.
No other public interface changed.

## Checks and remaining work

Passed:

- 206 library tests.
- 41 JVM comparison observations.
- 5 DSL grammar integration tests.
- 2 DSL math tests.
- 5 runtime grammar tests.
- 6 grammar interruption tests.
- 13 existing grammar module tests, with the obsolete rejection test excluded.
- Wasm compilation with `cargo check --target wasm32-unknown-unknown --quiet`.
- Whitespace checks for the changed Rust files.

The existing `tests/grammar_module.rs::unsupported_source_constructs_are_rejected`
still requires `A!excluded` to fail. That expectation is obsolete.
The coordinator must update it because the file is outside this task's writable scope.

An existing direct-REPL limit removes auxiliary grammar definitions from the retained environment.
The comparison cases declare explicit layout before syntax declarations.
The complete module path retains the required definitions.
This task does not change session ownership code.

The coordinator owns the Logo boot pattern-type issue and the whole-application browser checks.
These grammar checks do not establish complete Kata or application execution.
