# String operands for precede conditions

Date: 2026-11-23.
Pinned Rascal revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.

## Behavior and implementation

The reader accepts string operands for both prefix operators:

```rascal
lexical Positive = "ab" << X;
lexical Negative = "ab" !<< X;
```

Positive precede requires the complete string immediately before the subject.
Negative precede rejects that complete string. Neither condition consumes it.
A prefix shorter than the operand fails the positive condition and satisfies the negative condition.
An empty operand always satisfies the positive condition and always fails the negative condition.
Comparison uses Unicode scalar values in their original order, including non-BMP characters.
Escapes are decoded through the existing grammar-string decoder.

The implementation adds `Condition::PrecedeText` and `Condition::NotPrecedeText`.
The shared engine evaluates them as enter conditions.
The comparison traverses the source prefix and operand in reverse without allocating a substring.
Public grammar values retain `precede(lit(text))` and `not-precede(lit(text))`.
The compiler accepts the same literal operands in ordinary reified definitions.
Consecutive class and string conditions use the existing normalization.
A condition outside a repeated field applies to the whole repeated subject.
No host ABI, parser backend, source index, source snapshot, or reference pin changed.
No new architecture decision was required.
Case-insensitive strings and arbitrary grammar-symbol operands remain outside this increment.

Reference sources:

- `stdlib/lang/rascal/syntax/Rascal.rsc:131-139`: precede operators and source precedence.
- `stdlib/lang/rascal/grammar/definition/Symbols.rsc:93-96,123-130`: public condition values and normalization.
- `stdlib/lang/rascal/grammar/ParserGenerator.rsc:541-546`: string and class enter filters.
- `references/rascal/src/org/rascalmpl/parser/gtd/stack/filter/precede/StringPrecedeRequirement.java:32-40`: complete positive comparison and insufficient-prefix rejection.
- `references/rascal/src/org/rascalmpl/parser/gtd/stack/filter/precede/StringPrecedeRestriction.java:32-40`: complete negative comparison and insufficient-prefix acceptance.

## Executed checks

All 26 new reduced JVM cases passed.
The native fixture checks aligned input commands and passing reference observations before comparing runtime results.
Public definitions and unordered condition sets are compared through Rascal equality.
The cases cover complete and reversed prefixes, insufficient input, empty operands, empty subjects, Unicode, field scope, and escaped delimiters.
Seven rejected-input URI/range values agree in native Rust and Wasm.
A reduced `Tag` grammar exercises the backslash restriction used by the official `TagString` declaration.

```sh
python3 experiments/official-module-trees/string-precede-reference.py
cargo test --locked --release --test checker_grammar_string_precede \
  --test restrictions --test checker_grammar_precede \
  --test checker_grammar_line_start --test grammar_module
cargo test --locked --release --test checker_grammar_string_precede unchanged_official_grammar_passes_source_preparation
cargo build --locked --release --target wasm32-unknown-unknown --lib
node experiments/official-module-trees/string-precede-wasm.cjs
python3 experiments/official-module-trees/module-source.py
python3 experiments/official-module-trees/module-initialization.py
cargo fmt --all -- --check
git diff --check
```

The first native batch passed 41 tests.
The official-source regression passed separately, for 42 distinct native tests.
The selected production Wasm check passed 26 observations.
See `string-precede-wasm-results.json` for the measured run.
The smoke runner includes this corpus for future broad checks.
No full suite, browser check, or deployment ran for this increment.

## Official source preparation and initialization

The unchanged official source now passes workspace preparation with no diagnostic and no missing modules.
The probe used 1,626,820 polls from a 10-million-poll budget and took about 381 ms.
The source hash is unchanged. See `module-source-preparation.json`.
The native regression checks the same stage under a 10-million-poll budget.

A separate bounded probe attempts initialization followed by `#Module;`.
Initialization stops before that expression runs.
Its diagnostic is `UnsupportedOperation` at `RascalKeywords`, line 667, offset 24762, length 859:

```text
Only literal alternatives are supported in a keyword declaration.
```

The declaration includes a `BasicType` nonterminal alternative.
The implementation does not omit that alternative or substitute a partial keyword set.
The initialization probe used 2,660,070 polls and took about 520 ms.
Both probes use a 2 GiB address-space limit.
See `module-initialization.json` for the full diagnostic and source hash.

Source preparation does not establish complete grammar semantics, parser construction, or tree equality.
No official public Module tree was produced. The checker milestone remains incomplete.
