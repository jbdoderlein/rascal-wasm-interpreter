# Upstream Rascal test modules

The runtime carries the main Rascal test source tree under
`stdlib/lang/rascal/tests`. Existing coverage includes reduced reference
probes, selected upstream cases, and the separate `LanguageExercise` fixture.

The runtime at `c0fefdd` contains 271 of the 274 `.rsc` files in this tree
at the pinned JVM revision `01991b1c25`. All 271 copies match the upstream
bytes. The three absent files are `concrete/AmbiguityExceptionTest.rsc`,
`imports/Imports10.rsc`, and `imports/M10.rsc`. The older reference
`92135ec11c` has 271 files in the tree. The local snapshot at that pin has
all 271. These counts include helper modules. The JVM suite also has parser
tests in other trees, checker tests, and Java JUnit tests.

## Run the pilot

From the repository root:

```sh
python3 experiments/upstream-tests/run.py --output /tmp/rascal-upstream-results.json
```

This uses the recorded JVM results for the revision in
`stdlib/provenance.json`. Both reference revisions above have pilot results.
The runner checks each test module's source hash before starting Rust.

For the `01991b1c25` snapshot, the basic, concrete syntax, functionality,
library, and modules groups also have recorded JVM results. The modules group
contains `extend_function1`, `extends1` to `extends5`, `imports`, and `loading`.
Use the group file to avoid another JVM run.

## Property tests

A test with parameters is a property test (D48). The JVM probe runs each
property test as `TestEvaluator` does, once with each of the seeds 1, 2, and 3.
It reads `@tries`, `@maxDepth`, `@maxWidth`, and `@expected`. The status is
`passed` or `failed` when the three runs agree. Otherwise the status is
`flaky`, and the native runner reports `reference_flaky` and does not run the
test.

The native runner calls `Session::run_property_test` once with seed 1. The
runtime generator follows vallang `randomValue`, but the random numbers are not
the same as in the JVM. Compare the pass or fail result only. The native
`output` field gives the seed and the arguments of a failing try. A property
test gets 4 times the call budget.

## Release checks

The workflow `.github/workflows/release-checks.yml` runs the five groups on
each pushed `v*` tag and on a manual request (D47). It writes the table from
`summary.py` to the job summary. The `upstream-results` artifact includes
the Markdown report and the raw native results.

The report assigns each JVM-passing test to one of four categories:

| Category | Meaning |
| --- | --- |
| Passed | The native result meets the reference test. |
| Error | An assertion fails, an exception differs, or the test cannot run because of an unexpected diagnostic or runner failure. |
| Not implemented | The test encounters a known missing feature, library operation, or test runner capability. |
| Unsupported by design | A recorded project decision accounts for the observed result. |

The report lists each open test or module load blocker under its category.
The `Not compared` column counts ignored tests and cases without a stable
JVM pass. A focused report counts only the modules in the native results.

[Coverage classifications](coverage-classifications.json) record exceptions
to the general diagnostic rules. Each entry matches the observed message
and can also identify the module and test. A test that passes always counts
as passed. A changed diagnostic must match another rule to retain its
classification. Add a reason and cite the decision for each entry marked
`design`.

To make the same report locally:

```sh
python3 experiments/upstream-tests/summary.py \
  basic experiments/upstream-tests/reference-01991b1c25-basic.json /tmp/basic.json
```

Give one group name, baseline, and native result file for each group.

The native comparison on 2026-12-23 records 6,229 passes out of 6,280
JVM passes on `01991b1c25`. There are 42 cases that need implementation
and nine that are unsupported by design. The error count is zero.

The Basic and Functionality comparison gives these results.
The native runner enables local file access under D54.

| Group | JVM passes | Native passes | Error | Not implemented | Unsupported by design |
| --- | ---: | ---: | ---: | ---: | ---: |
| Basic | 1,131 | 1,124 | 0 | 0 | 7 |
| Functionality | 2,837 | 2,837 | 0 | 0 | 0 |

The seven remaining Basic cases require capabilities outside the approved
scope or depend on the JVM stack overflow behavior.

With LLVM instrumentation, these two groups reached 24,951 of the 41,789
interpreter lines in the native test runner (59.71%). Before the changes,
they reached 24,119 of 41,130 lines (58.64%). Both runs used Rust 1.88.0
and the default features.

```sh
python3 experiments/upstream-tests/run.py \
  --baseline experiments/upstream-tests/reference-01991b1c25-basic.json
python3 experiments/upstream-tests/run.py \
  --baseline experiments/upstream-tests/reference-01991b1c25-concrete.json
python3 experiments/upstream-tests/run.py \
  --baseline experiments/upstream-tests/reference-01991b1c25-functionality.json
```

To run fewer tests:

```sh
python3 experiments/upstream-tests/run.py --module concrete/CaseInsensitiveMatching
```

To add another upstream module or group, supply the matching JVM checkout and
its Maven dependency classpath. For example, with the local checkout at
`01991b1c25`:

```sh
python3 experiments/upstream-tests/run.py \
  --reference references/rascal-next \
  --classpath-file references/rascal-next-classpath.txt \
  --module basic \
  --baseline /tmp/rascal-basic-jvm.json \
  --output /tmp/rascal-basic-native.json
```

The JVM discovers tests with `ModuleEnvironment.getTests()`. The pilot
executes public, non-overloaded, zero-argument tests. It records ignored
tests, tests with parameters, and private tests separately. The JVM and
Rust each load the unchanged module once per run and call selected tests
in declaration order. The JVM calls the test function directly. Rust calls
it through the public session API. The runner records module load errors
separately from case results and keeps Rust diagnostic ranges. Each module
load has a work budget of 15 million checkpoints. Each call has a budget of
one million checkpoints. Use `--call-budget` to measure cases that reach
the per-call limit.

Each native module runs in a separate process with a 60-second wall time
limit. Use `--module-timeout` to set a different limit. The report keeps
completed tests if a process times out or crashes. It names the next test
when the module loaded and a test result is missing. Later modules still run.

`@ignoreInterpreter` and `@ignore` skip tests in the interpreter run.
This also applies to their uppercase aliases. `@ignoreCompiler` has no
effect on that run. Direct calls still execute the function. For a test with
`@expected{...}`, the reference records how the exception matched. The
Rust runner checks the actual Rascal exception value or, for a JVM exception
class, the corresponding native diagnostic. A normal return fails an
expected-exception test. [JVM test evaluator](https://github.com/usethesource/rascal/blob/01991b1c25ea380044ce082eac799ac8ab44cccc/src/org/rascalmpl/interpreter/TestEvaluator.java)

This is an opt-in native comparison. QuickCheck properties, the JVM JUnit
suite, and browser runs are outside this pilot.

## Before test tag support

The JVM loaded all 12 selected modules and passed all 848 eligible tests.
The native runtime loaded four of those modules.

| Native result | Cases |
| --- | ---: |
| Passed | 76 |
| Returned false | 3 |
| Blocked by module load | 769 |
| Skipped by the pilot | 222 |

At 15 million checkpoints, all eight blocked modules stop at one of
`@expected`, `@ignore`, `@ignoreInterpreter`, and `@ignoreCompiler`.
At five million checkpoints, four of those loads stop earlier at the work
limit. These results identify the first blocker for each module.

The three false results are `matchAnyway1`, `matchAnyway2`, and
`matchAnyway3` in
[CaseInsensitiveMatching.rsc](../../stdlib/lang/rascal/tests/concrete/CaseInsensitiveMatching.rsc).
Parsing succeeds and the comparisons fail when the concrete literal cases
differ. The controls with the same case pass.

## With test tag support

On the SDK 0.1.16 sources with this change, the JVM passed all 857 eligible
pilot cases. Native Rust loaded 11 of the 12 modules. It passed 827 cases,
including the `NoSuchKey` exception in `Maps.subscription2`. The interpreter
run skipped 213 cases.

| Other native outcomes | Cases |
| --- | ---: |
| Returned false | 12 |
| Reported a different error | 5 |
| Reported unsupported behavior | 12 |
| Reached a resource limit | 1 |

`Sets` still stops at `@ignoreAnnotations`. Its cases in this pilot need
generated arguments. The runner reports the remaining concrete matching,
traversal, and function differences by test name.

## Case-insensitive concrete matching

Native Rust passes all five tests in `CaseInsensitiveMatching` after the
matcher change. Concrete patterns match literal trees with the same
production. Concrete equality and matching at character-class positions
still compare the actual characters. Focused JVM and Rust checks agree on
these cases.

## Regex captures in string visits

The matcher skips whitespace immediately after the colon in a named regex
capture. The pinned JVM and Rust agree on three focused capture cases.
`Visit1` now passes 156 tests, up from 152. The four added passes are
`StringVisit73` through `StringVisit76`. Two tests return false, 12 report
unsupported supplementary Unicode visits, and four are skipped.

## Basic test group

The runner loaded all 38 basic modules in the pinned JVM. The first
comparison had 497 native passes out of 632 JVM passes. A focused rerun
added 23 passes after the runtime accepted more test tags. `Matching`
passes all 22 selected tests, `IO` passes one of six, and `Sets` loads.
All 38 `Sets` cases are skipped by the runner. The basic group has 499
property tests, 35 ignored tests, and one private test outside this
comparison. Four tests failed in the JVM probe.

The location extension fix adds three passes in `Locations`. It finds the
extension in the last path segment and preserves a trailing slash during
an update. Across the first basic run and the focused reruns, native Rust
passes 523 of the 632 JVM-passing cases.

`@expect` and `@ignoreAnnotations` are metadata in these reference tests.
`@tries`, `@maxDepth`, and `@maxWidth` configure property tests. The
runner skipped property tests until D48.

### Current workspace revision

The [workspace Basic baseline](reference-92135ec11c-basic.json)
records 623 JVM passes, 535 skips, and four reference failures across
38 modules. The first native run passed 527 of the 623 cases. It used
45 million checkpoints per module and per call, with a 35-second
timeout per module.

The command parser now requires the protocol separator in a location
literal, including when the protocol contains an interpolation.
Previously, it could treat the two bars of a disjunction as an empty
location literal after a list expression. This blocked the entire
`Strings1` module. The focused run now passes 20 of its 32 eligible
cases in native Rust and release Wasm. All 47 native passes in
`Locations` also pass in release Wasm. The remaining 12 `Strings1`
cases need the two `String::squeeze` signatures.
The combined native Basic result is 547 of 623.
[JVM location grammar](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/library/lang/rascal/syntax/Rascal.rsc#L299)

Both `String::squeeze` signatures now work for the upstream tests.
The focused run passes all 32 eligible `Strings1` cases in native Rust
and release Wasm. All 150 cases in the upstream `String` library group
also pass in the native rerun. The combined native Basic result is
559 of 623.
[JVM string binding](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/library/Prelude.java#L3102)

### Basic types and expressions on the current reference

All 52 Basic `Types` cases pass in native Rust on the `01991b1c25`
baseline. A label preserves the original type symbol and delegates
subtype checks to the enclosed type. Relation symbols decode as
collections of tuples. A function type with a `void` argument
resolves to `void`, including when the argument is a tuple that
contains a `void` field.
[Pinned function type evaluation](https://github.com/usethesource/rascal/blob/01991b1c25ea380044ce082eac799ac8ab44cccc/src/org/rascalmpl/semantics/dynamic/FunctionType.java#L38)

Location ordering follows JVM dispatch for `loc` and `value` operands.
Conditional assignment with `?=` sets an omitted constructor keyword
without evaluating its default. An explicit keyword value remains in place.
[Pinned field assignment](https://github.com/usethesource/rascal/blob/01991b1c25ea380044ce082eac799ac8ab44cccc/src/org/rascalmpl/semantics/dynamic/Assignable.java#L282)

All 72 Basic `Booleans` cases and all 72 eligible `Equality` cases pass
in native Rust. Boolean equivalence keeps an independent position in
each operand's match sequence. It restarts the right operand when
the left operand advances. A failed match supplies a Boolean result.
[Pinned equivalence evaluator](https://github.com/usethesource/rascal/blob/01991b1c25ea380044ce082eac799ac8ab44cccc/src/org/rascalmpl/interpreter/matching/EquivalenceResult.java)

Basic `IsDefined` passes 109 of 111 JVM-passing tests. The definedness
operator reports whether the caller supplied a function keyword.
It preserves that result through assignments and closure captures.
The two open cases require host location fields and directory access.
[Pinned keyword binding](https://github.com/usethesource/rascal/blob/01991b1c25ea380044ce082eac799ac8ab44cccc/src/org/rascalmpl/interpreter/result/AbstractFunction.java#L643)

`Functions` and `Generics` now pass the self-application and void
result cases. A function rejects a candidate whose inferred result is
`void` when the declared result type requires a value.
`Memoization` loads and both property tests pass. The expiration test
reports the local Java declaration when execution reaches it.
[Pinned return type check](https://github.com/usethesource/rascal/blob/01991b1c25ea380044ce082eac799ac8ab44cccc/src/org/rascalmpl/interpreter/result/NamedFunction.java#L168)

## Concrete syntax test group

The recorded reference loaded all 69 modules. The JVM probe passed 620
tests, skipped 101 ignored tests, and reported three errors in recovery
tests. The first isolated native run passed 236 tests. `Patterns1` timed
out. The report recovered 106 passes after the runner began recording each
test as it finished.

The runtime now uses explicit layout instead of inserting automatic layout
beside it. A generic function retains the nonterminal type of an ambiguous
tree. Field assignments also replace labeled children of parse trees.
Focused reruns pass all five `Layout` tests, 17 of 18 `SyntaxKeywordFields`
tests, and all 29 `Syntax2` tests.

`Patterns1` now finishes with 135 passes and one skip. Both nullable cycle
tests report unsupported behavior. Conversion detects such cycles and
returns a diagnostic instead of hanging.

A full rerun on SDK 0.1.16 with these changes passed 385 of the 620
JVM-passing tests. With a 35-second wall time limit per module, no module
timed out. The remaining cases include 168 blocked by module load, 47 that
reached the work budget, 14 unsupported operations, four errors, and two
false results.

A focused rerun added 33 passes. `Syntax7` passes all 26 tests with
case-insensitive grammar filters and empty productions between adjacent
alternative bars. The filters fold ASCII letters as the pinned JVM does.
Three other modules pass all seven tests after the parser accepts imports
interleaved with grammar declarations in the module header. Across the
full run and the focused rerun, native Rust passes 418 of 620 cases.
Node ran 67 selected tests against the release Wasm build, including the
33 new passes. [JVM grammar filters](https://github.com/usethesource/rascal/blob/01991b1c25ea380044ce082eac799ac8ab44cccc/src/org/rascalmpl/library/lang/rascal/grammar/ParserGenerator.rsc)

A later focused run added 33 passes. All 23 tests in `Regulars` and all
10 eligible tests in `Matching` pass. The parser uses the layout of the
declared list rule for a regular start symbol. Type reification keeps
`LAYOUTNAME`, as the JVM does. Variable declarations accept regular
types such as `A*` and `{A ","}+`. The total from the full run and the
focused runs is 451 of 620.

On the workspace pin `92135ec11c`, native Rust and release Wasm pass
`Issue1913` and all six tests in `Patterns4`. Syntax list holes can
capture part of a list and backtrack over its elements. They keep the
separators and layout inside the capture. An empty splice drops adjacent
separators during reconstruction, as in the JVM. An optional syntax
hole captures the optional tree. Enumeration yields zero or one element.
The native run also passed all 10 eligible `Matching` tests and
49 of 56 `Patterns2` tests before the library visibility fix. All 56
now pass. `ParseTree` exposes its supported `List` and `Type` functions
with bare names. The `ParseTree::` qualifier also exposes supported
functions from its imports, as in the JVM. A direct `List` import is
still required for the `List::` qualifier.
[JVM concrete list construction](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/semantics/dynamic/Tree.java)

### Current workspace revision

The [workspace concrete baseline](reference-92135ec11c-concrete.json)
records 620 JVM passes across 69 modules. The native run passed 446 cases
with 45 million checkpoints per module and a 35-second timeout.
Focused reruns add 16 passes from `Syntax8` and eight from `Patterns3`
and `Patterns5`. The combined native result is 470 of 620.

Parameters in regular syntax types have the `Tree` bound. Separated
list types compare the explicit separator when layout surrounds it.
A list that combines an ordinary `Tree` value with a specific syntax
value keeps `Tree` as its element type. All 24 new passes also run in
release Wasm.
The remaining module-load failures cover 68 recovery cases and 17
`Character` cases at that checkpoint. Another 47 cases reached the work limit in
`Syntax4` and `Syntax5`. With a module budget of 150 million
checkpoints, all 47 still hit the separate per-call budget while
processing the official Rascal grammar.
[JVM nonterminal types](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/types/NonTerminalType.java#L386)

The next full native run passed 532 of the 620 JVM-passing cases
with 45 million checkpoints per module and per call. All 47 `Syntax4`
and `Syntax5` cases pass with the higher call budget. The runtime
keeps its existing grammar setup and interruption behavior.

`Character` loads and passes 15 of 17 cases. Character-class types
preserve normalized ranges and match character trees. Labels in a
regular sequence expose the declared child types. String interpolation
of a reified type uses the represented type's name. Two character-class
tests still return false because the generic match does not use the
caller's dynamic type binding. Release Wasm matches the native outcomes
for all three modules.
[JVM character-class and regular-list types](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/types/NonTerminalType.java#L398)

Focused reruns bring the combined native result to 535 of 620.
Constructors use default clause precedence. All 23 `Regulars` cases
pass. Matching a bound parse tree compares its production and skips
layout and literal children. `PicoAssign6` and
`concreteReplaceInLayout` pass. The original cases and their expected
results are unchanged.
[JVM constructor dispatch](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/interpreter/result/ConstructorFunction.java#L52)
[JVM parse-tree matching](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/values/RascalValueFactory.java#L1513)

`FirstAmbiguity` and `Syntax6` now pass all three cases. The combined
native result is 537 of 620. `firstAmbiguity` returns the first ambiguous
subtree encountered during conversion. It returns the complete tree
when the input is unambiguous. Descendant patterns search ambiguity
alternatives and visit each distinct ambiguity once.
[JVM first ambiguity](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/values/RascalFunctionValueFactory.java#L534)
[JVM descendant traversal](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/values/iterators/DescendantReader.java#L99)

All 18 `SyntaxKeywordFields` tests now pass in native Rust and release
Wasm. The combined native result reached 538 of 620. Concrete quotations
map parser offsets to the source that contains the quotation. The mapping accounts for escapes and
typed holes. Inserting a tree through a hole preserves its location.
Two identical fragments at different source offsets compare unequal.
Concrete pattern matching still succeeds for these fragments. All 47
`Syntax4` and `Syntax5` cases also pass in the focused rerun.
[JVM fragment locations](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/semantics/dynamic/Import.java#L781)

All 17 `Character` cases now pass in native Rust and release Wasm. The
combined native result is 540 of 620. Function formals bind type
parameters from the argument values. A typed pattern in the body checks
those bindings. A closure retains the bindings from its defining call.
The reduced JVM comparisons cover wide static types, nested patterns,
repeated type parameters, and backtracking within a formal.
[JVM typed variable matching](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/interpreter/matching/TypedVariablePattern.java)

The four native bindings in `util::ParseErrorRecovery` now work on
constructed UPTR trees. They detect and collect error nodes, select
alternatives by skipped input length, and prune ambiguity at a specified
depth. Fourteen reduced observations match the JVM in release Wasm.
A focused run loads 20 of the 29 recovery modules and passes three of
68 JVM-passing cases. The combined native concrete result is 543 of 620.
The remaining recovery cases require parser options or error recovery.
Nine benchmark and helper modules still lack `countTreeNodes` and related
bindings. Equal-score alternatives follow the runtime's set iteration
order.
[JVM error tree utilities](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/library/util/ParseErrorRecovery.java)

Parser callables now retain their ambiguity and recovery options.
Recovery-enabled parsing accepts valid input. The focused run passes
14 of 68 cases in the recovery group, an increase of 11. All 14 pass
in release Wasm. The combined native concrete result is 554 of 620.
The remaining 54 recovery cases
still need the parser to recover from malformed input.
[JVM parser callable](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/values/RascalFunctionValueFactory.java#L437)

The shared parser now resumes failed continuations at token boundaries
when recovery is enabled. Recovered productions contain the parsed prefix
and a `skipped` child with the original input. The public tree keeps the
recovery offset and the skipped source range. A focused native run passes
41 of the 68 recovery cases, an increase of 27. All 41 also pass in
release Wasm. The combined native concrete result is 581 of 620.
Remaining differences include selection
of recovery alternatives and field access, indexing, matching, and visits
on error trees.
[JVM token recoverer](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/parser/uptr/recovery/ToTokenRecoverer.java)

Recovered trees now expose the labeled fields before the recovery point.
Field and index failures caused by recovery throw `ParseErrorRecovery`
with the original exception and the tree's source range.
`ErrorTreeSemanticsTests` passes 16 of 25 cases in native Rust and release
Wasm, an increase of 10. The combined native concrete result is 591 of
620. The combined recovery result is 51 of 68. In the remaining Pico
index test, an extra outer recovery alternative consumes the ambiguity
depth budget and prunes a statement alternative that the JVM retains.
[JVM recovered-tree field and index behavior](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/interpreter/result/ConcreteSyntaxResult.java)

For each failed node, recovery now visits equivalent nonterminal slots
once. It compares their grammar symbols and filters. This keeps both
inner assignment alternatives in the nested Pico case. Descendant
matching uses the JVM traversal order for ambiguity alternatives.
Each visit also saves and reuses the result of traversing the children
of an equal ambiguity node. Rules at the ambiguity node itself still
run at each occurrence.
[JVM recovery traversal](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/parser/uptr/recovery/ToTokenRecoverer.java#L411)
[JVM visit memoization](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/interpreter/TraversalEvaluator.java#L351)

The focused native run passes 60 of 68 recovery cases. All 60 also pass
in release Wasm. The combined native concrete result is 600 of 620.

`ParseTree::printSymbol` now formats grammar and type symbols with the
requested layout option. All 25 eligible `ErrorTreeSemanticsTests` pass
in native Rust and release Wasm. The combined totals are 61 of 68
recovery cases and 601 of 620 concrete syntax cases. The seven recovery
failures cover missing tokens, incorrect tokens, and multiple errors.
[JVM symbol formatting](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/values/parsetrees/SymbolAdapter.java#L258)

During recovery, the parser processes continuations and skip tokens
in input order. It can attempt recovery again when only skip tokens
remain pending. A failed first item in a repetition with an empty
match does not start recovery. The `MinimalMultiError` probe now matches
the JVM's two selected errors, including the production positions and
input offsets. A limit of one recovery attempt gives the single large
skip in both runtimes.
[JVM recovery scheduling](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/parser/gtd/SGTDBF.java#L1465)

Native Rust and release Wasm pass 64 of 68 recovery cases. The
combined native concrete result is 604 of 620. All Pico cases pass.

The recovery matcher now uses the longest parent production that
shares the current prefix and its restrictions. `rascalOperatorTypo`
passes because the skipped text includes the semicolon. In a separate
probe of the selected error, Rust labels the recovered production
`expression` and the JVM labels it `conditional`.
[JVM prefix sharing](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/parser/gtd/preprocessing/ExpectBuilder.java#L76)

Native Rust and release Wasm pass 65 of 68 recovery cases. The
combined native concrete result is 605 of 620 at that checkpoint.

A failed repetition element can now produce a recovery candidate at
the first slot of its enclosing sort. When looking for a token that
ends a recovery span, the matcher skips the interior of a repetition.
The selected errors for `rascalIfBodyEmpty` and
`rascalFunFunMissingCloseParen` match the JVM in a separate probe. That
probe checks skipped text, production labels, and input offsets.
[JVM recovery matchers](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/parser/uptr/recovery/ToTokenRecoverer.java#L208)

Native Rust and release Wasm pass 67 of 68 recovery cases. The
combined native concrete result is 607 of 620 at that checkpoint.

The parser now retains failed items by input offset until recovery
uses them. This makes the failed items available when normal parsing
reaches an earlier offset after a skip. A skip that ends at an offset
starts a new parse level and collects fresh failures there.
`rascalIfMissingSemi` now passes. A separate probe matches both selected
errors from the JVM, including labels, production positions, and input
offsets, in native Rust and release Wasm.

A full native concrete run passes 608 of 620 JVM-passing cases.
It uses 45 million checkpoints per module and per call, with a
35-second timeout per module. All 68 JVM-passing recovery cases
also pass in release Wasm. The full native run records these open cases:

| Requirement | Cases |
| --- | ---: |
| Store and restore parsers, including calls to `getRascalVersion` | 4 |
| Read a source fragment or write a temporary file | 4 |
| Convert cyclic parse trees | 2 |
| Call parse filters | 2 |

A focused rerun passes all 32 eligible `Locations` cases in native
Rust and release Wasm. `readFile` resolves bundled module locations
through the same source table as the module loader. The existing
source range logic returns the text of each concrete fragment.
These three passes bring the combined native total to 611 of 620.
The remaining file case requires the `tmp` scheme.

The converter now emits finite `cycle` nodes for recursive sorts and
nullable lists. Concrete descendant matching can reach the parsed
elements. Both cyclic grammar cases in `Patterns1` pass in native
Rust and release Wasm. The focused native run passes all 298 eligible
cases across `Patterns1` through `Patterns5`, `Regulars`, and recovery.
The combined native concrete result is 613 of 620.
Reduced probes match complete trees for a recursive sort and for
empty cyclic lists with and without separators. Some nonempty cyclic
lists still produce different nested ambiguity clusters.
[JVM list flattener](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/parser/gtd/result/out/ListContainerNodeFlattener.java#L153)

## Functionality test group

The runner loaded all 64 modules in the pinned JVM. The JVM passed 2,829
tests, skipped 67, and reported one error. Native Rust passed 1,896 tests
in the first run.

The command parser now accepts the JVM syntax for the expression operators
`<<` and `>>`. Direct execution reports `UnsupportedOperation`, which
corresponds to `NotYetImplemented` in the JVM. This lets `DataType` load
with both ignored test bodies in place. At 45 million module checkpoints,
`DataType` passes 732 tests and reports three unsupported collection
operations. The first run used 15 million checkpoints per module. Across
the first run and the focused rerun, native Rust passes 2,628 of the 2,829
JVM-passing cases.

A full native rerun at 45 million module checkpoints passed 2,768 of the
2,829 JVM-passing cases. All 735 eligible `DataType` cases pass. Tuple
addition keeps labels when both tuples have distinct field names. Set
insertion works from either side. Collection products keep the members
of relation operands as nested tuples.

All 66 eligible `Statement` tests pass. `return` evaluates its statement
operand and propagates any transfer of control from that operand.
`TryCatch` passes 28 of 29 tests. The `Map::getOneFrom` binding returns a
key and throws `EmptyMap()` for an empty map. The remaining test requires
an arbitrary host `file:` URL.

All 32 eligible `Reification` cases and all 11
`KeywordParameterImport2/Tests` cases pass. The parser accepts bag type
syntax for ignored tests and a location-valued contributor tag in a
module header. Bag evaluation reports unsupported behavior.

A focused rerun passes all 16 tests in `ParsingRegulars` and all 25 eligible
tests in `Range`. These results add 33 passes to the last full run, for
2,801 of 2,829. Ranges use the declared operand types to determine the
list type. The values in a stepped range follow numeric promotion as the
range advances. The JVM reports `ClassCastException` for `[1..3r1]`.
[Rascal range evaluation](https://github.com/usethesource/rascal/blob/01991b1c25ea380044ce082eac799ac8ab44cccc/src/org/rascalmpl/interpreter/result/IntegerResult.java)

### Visit1 on the current reference

The parser now excludes direct declarations after `return`, `insert`,
and `append`, as the pinned grammar does. In `Visit1`, this resolves
`insert N + D;` as addition. Before this change, the second parse read
`N+` as a syntax type and `D` as the declared variable.

The parser fix brought `Visit1` to 156 of 170 JVM-passing tests in
native Rust and release Wasm. Matching the JVM iteration order for
32-bit integer map keys brings the native result to 158 of 170.
The 12 open cases require supplementary Unicode in string visits.
[Pinned statement grammar](https://github.com/usethesource/rascal/blob/01991b1c25ea380044ce082eac799ac8ab44cccc/src/org/rascalmpl/library/lang/rascal/syntax/Rascal.rsc#L634)

## Import, extension, and module loading groups

The [module baseline](reference-92135ec11c-modules.json) records the
workspace pin `92135ec11c`. It includes helper modules and stores a hash
for every source file. Run the comparison from the repository root.

```sh
python3 experiments/upstream-tests/run.py \
  --baseline experiments/upstream-tests/reference-92135ec11c-modules.json \
  --module-budget 45000000 --module-timeout 35
```

| Group | JVM passes | Native passes |
| --- | ---: | ---: |
| `imports` | 42 | 42 |
| `extend_function1`, `extends1` through `extends5` | 216 | 216 |
| `loading` | 6 | 0 |

All five `Imports9` cases pass. Named functions collect clauses from
enclosing scopes and module imports. A local callable variable still
shadows imported named functions. All eight `CyclicImports1` cases pass
in native Rust and release Wasm. The loader makes local aliases available
to a cyclic dependency before evaluating module bodies. It defers type
aliases that require the module's own imports. Constructor calls select
among imported signatures with disjoint argument types. The imported
dispatch probe matches 30 JVM observations in release Wasm.
Six loading tests require the nested evaluator from `util::Eval`.
The table excludes six skipped cases and one JVM error.
[JVM module loading](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/semantics/dynamic/Import.java)

## Standard library test group

The [library baseline](reference-92135ec11c-library.json) records 31
modules, 1,294 JVM passes, 138 skipped tests, and 12 JVM errors. The
first native run passed 734 of the JVM-passing tests.

The first run could not load `library/Node` because declarations such as
`xf(int,int)` assigned the same empty label to both fields. The runtime
now assigns `arg0`, `arg1`, and subsequent labels as the JVM does. If
positional labels repeat, field access selects the last field with that
label. A first focused rerun passed 40 of the module's 80 tests.

All 80 now pass in native Rust and release Wasm. `makeNode` supports
variadic children and explicit keyword parameters. The annotation
functions use the same keyword storage as the current Node API.
`unsetRec` keeps the argument type and uses the existing visit depth
limit. `readTextValueFile` reads from the existing resource backend.
Parse errors identify the file and offset.
[JVM constructor labels](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/interpreter/TypeDeclarationEvaluator.java)


To repeat the Node comparison:

```sh
python3 experiments/upstream-tests/run.py \
  --baseline experiments/upstream-tests/reference-92135ec11c-library.json \
  --module library/Node --module-budget 45000000 --module-timeout 35
```

The runtime loads `ListRelation.rsc` and `Relation.rsc` from the bundled
source. Their Java declarations for `index` use the same Rust grouping
operation. All 146 `ListRelation` tests and all 53 `Relation` tests pass
in native Rust and release Wasm. These cases also check list subtraction
by a single tuple. A tuple of the same arity removes one occurrence and
preserves the declared list type.

Functions whose typed parameters cannot accept the same arguments
can share an import bucket. The resolver still reports an error for
overlapping clauses when it cannot determine the import order.
[JVM relation indexing and grouping](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/library/Prelude.java#L2921)

All 112 `util::Math` tests pass in native Rust and release Wasm. The
first library run passed 19. The Math implementation keeps the pinned
decimal scale and rounding rules for powers, roots, logarithms, and
trigonometry. Focused JVM comparisons also check exact decimal output
and exception payloads. The implementation uses the default precision.
The unseeded random functions use the existing host entropy source.
Session-wide precision changes and seeded random sequences remain open.
[JVM Math bindings](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/library/util/Math.java)

All 52 eligible `ValueIO` tests pass in native Rust and release Wasm.
The first library run passed 16. The remaining 21 tests are skipped in
the JVM baseline. Text value writes use UTF-8 and the session's memory
file system. File length counts bytes. Binary reads restore the type
parameter of reified values from their stored symbol.
[JVM ValueIO](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/library/ValueIO.rsc)
[JVM reified value construction](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/values/RascalValueFactory.java#L377)

All 150 `String` tests pass in native Rust and release Wasm. The first
library run passed 114. The new cases cover `deescape`, `toReal`,
`toUpperCase`, Base32, Base64, and catchable errors from string
operations. The native regression checks also compare the offending index
and integer text in exception payloads. The encoding functions support
UTF-8, US-ASCII, ISO-8859-1, and UTF-16 in both byte orders.
[JVM String bindings](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/library/Prelude.java#L3308)
[JVM deescape source](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/library/String.rsc#L99)

All 352 eligible `List`, `Map`, and `Set` tests pass in native Rust and
release Wasm. The first run passed 283. The JVM baseline skips 62 cases.
The new cases cover permutations, random removal, relation conversions,
map field labels, text formatting, and catchable collection errors.
When a sort comparator accepts an element as less than itself, the
exception carries the comparator and a fixed message. The JVM includes
its Java wrapper identity in that message.
[JVM collection bindings](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/library/Prelude.java#L1556)
[JVM map field access](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/interpreter/result/MapResult.java#L106)

Map lookup and definedness now compare key types by subtyping in either
direction. `GraphTests` passes 72 of 76 eligible checks in native Rust
and release Wasm. Four checks require an exact vertex order. A separate
Wasm check confirmed that each alternate order contains every vertex
once, keeps each strongly connected component together, and respects
edges between components. The upstream assertions still report four
false results.

The current native run passes all 84 eligible `GraphTests` cases.
Set and map enumeration for 32-bit integers follows the order of the
pinned Capsule trie. It visits each node's entries before its children.

All 18 `HiFiTreeDiffTests` cases and all three `FormatterTests` cases
pass in native Rust. A syntax type can intersect `Tree` in a function
signature. The runtime also implements `String::indent` and preserves
CR, LF, and CRLF line boundaries.
[JVM map key checks](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/interpreter/result/MapResult.java#L66)
