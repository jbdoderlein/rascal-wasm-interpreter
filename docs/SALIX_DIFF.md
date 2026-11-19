# Salix Diff source execution

Status: implemented for the selected dependency and patch checks.

## Result

The unchanged `salix::Diff`, `salix::util::LCS`, and `vis::Text` sources load through the explicit workspace interface.
Selected native ParseTree declarations and ListRelation operations supply their remaining imported requirements.
The interpreter also executes the unchanged Node, Core, HTML, and Index sources in the test group.
The standard-library imports retain their documented selected native interfaces.
This does not execute the complete original ParseTree or ListRelation library source.

The source fixture compares complete patch values through Rascal equality.
It checks text changes, replacements, attributes, properties, events, extra values, appended children, removed children, and nested patches.
It also checks alien-node replacement and the document-body diff contract.
Checks with unordered map iteration compare sets of edits rather than list display order.

A Counter fixture renders a full document through Index, HTML, and Core.
It decodes ten increment events and three decrement events through Core.
The count changes from 0 to 7. Diff produces the expected nested text patch.
The same fixture runs twice to check repeated application switching.
The fixture does not import App or execute the original Counter module.
It constructs values without a DOM or HTTP transport.

## Library additions

`ListRelation::carrier` supports list relations with two through five columns.
It preserves row order and duplicates, flattens tuple contents, and retains the applicable element type.
An empty input returns an empty list. Heterogeneous fields and named tuple elements have selected reference checks.
A broad declared input can match through its runtime shape, as in the Rascal function dispatcher.
A failed static type match retains the value bound for the result type.
The flattening loop checks interruption and preserves the input and session bindings.

`import ParseTree` supplies selected Tree declarations alongside the existing Symbol, Production, and related schemas.
Tree has appl, cycle, amb, and char constructor declarations.
The declarations include the parseError and src keyword fields and their location defaults.
Constructor signatures support typed function arguments.

Tree constructor execution remains explicitly unsupported.
Constructor metadata has a declaration-only marker. The central construction path checks that marker.
Ordinary source constructors remain executable regardless of their source URI.
This uses the existing declaration metadata, typed evaluator, scopes, and collector.
It does not select a runtime parse-tree value representation or resolve D8.

Tree reification still reaches the existing multiple-keyword ordering restriction.
Five library observations therefore remain explicitly unsupported: three Tree reification checks and two Tree execution checks.
The source Diff checks do not require those operations.

The unchanged `vis::Text.prettyNode` function renders a simple node and a node containing a tuple.
The tuple case exercises carrier through a declared list of values.
Tree-specific rendering remains outside this increment.

## Equality details

An omitted keyword default differs from an explicitly supplied value in the pinned interpreter.
Diff often writes an explicit empty edits list while it constructs a parent patch.
The expected patch values preserve those explicit fields.
The fixture does not remove defaults or compare display text to conceal a difference.

## Executed checks

| Check | Result |
| --- | --- |
| JVM dependency observations | 31 match |
| Dependency implementation scope | 26 supported observations, 5 explicit unsupported cases |
| JVM source observations | Import and 24 calls pass |
| Exact JVM dependency diagnostics | 5 match |
| Native, all targets and features | 419 tests pass |
| IDE Wasm | 1,178 checks pass |
| Terminal Wasm | 1,897 checks pass |
| Chromium | 157 checks pass, no page errors |
| LanguageExercise | 59 pass, 23 unsupported |
| Clippy, warnings denied | Pass |
| Rust format | Pass |

The complete exercise values, diagnostics, source positions, and stopping phases agree between native and Wasm.
The exercise count remains 59. This increment advances the framework dependency graph and patch execution.
Both default Wasm artifacts are identical and contain 2,337,581 bytes.
The browser-content feature remains disabled.

## Remaining Salix work

At this increment, App stopped at its try statement on line 146.
The later [exception increment](EXCEPTIONS.md) removes that blocker and reaches the regex pattern on line 147.
See [the current source observation](../experiments/salix-diff/next-blocker.json).
Implement exceptions and regex patterns, then check the remaining imported declarations.
Webserver and Content callbacks still require explicit host support or an approved adaptation.
The original Counter request/reply cycle and the browser event/DOM interface remain later steps.
OPFS remains on the approved backlog.

## Reference sources

Rascal revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.
Salix revision: `3a803dfd11ede584201f43a741a9ef56b62da5c2`.
Both reference submodules remain unchanged.

- [Diff](../salix-core/src/main/rascal/salix/Diff.rsc).
- [Core](../salix-core/src/main/rascal/salix/Core.rsc).
- [Node](../salix-core/src/main/rascal/salix/Node.rsc).
- [Text rendering](../rascal/src/org/rascalmpl/library/vis/Text.rsc).
- [ParseTree declarations](../rascal/src/org/rascalmpl/library/ParseTree.rsc:162).
- [ListRelation carrier](../rascal/src/org/rascalmpl/library/ListRelation.rsc:32).
- [Reference library observations](../experiments/salix-diff/library-results.json).
- [Reference source observations](../experiments/salix-diff/source-results.json).

## Reproduce

```sh
python3 experiments/salix-diff/run-library.py
python3 experiments/salix-diff/run-source.py
cargo test --test salix_diff
npm run build --prefix betterrascal
node betterrascal/tests/wasm.cjs
node scripts/repl-wasm-smoke.cjs
node betterrascal/tests/browser.cjs
python3 experiments/language-exercise/run.py --check
```

The JVM commands require the existing pinned reference build and dependency classpath.
The experiment includes the reference license notices.
