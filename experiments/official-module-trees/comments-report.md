# Block comments in grammar layout

Date: 2026-11-22.
Reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.

The grammar reader now accepts block comments wherever its layout is permitted.
It uses the existing parser engine and follow conditions.
The comment ends at the first `*/`. An inner `/*` does not open a nested comment.
Quoted comment delimiters remain string content.
The body excludes NUL, as required by the reference character-class complement.

Reference sources:

- `stdlib/lang/rascal/syntax/Rascal.rsc:592`: the `Comment` lexical definition.
- `stdlib/lang/rascal/grammar/definition/Characters.rsc:156`: complement starts at code point 1.

## Executed checks

All 14 reduced JVM cases pass:

```sh
python3 experiments/official-module-trees/comments-reference.py
```

The runner verifies the pinned revision and loaded evaluator class location.
The cases cover empty comments, Unicode and multiline text, repeated stars, non-nesting,
quoted delimiters, valid tree locations, unterminated comments, extra closers, and NUL rejection.
Definitions and commands remain in `comments-cases.json`.
JVM observations remain in `comments-reference-results.json`.

All three new native tests pass. The initial run found an incorrect expectation for an unterminated command.
The native REPL correctly reports its existing `IncompleteInput` category; direct JVM evaluation reports `ParseError`.
Only the test's runtime expectation changed. Its command and JVM record did not change.
The failed comparison was then rerun by name:

```sh
cargo test --locked --release --test checker_grammar_comments grammar_block_comments_match_the_pinned_jvm
```

The other two tests check the standalone grammar reader and session recovery after interruption.
The new test target was first run through:

```sh
cargo test --locked --release --test checker_grammar_comments --test grammar_module --test runtime_grammar
```

Cargo stopped that initial run at the failing comparison, before the adjacent test targets ran.
Those targets were then run separately and passed all 19 tests:

```sh
cargo test --locked --release --test grammar_module --test runtime_grammar
```

The total is 22 distinct native tests. The existing field and browser suites were not needed for this layout change.
Invalid commands retain the supplied URI and an in-range source position.
Exact native/JVM invalid-command diagnostic positions are not claimed equal.
Rust formatting and diff checks pass.
No full-suite, Wasm, browser, or unrelated JVM corpus run was performed for this increment.

## Official source gate

```sh
python3 experiments/official-module-trees/module-source.py
```

The unchanged owned grammar passes the comment at line 188.
Preparation now stops at line 211, column 43, offset 7643:

```rascal
Type type !>> "[" !selector
```

The reader does not yet accept a production-label exclusion after the lookahead.
The record retains the original source URI and SHA-256.
It used 773,950 interruption polls from a 10-million-poll limit and about 286 ms for preparation.
The process address-space limit was 2 GiB.
No official public Module tree was produced. The milestone remains incomplete.

## Changed files and interfaces

- `src/grammar_module.rs`: block comment layout through the existing grammar builder.
- `tests/checker_grammar_comments.rs`: reduced comparisons, reader checks, and interruption recovery.
- `comments-*`: fixed reference inputs, JVM observations, runner, and this report.
- `module-source-preparation.json`: updated production source gate.
- Plan and milestone documentation: updated status.

No public API, module-loading protocol, runtime value type, parser architecture, or host interface changed.
No owned reference source, provenance manifest, or dependency pin changed.
