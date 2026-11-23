# Official Module-tree milestone

This directory contains reduced grammar comparisons and the public-tree JVM corpus.
The target and completion criteria are in [CHECKER_MILESTONE.md](../../docs/CHECKER_MILESTONE.md).
The fixed Module-tree corpus milestone completed on 2026-11-23. These records do not establish checker execution.

The reference revision is `92135ec11c531a9d92697ba4ea158f16a496d119`.
The runners check that revision and the loaded evaluator class location.
They use the reference build and dependency classpath prepared by
[the checker study](../checker-feasibility/README.md).
No production dependency on a reference checkout was added.

## Follow-on bootstrap concrete support

Selected fixed-grammar quotations and concrete patterns now pass 23 reduced JVM comparisons.
See [bootstrap-concrete-report.md](bootstrap-concrete-report.md) for commands, lifecycle checks, and remaining limits.
This increment does not establish checker execution or complete bootstrap support.

## Reference comparisons

```sh
python3 experiments/official-module-trees/names-reference.py
python3 experiments/official-module-trees/classes-reference.py
python3 experiments/official-module-trees/alternatives-reference.py
python3 experiments/official-module-trees/bootstrap-reference.py
python3 experiments/official-module-trees/bootstrap-concrete-reference.py
python3 experiments/official-module-trees/groups-reference.py
python3 experiments/official-module-trees/comments-reference.py
python3 experiments/official-module-trees/postfix-reference.py
python3 experiments/official-module-trees/module-reference.py
```

`module-corpus.json` retains each complete input string, URI, SHA-256, entry symbol, and expected acceptance.
The inputs cover empty modules, expression bodies, ADTs and block bodies, comments, Unicode, and rejected input.
The Module inputs omit final newlines except in the explicit layout-rejection case.
The start inputs retain surrounding layout.
Do not compare trees from two different input strings as if their locations must match.

`module-reference-results.json` retains the complete public UPTR values for accepted input and exception values for rejected input.
The JSON is compact because the full production metadata is large.
Ordered children remain ordered. Sets and map entries are sorted for serialization.
Each node retains its constructor, datatype when present, children, and keyword parameters.
Generic node attributes retain their names and children too.
This avoids treating unordered display order as semantic equality.
The result also retains the syntax type, start-wrapper status, yield, URI, and source hash.
An ordinary JVM Rascal function matches the Module type and reads its header, body, and name.
Each accepted direct Module case records a successful function inspection.
`module-reference-manifest.json` identifies the pinned grammar and corpus hashes.
`module-reference-summary.json` gives a readable summary of types, root productions, yields, and locations.

The reference produces `Module` for the direct entry and `start[Module]` for the wrapped entry.
The wrapper retains surrounding layout.
The direct entry rejects the corpus case with final comment/layout.
The Unicode case contains both `é` and `😀`; its positions count code points.
Invalid and incomplete inputs retain `ParseError` locations at the supplied URI.

These records are the JVM baseline. The complete fixed corpus now matches native Rust and Wasm.
See [module-completion.md](module-completion.md) for the latest evidence.
The existing evaluator AST is not used as a replacement tree.

## Production source gate

```sh
python3 experiments/official-module-trees/module-source.py
```

This runner supplies the unchanged owned official grammar through public workspace preparation.
It uses 10 million interruption polls, a 60-second process limit, and 2 GiB address space.
The result is in `module-source-preparation.json`.
An explicit diagnostic is a preparation blocker, not a successful grammar load or a public tree.
The `names-*` and `classes-*` reader probes instead replace the annotated header in memory.
Their reports identify that diagnostic reduction.

## Runtime checks

The new native test files use the adjacent reduced JVM records.
Grouped alternatives retain public `alt` and `seq` productions, fields, and layout.
The names, classes, and alternatives reports record each bounded reader increment.
Run the selected tests with `cargo test --locked --release --test checker_bootstrap --test checker_grammar_names --test checker_grammar_classes --test checker_grammar_alternatives`.
The ordinary Wasm smoke suite also runs `tests/wasm/checker-grammar.cjs`.

For direct browser checks, build the current library for `wasm32-unknown-unknown`, then run:

```sh
node experiments/official-module-trees/browser-check.cjs
```

The browser runner starts a local HTTP server and executes the Wasm locally in Chromium and Firefox.
It uses the same reduced grammar commands, selected bootstrap operations, and interruption recovery.
It writes browser versions and per-case observations to `browser-results.json`.
No JVM parser or remote parser runs in that browser check.

`checker-source-frontier.json` records a separate preparation probe of the unchanged 80-source Checker closure.
It advances beyond the bootstrap tag and stops at the unregistered `util::Benchmark::heapDump` native declaration.
The probe uses `checker_probe prepare`, 100 million polls, 30 seconds, and 2 GiB address space.
It does not establish initialization or checking. The first official grammar blocker remains separate.

## Previous broad checkpoint, 2026-11-22

At commit `73c81f3`, the combined checks passed:

- 589 native release tests with all features.
- 2,643 Wasm smoke checks with `browser-content,browser-salix`.
- 114 checks in Chromium and 114 checks in Firefox.
- 116 reduced JVM cases and 14 official public-tree JVM observations.
- Rust formatting and diff checks.

`checks.json` records the source hashes, Wasm hash, tool versions, commands, and counts.
`browser-results.json` contains the browser observations.
That checkpoint reached the nested associativity group at original line 131.
The fixed bootstrap concrete parser path and native/Wasm official-tree comparisons remain incomplete.

## Previous focused increment: nested groups

Nested associativity groups and generic `Tree` labels and fields now pass focused native checks.
The official source gate reaches a block comment at line 188.
The 27 shared cases in `groups-cases.json` match the pinned JVM.
Separate JVM-only controls retain ambiguity counts and a known error-range difference.
See [groups-implementation.md](groups-implementation.md) for the executed checks and limits.
The previous broad checkpoint above was not rerun for this increment.

## Previous focused increment: grammar block comments

Block comments now work in the grammar reader's layout rules.
The selected checks pass: 22 native tests and 14 reduced JVM cases.
The unchanged official source advances from line 188 to line 211, where a production-label exclusion follows a lookahead.
See [comments-report.md](comments-report.md) for commands, semantics, and limits.
The previous broad checkpoint was not rerun.

## Previous focused increment: postfix conditions

Exclusions after labels and supported lookahead operands now work.
The selected checks pass: 29 native tests and 26 shared JVM cases.
The unchanged official source reaches parameterized symbols at line 214.
A separate JVM control records a parser-generator failure for one exclusion-before-label form.
See [postfix-report.md](postfix-report.md) for scope, checks, and limits.
The previous broad checkpoint was not rerun.

## Previous focused increment: parameterized grammar definitions

Syntax and lexical templates now use the shared reified-grammar compiler.
The focused checks pass: 53 native tests, 26 reduced JVM cases, and 33 selected Wasm checks.
The unchanged official source reaches the valid production label `left:` at line 382.
See [parameters-implementation.md](parameters-implementation.md) for commands and limits.
See [parameters-report.md](parameters-report.md) for the pinned JVM semantics and source citations.
The previous broad checkpoint was not rerun. No browser checks ran for this increment.

## Previous focused increment: associativity words as labels

The reader now accepts unescaped `left` and `right` production labels.
The focused checks pass: 22 native tests and 16 reduced JVM cases.
The unchanged official source reaches a prefix precede condition at line 430.
See [modifier-labels-implementation.md](modifier-labels-implementation.md) for commands and limits.
See [modifier-labels-report.md](modifier-labels-report.md) for the reference evidence.
No full suite, Wasm check, or browser check ran for this increment.

## Previous focused increment: prefix class precede conditions

The reader accepts positive and negative prefix class conditions and complemented operands.
The focused checks pass: 21 native tests and 25 reduced JVM cases.
The unchanged official source reaches the line-start marker `^` at line 557.
See [precede-implementation.md](precede-implementation.md) for commands and limits.
See [precede-report.md](precede-report.md) for the reference evidence.
No full suite, Wasm check, or browser check ran for this increment.

## Previous focused increment: line-start conditions

Unambiguous line-start conditions use the reference line index.
The focused checks pass: 26 native tests, 22 new JVM cases, and 47 selected Wasm observations.
Three ambiguous source controls remain rejected with a documented diagnostic difference.
The unchanged official source reaches string precede operands at line 569.
See [line-start-report.md](line-start-report.md) for commands, source citations, and limits.
No full suite or browser check ran for this increment.

## Previous focused increment: string precede conditions

The reader and shared engine accept string operands for `<<` and `!<<`.
The focused checks pass: 42 native tests, 26 new JVM cases, and 26 selected Wasm observations.
The unchanged official grammar now passes source preparation.
The separate initialization probe stops at the nonliteral `BasicType` alternative in `RascalKeywords`, line 667.
See [string-precede-report.md](string-precede-report.md) for semantics, commands, and limits.
`module-source-preparation.json` and `module-initialization.json` record the two separate stages.
No full suite or browser check ran for this increment.

## Previous focused increment: nonliteral keyword alternatives

Keyword definitions retain nonliteral alternatives. Parser construction expands keyword aliases and emits supported literal and class filters.
The reduced cases follow the pinned generator's treatment of sort, regular, and multi-symbol alternatives.
The focused checks pass: 49 native tests, 19 new JVM cases, and 20 selected Wasm observations.
The unchanged official grammar now initializes and reifies `#Module` in native Rust and Wasm.
The new parser-construction probe stops at priorities on repeated recursive symbols.
See [keywords-report.md](keywords-report.md) for the measured behavior and limits.
`module-initialization.json` and `module-parser.json` record these separate stages.
No full suite or browser check ran for this increment.

## Completed Module-tree checkpoint, 2026-11-23

All 14 official corpus observations match native Rust, Wasm, Chromium, and Firefox.
The checkpoint passes 78 focused native tests, 26 new reduced JVM cases, 56 selected Wasm observations,
and 30 observations in each browser.
The unchanged official grammar loads through explicit module sources. No productions or metadata were omitted.
`module-completion.md` records the implementation, checks, memory use, and remaining checker blockers.
`module-checks.json` identifies source and artifact hashes.
The previous broad checkpoint was not rerun. No application gallery or deployment ran.
