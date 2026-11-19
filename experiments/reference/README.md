# JVM reference experiment

Status: executed on 2026-11-06.
This experiment defines small baseline cases for the browser interpreter and parser study.
It is not a new interpreter or a browser test.

## Execute

Requirements: Java 11 or later, Maven, Python 3, and access to the dependencies in the reference POM.
Run this command from the repository root:

```sh
python3 experiments/reference/run.py
```

The script builds Java classes from the Rascal submodule without compiling its Rascal library or documentation.
It compiles the Java probe and executes the fixed commands in evaluator sessions.
The shared expression example starts a fresh session to avoid combining it with earlier grammar definitions.
The evaluator class must load from that source build.
The probe also loads the shared example from `examples/Example/Expressions.rsc`.
All experiment modules remain outside the reference submodule.

The script writes local results to `results.json` and tool information to `environment.json`.
It writes build and execution logs to `build/`.
The checked baseline uses [baseline-results.json](baseline-results.json) and [baseline-environment.json](baseline-environment.json).
The script does not overwrite those checked snapshots.

## Observed baseline

All 71 observations match their explicit expectations.
There are 68 acceptance cases, two reference observations, and one known reference issue.
The new evaluator cases cover integer behavior, typed state, functions, output calls, and string display.
The probe log records output, but the JSON assertions do not yet compare output text.
An additional observation confirms that inferred declarations exist in the reference. They remain outside the first browser subset.
The known issue does not define desired browser behavior.

| Area | Observed behavior |
| --- | --- |
| REPL state | A declaration and assignment remain available to later commands |
| Error continuation | The evaluator accepts another command after the selected invalid inputs |
| Modules | The experiment imports a module and calls its function |
| Recursion | Direct left recursion, mutual recursion, and nullable recursion parse successfully |
| Priorities | Multiplication binds within addition, and addition groups to the left |
| Layout | The parse tree retains whitespace in its yielded text |
| Lexical follow | Two numbers accept separating whitespace, but cannot split a consecutive digit sequence |
| Ambiguity | The default API rejects ambiguity; explicit allowance retains two alternatives |
| Cycles | A nullable self-cycle terminates with a cycle value in the forest |
| Locations | Valid trees and parse errors retain the input source and selected offsets |
| Unicode | One non-BMP character occupies one position in the tested parser spans |
| Runtime grammar | A REPL declaration adds a grammar that parses new input without rebuilding the reference |
| Concrete syntax | Quotations, typed holes, concrete patterns, and a visit transformation execute |

The grammar fixture does not establish support for every Rascal grammar construct.
For example, it does not test modular priority chains, nullable separated lists, or semantic parser filters.

## Important distinctions

The direct `Evaluator.eval` call reports `ParseError` for the selected malformed declaration.
This harness does not test shell formatting or editor diagnostics.

The command `1 + * 2` triggers the reference's internal `Ambiguous` assertion.
The probe records it as `reference-issue` and continues.
A new browser interpreter should produce a diagnostic rather than reproduce this internal assertion.

A parsed tree and a quoted tree can differ because their source metadata differs.
The source-equality observation expects `false` for that case.
The quotation and typed-hole checks remove keyword metadata with `unsetRec` before comparing structure.
Separate cases check source spans explicitly.
That normalization is specific to these checks. It does not redefine Rascal tree equality.

## Limits

These tests run the pinned JVM reference only.
They establish expected behavior for later Rust comparisons.
They do not establish Rust behavior, browser performance, full grammar support, or a stable production interface.
