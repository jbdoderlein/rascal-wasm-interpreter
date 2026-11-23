# Official Module-tree completion checkpoint

Date: 2026-11-23.
Pinned Rascal revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.
Status: the fixed Module-tree milestone is complete. The checker does not run yet.

## Result

All 14 observations in `module-corpus.json` match the recorded JVM baseline.
Nine accepted inputs produce matching complete public UPTR trees.
Five rejected inputs produce matching ParseError URIs, offsets, lengths, and line/column ranges.
The accepted cases cover empty modules, expression-bodied functions, an ADT and block body, comments and layout, and Unicode.
Both `Module` and `start[Module]` entry types match the reference.
The direct entry rejects the final-layout specimen. The wrapped entry retains surrounding layout.

The native comparison checks every constructor, datatype, ordered child, attribute, keyword field, and location.
It normalizes sets and maps for comparison. It does not compare unordered display order.
An ordinary Rascal function accepts a Module parameter, matches its type, and reads its header, body, and name.

Wasm and browser checks perform a second traversal through ordinary typed Rascal functions in `TreeProbe.rsc`.
That traversal identifies the public datatypes and retains all children and keyword parameters.
It returns flat descriptors through the existing JSON library. The test harness reconstructs and compares the complete values.
The flat form keeps test transport within the existing JSON nesting limit.
No runtime limit was raised. Tree constructor execution was not added for the test harness.
The rendering functions also assert that each yielded string equals the exact input.

The browser executes the production Wasm locally in Chromium and Firefox.
Only the Wasm bytes come from the local HTTP server. No JVM or remote parser executes for these checks.
Interruption is checked during official-input processing, using the input URI to distinguish that stage from command preparation.
The session retains a REPL binding and can declare and parse a user grammar after interruption.

## Changes that removed the last differences

The compiler previously rejected a priority group if any member contained a repeated recursive symbol.
The pinned `Priorities.rsc` filters only direct outer recursive positions.
It compares the complete symbol with the production head after stripping labels and conditions.
An `iter`, optional, or separated-list symbol is not equal to that head.
The shared engine's helper nonterminals already preserve this boundary.
The blanket rejection and its helper were removed. No deep priority propagation was added.

Twenty-six reduced JVM cases establish this boundary for plus, star, separated lists, optional symbols, and associativity.
They also verify that direct recursive associativity still applies.
Three boundary inputs remain ambiguous, as in the reference.
The JVM's thrown Ambiguity exception maps to the runtime's `Ambiguity` diagnostic in these controls.
Only their ambiguity category is compared. The official ParseError corpus checks exact ranges separately.

Complete tree comparison exposed two additional metadata differences:

- A tag such as `@breakable{expression}` retains `{expression}` in its node argument. The braces must remain present.
- A production whose sole unmodified symbol is `()` has an empty body. A labeled empty symbol retains its wrapper.

These corrections follow `Attributes.rsc:30-35` and `Productions.rsc:62-72`.
Reduced cases check nested tag contents and both empty-symbol forms.
No source snapshot, reference revision, parser backend, host ABI, or architecture decision changed.
The official grammar source, annotated header, production set, and metadata remain intact.

## Executed checks

```sh
python3 experiments/official-module-trees/repeated-priority-reference.py
python3 experiments/official-module-trees/module-parser.py
cargo test --locked --release --test checker_grammar_repeated_priority \
  --test checker_grammar_groups --test grammar_module --test restrictions --test runtime_grammar
cargo test --locked --release --lib grammar_values::tests
cargo test --locked --release --lib session::module_tree_tests::official_module_corpus_matches_complete_jvm_trees
cargo test --locked --release --test dsl_grammar --test dsl_layouts --test dsl_reification
cargo build --locked --release --target wasm32-unknown-unknown --lib
node experiments/official-module-trees/module-wasm.cjs
node experiments/official-module-trees/module-browser-check.cjs
cargo fmt --all -- --check
git diff --check
```

The focused native checks pass 78 distinct tests: 57 integration tests, 20 grammar-value unit tests, and one full-corpus test.
The corpus test contains all 14 official observations. It is not counted as 14 separate native tests.
The new reduced JVM corpus passes 26 cases.
The unchanged official JVM corpus was reused. Its input, grammar, corpus, and revision hashes remain checked.
The production Wasm check passes 56 observations: 26 reduced cases and 30 official-corpus and recovery checks.
Chromium and Firefox each pass the same 30 official-corpus and recovery checks.

`module-native-results.json`, `module-wasm-results.json`, and `module-browser-results.json` retain the observations.
`module-checks.json` records source and artifact hashes.
The native test writes its immediate output to ignored `target/module-native-checks.json`.
The checkpoint copies that result into this directory.
Future broad Wasm smoke checks include both new suites. The broad suite was not run for this increment.
No application gallery, deployment, new JVM official-tree run, browser download, or reference-pin update ran.

## Bounds and measured resource use

The separate native probe loads the unchanged official grammar and parses `module Empty`.
It requests the root production definition, which is `label("default",sort("Module"))`.
The probe uses 3,729,974 interruption polls from a 10-million-poll budget.
It took about 941 ms and used 293,105,664 bytes of peak resident memory, measured by GNU time.
The process has a 2 GiB address-space limit and a 60-second timeout.
See `module-parser.json` for the measured run and unchanged grammar hash.

The native full-corpus test uses a 10-million-poll budget per parsing command.
The first command includes module loading. Later commands reuse the same session.
The selected Wasm and browser records contain elapsed time and allocated linear memory.
They include the Rascal test traversal, JSON transport, comparisons, and recovery checks.
They are not isolated parser benchmarks or worst-case memory bounds.

## Remaining checker work

The next coverage direction is the fixed bootstrap concrete path used by Checker and TypePal patterns.
Module parsing through ordinary ParseTree operations now works. Bootstrap concrete expressions and patterns remain explicitly unsupported.
Direct ParseTree constructor execution also remains unsupported.
The original Checker source closure still has the separately recorded `util::Benchmark::heapDump` declaration blocker.
This checkpoint did not rerun that whole closure or establish checker initialization.
Other language, library, and diagnostic limits remain outside this corpus.
The previously recorded non-associative-chain error-range difference remains open.
No checker service adapter, LSP transport, or BetterRascal diagnostic integration was selected or implemented.
