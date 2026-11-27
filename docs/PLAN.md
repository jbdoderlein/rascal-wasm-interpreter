# Project plan

Updated: 2026-11-23. This file records the current plan. Detailed reports retain dated implementation history.

## Purpose

Implement a useful Rascal subset in Rust that runs locally in a browser through WebAssembly.
Keep user-defined syntax central to the runtime. Follow the pinned Rascal interpreter for language semantics.
General Java interoperability and complete Rascal packaging remain outside the target.
See [AGENTS.md](../AGENTS.md) for shared contributor rules and [DECISIONS.md](DECISIONS.md) for architecture status.

## Current status

| Area | Current result | Record |
| --- | --- | --- |
| Runtime and REPL | Persistent variables, closures, collections, matching, traversal, modules, and cooperative interruption are implemented for selected cases. | [Language exercise](LANGUAGE_EXERCISE.md), [scope ownership](SHARED_VALUES.md) |
| User syntax | Runtime grammar declarations, parsing, typed trees, and selected concrete construction and rewriting work. The official Module-tree corpus matches the JVM. Selected bootstrap quotations and scalar/list patterns now use the fixed Rascal grammar. Broader bootstrap coverage remains incomplete. | [REPL grammars](GRAMMAR_REPL.md), [grammar modules](GRAMMAR_MODULES.md) |
| SpaceTime | QL, Kata, Logo, SSLogo, and Meta Logo run in independent gallery frames. Browser checks include events and state retention. | [Gallery](../examples/spacetime-dsls/README.md) |
| QL branches | Selecting a past state, changing its source, and committing the aligned draft pass browser and reference checks. | [Gallery verification](../experiments/spacetime-dsls/README.md) |
| Website | The runtime site has a home REPL and an Examples menu. GitHub Actions builds and deploys it. Pages isolation is implemented. | [Website](WEBSITE.md) |
| Grammar playground | A site page shows a grammar, a program, and its parse tree. `implode` is the next task. | [Playground](GRAMMAR_PLAYGROUND.md) |
| BetterRascal | The IDE has a separate repository and Pages site. Its deployment still pins the earlier v0.1.1 SDK archive. | [Packaging](PACKAGING.md) |
| Standard library | Standard-library source ships with the runtime. Selected source modules and native bindings work. Full library coverage is not established. | [Supported signatures](STANDARD_LIBRARY.md), [portability inventory](STDLIB_PORTABILITY.md) |
| Checker | The unchanged checker initializes in native Rust and Wasm. The first successful type-checking call still needs verification. | [Checker assessment](CHECKER_FEASIBILITY.md) |

The last broad runtime checkpoint, commit `73c81f3` from 2026-11-22, passed 589 native release tests and 2,643 Wasm checks.
That broad checkpoint also passed 114 reduced checks in each of Chromium and Firefox.
See [the check record](../experiments/official-module-trees/checks.json).
The website was checked in Chromium, Firefox, GitHub Actions, and at its public URL after deployment.

## Coverage refresh, 2026-11-22

The unchanged user exercise contains 82 complete cases:

- The pinned JVM passes all 82 cases.
- Native Rust passes 67 cases. Fifteen cases stop at unsupported syntax or dependencies.
- Production Wasm matches every native value, diagnostic, source location, and stopping phase.
- No case returns false, reaches an unexpected error, or exhausts the exercise budget.

The count increased from 63 to 67. The new passes are descendant patterns, `solve`, concrete syntax construction, and concrete rewriting.
This is a complete-case count. A compound case can stop before it exercises other supported features.
Fourteen remaining cases stop during test declaration. One stops during helper setup.
See [the generated inventory](LANGUAGE_EXERCISE.md) for each first stopping point.

The checker closure still contains 80 source modules and has no missing static source dependency.
With the recorded higher budgets, 31 modules pass their own syntax preparation and 49 reach preparation blockers.
Syntax acceptance does not establish module initialization or type-checking support.
At that refresh, Checker stopped at `@bootstrapParser`. Summary stopped at its annotated local helper.
See [the refreshed checker report](CHECKER_FEASIBILITY.md) and [the refresh manifest](../experiments/checker-feasibility/coverage-refresh.json).

## Completed milestone: official Rascal Module trees

The user selected this milestone on 2026-11-22:

> Parse a small module with the official Rascal grammar and compare its public parse tree with the pinned JVM.

[CHECKER_MILESTONE.md](CHECKER_MILESTONE.md) defines the bounded cases, required evidence, and completion criteria.
The result must be a public Rascal syntax tree that the checker can consume.
An internal evaluator AST or a successful grammar recognition result does not complete the milestone.

Implementation follows the measured grammar and source-loading gates:

1. Establish the pinned meaning of `@bootstrapParser` and the required grammar attributes.
2. Resolve escaped production labels and subsequent grammar-reader blockers with reduced reference cases.
3. Load the official grammar and produce a public Module tree for the first small input.
4. Compare tree structure, labels, layout, type, and source locations in native Rust and Wasm.

Keep diagnostic source reductions separate from executable compatibility claims.
Do not omit unsupported official productions or silently ignore their metadata.
Completed on 2026-11-23 for the fixed 14-observation corpus.
Escaped grammar labels, complemented follow conditions, and grouped alternatives have reduced JVM comparisons.
The source loader retains bootstrap module metadata. The follow-on increment implements selected fixed-grammar quotations and patterns.
All complete public trees and rejected-input ranges in that corpus match native Rust, Wasm, Chromium, and Firefox.
Nested associativity groups now follow the reference normalization rules.
Generic `Tree` values expose grammar labels and fields.
Block comments in grammar layout are implemented. Focused native checks pass.
Production-label exclusions after lookahead are implemented, with field-label scope retained.
Parameterized syntax and lexical templates now use the shared reified-grammar compiler.
Associativity words such as `left` and `right` now work as production labels.
Positive and negative class precede conditions now support complemented operands and labeled list subjects.
Line-start conditions use the reference source index. Ambiguous repeated or labeled source forms remain rejected.
String precede operands now support complete Unicode strings and empty operands.
The unchanged official grammar passes source preparation and initialization. Its public `#Module` type reifies.
The compiler no longer rejects repetitions inside priority groups. The reference filters only direct outer recursive positions.
Tag contents retain their braces. A sole unmodified `()` becomes an empty production body.
The checkpoint passes 78 focused native tests, 56 selected Wasm observations, and 30 observations in each browser.
See [the completion report](../experiments/official-module-trees/module-completion.md).
A rejected operator chain still has a native/JVM error-range difference.
See [the implementation records](../experiments/official-module-trees/README.md) for the current source gate and executed checks.

## Bootstrap concrete increment, 2026-11-23

Selected marked-module quotations and concrete patterns now use the bundled official grammar through the existing shared engine.
Twenty-three reduced JVM observations match native Rust and Wasm.
The increment passes 22 focused native tests and 151 selected Wasm checks.
The checks include scope isolation, scalar/list holes, function parameters, captured input regions, interruption, reset, and retained closures.
No browser or full-suite run was required for this bounded interpreter change.
See [the report](../experiments/official-module-trees/bootstrap-concrete-report.md) for the limits and executed commands.
The checker does not execute yet. The follow-on Benchmark increment removes that preparation blocker. The subsequent Monitor, Reflective, memo, and datetime increments advance preparation to inline typed parsing in CheckerCommon.rsc.

## Benchmark increment, 2026-11-23

The unchanged Benchmark source now imports. Native clocks and source benchmark helpers pass reduced JVM comparisons.
A bounded preparation probe advances the original checker closure to `util::Monitor::jobStart`.
Nine focused native tests and 30 selected Wasm checks pass.
The approved browser clocks now support elapsed-time benchmarks in Wasm.
The follow-on checks pass 45 Benchmark Wasm cases, 25 parser Wasm cases, and 11 worker cases in each of Chromium and Firefox.
CPU clocks remain unsupported in Wasm.
See [the Benchmark record](../experiments/benchmark-library/README.md).

## Monitor increment, 2026-11-23

The unchanged Monitor source now imports with the pinned headless monitor behavior.
Nineteen JVM observations match native Rust. Ten focused native tests pass.
The source job and loop helpers execute. Interruption preserves completed writes and permits session recovery.
The original checker preparation now stops at `util::Reflective::getLineSeparator`.
No Wasm or browser checks ran for this target-independent increment.
See [the Monitor record](../experiments/monitor-library/README.md).

## Reflective increment, 2026-11-23

The fixed Reflective parser adapter, line separator, and interpreter mode pass ten reduced JVM comparisons.
Twenty focused native tests pass. Qualified syntax types now use the existing qualified-type table.
The adapter uses the shared fixed grammar and resource reader. It does not evaluate the parsed module.
Native adapter tests use a reduced API module because the complete Reflective import still needs lang::manifest::IO::readManifest.
The unchanged checker preparation advances to the configured @memo tag in ModuleLocations.rsc at line 105.
No Wasm or browser checks ran for this increment.
See [the Reflective record](../experiments/reflective-library/README.md).

## Memo increment, 2026-11-23

Named module functions now support memo tags, configuration expressions, idle expiration, and size limits.
The approved session-owned cache participates in scope tracing. Retained functions keep their caches after reload.
Seventeen JVM observations match native Rust and Wasm.
The broad native run passes 634 tests. One additional focused collector test passes afterward.
Thirty-eight selected Wasm checks pass. No browser checks or deployment ran.
The original checker preparation now stops at the datetime type in CheckerCommon.rsc at line 99.
See [the memo record](../experiments/memo/README.md) for limits, reference quirks, and executed checks.

## Datetime increment, 2026-11-23

The datetime primitive now supports selected literals, fields, comparisons, containers, datatype fields, reification, and text values.
Twenty-five JVM observations match native Rust and Wasm. Twenty-one focused native tests and 27 selected Wasm checks pass.
No full suite or browser checks ran for this isolated scalar increment.
Default-timezone conversion and the DateTime native library remain unsupported.
The original checker preparation now stops at inline typed parsing in CheckerCommon.rsc at line 272.
See [the datetime record](../experiments/datetime/README.md) for supported forms, errors, and probe bounds.

## Inline typed parsing increment, 2026-11-23

Inline `[Type] expression` parsing now accepts selected syntax types and string or location input.
It uses the defining module's visible grammar, or the fixed grammar for a bootstrap module.
Nineteen reduced JVM observations match native Rust and Wasm.
Fifteen focused native tests and 29 selected Wasm checks pass. No full suite or browser checks ran.
Ambiguous input remains explicitly rejected. Full JVM ambiguity support is not established.
The original checker preparation now stops at the multiple-index lookup in CheckerCommon.rsc at line 356.
See [the inline parsing record](../experiments/inline-parsing/README.md) for limits and probe bounds.

## Multiple-index relation selection increment, 2026-11-23

Relation and list-relation expressions now accept multiple scalar, set, and wildcard indices.
A block comment after a catch pattern no longer creates a regex ambiguity.
Thirty-five JVM observations match native Rust and Wasm. Twenty-one focused native tests pass.
No full suite or browser checks ran.
The original checker preparation now passes CheckerCommon source and stops at a separated repetition type in a concrete pattern hole.
The diagnostic is in RascalConfig.rsc at line 521, column 63.
See [the selection record](../experiments/relation-selection/README.md) for limits and probe bounds.

## Separated concrete hole increment, 2026-11-23

Concrete holes now support selected separated star and plus types, including empty and nonempty captures.
The checker-style call pattern also resolves its parameterized KeywordArguments[Expression] hole.
Nineteen JVM observations match native Rust. Sixteen focused native tests pass.
No full suite, Wasm, or browser checks ran for this increment.
The original checker preparation no longer reports unsupported syntax at RascalConfig.rsc line 521.
It now reports module ambiguity. Forest inspection finds a block ambiguity at line 71 and declaration grouping at line 140.
The 2 GiB probe reached its address limit. The 3 GiB probe returned the ambiguity within the unchanged poll and time bounds.
See [the separated hole record](../experiments/separated-holes/README.md) for supported forms, limits, and evidence.

## Parse forest increment, 2026-11-27

The user selected ambiguity support for the grammar playground.
`parse` now supports `allowAmbiguity` and `maxAmbDepth`. Inline parsing returns forests, as `Expression.AsType` does.
Default parsing throws a catchable `Ambiguity(loc, str, str)`.
The forest converter follows the reference sort and list flatteners, including sublist clusters.
Forty-two JVM observations match native Rust and production Wasm. Forty-eight Wasm checks pass.
The playground shows clusters and their alternatives. Its browser check passes in Chromium and Firefox.
Recovery, filters, `parser` options, and cyclic forests remain unsupported.
See [the parse forest record](../experiments/ambiguity/README.md).

## Active direction: bootstrap concrete patterns for the checker

1. Extend official concrete-pattern support from the verified scalar/list and function-parameter cases to further checker cases.
2. Continue preparation beyond RascalConfig. Measure the checker probe memory cost and resolve the next confirmed language or native service blocker.
3. Select the checker service boundary from measured calls. The core adapter and complete upstream driver remain design alternatives.
4. Execute small checker cases in native Rust and Wasm. Compare messages and source ranges with the JVM.
5. Add BetterRascal diagnostics after the checker result and location contract is verified.

This sequence keeps the existing Rascal checker as the coverage target.
A new checker implementation, LSP transport, or editor service architecture is not selected.

## Application regression work

Select application checks when the changed behavior can affect them, or at a milestone or release checkpoint:

- Model editing and invalid model input.
- Repeated source edits, draft discard, and branch navigation.
- Migration failures and recovery across the five DSLs.
- Interruption, reset, reload, and retained callbacks during these operations.

These operations are not established by the selected successful gallery scenarios.
Saved-image persistence remains removed from the prepared SpaceTime example, as the user requested.

## Deferred work

| Work | Status and next requirement |
| --- | --- |
| SDK release | Publish a new runtime archive and update BetterRascal's release pin. This is separate from the selected coverage task. |
| Browser filesystem | OPFS is the confirmed backend. Its probe passes persistence operations. Select the first Rascal IO operations and worker protocol before implementation. `browser:///...` remains a proposed scheme. |
| Performance | Repeat startup and memory measurements with current applications. Select changes from the profiles. Prepared concrete patterns, shared metadata, schema reuse, and borrowed type checks are already implemented. |
| Larger recursion workloads | The confirmed guard is 96 calls. The checked debug configuration requires a 4 MiB thread stack. A different evaluator stack design remains future work. |
| Rust/Wasm extensions | The proposal exists. No general extension ABI or FFI is selected. See [native extensions](NATIVE_EXTENSIONS.md). |
| Native JSON | Deferred optimization candidate. Preserve the current JSON path until measurements select a replacement. |
| Memo application integration | The language feature is implemented for selected module functions. Restore the prepared SpaceTime annotation only with its application checkpoint. |
| Remaining portable library support | Use the source inventory and exact native signatures. A Java annotation alone does not exclude a portable operation. |

## Verification and records

Use [the test strategy](TESTING.md) to select local checks.
Small language increments use focused native tests by default.
Reserve Wasm, browser, and broad regression runs for the affected behavior and defined checkpoints.

Compare reduced cases with the pinned JVM before widening each feature target.
Keep unsupported cases, false results, resource limits, and reference failures separate.
Use Rascal equality for unordered collections. Check diagnostics and source locations.
Native execution alone does not establish browser behavior.

The current coverage commands and bounds are in [the exercise guide](../experiments/language-exercise/README.md)
and [the checker guide](../experiments/checker-feasibility/README.md).
Architecture confirmations remain in DECISIONS.md. Dated implementation and performance reports remain evidence for their recorded workloads.
