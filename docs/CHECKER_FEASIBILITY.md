# Rascal checker feasibility

Updated 2026-11-28. The initial study was completed on 2026-11-19.
The [official Module-tree milestone](CHECKER_MILESTONE.md) is complete for its fixed corpus.
Selected bootstrap concrete construction and matching now pass reduced JVM comparisons. Further checker cases remain the coverage direction.

## Current result

See [How Rascal checks a module](CHECKER_PIPELINE.md) for the pipeline and the
phase-by-phase JVM, native Rust, and Wasm timings.

The pinned JVM imports the checker and checks small modules.
The unchanged `lang::rascalcore::check::Checker` module initializes in native Rust and Wasm under Node.
The test workspace contains 80 original source modules. The Checker import graph reaches 78 of them.
The initialization command returns `true` in both runtimes.
The small-module solver milestone passes in native Rust and Wasm under
Node with the production limit of eight active try statements.
BetterRascal uses the solver component from D34. D37 adds explicit type model
files. The full `check` driver remains outside the browser integration.
[Initialization record](../experiments/checker-feasibility/checker-initialization.json)
[Solver milestone](DECISIONS.md#d34-first-small-module-checker-milestone)

An unresolved name also uses TypePal's name-suggestion code. It sorts a set
of tuples, then reads the `word` field of the sorted list. Native `sort` now
uses the comparator signature to bind the result element type. This preserves
tuple field names for the empty and nonempty inputs in the JVM comparison.
[Native regression test](../tests/stdlib_extras.rs)

## JVM type model file probe

The Vallang 1.1.1 reader opened `List`, `Map`, `Set`, and `IO` models
from `org.rascalmpl:rascal:0.43.0-RC21`. All four store TypePal format
`2.0.0` and Rascal model version `3.0.0`. These versions match the pinned
checker. The `List` model contains 372 definitions and 2,781 type facts.

The files use the `RV` version 1 header and Zstandard compression. A Rust
decompression probe opened all four on native Rust and Wasm under Node.
The pinned JVM also read all four with the uncompressed header and returned
the same values. Their wire payloads use constructors, keyword parameters,
dates, source locations, collections, and references to earlier values,
types, and strings. Decompression alone does not implement model loading.

`ValueIO` reads all 181 models in the checker SDK under Wasm. Reading
`List.tpl` as `TModel` returns the same name, versions, definition count,
and fact count as the JVM. Native Rust and Wasm wrote a prepared `Answer.tpl`
through the adapter's `modelOutput` option. The JVM component and the full
JVM driver loaded the native file, accepted `increment(41)`, and rejected
`increment("wrong")`. Neither check received `Answer.rsc`.

In Chromium, BetterRascal requests `Map.tpl` after a save with `import Map;`.
The checker uses the model to check `domain(input)`. Files without imports
request no library models. Selected `List` checks still reach the evaluator's
imported function dispatch limit after the model has loaded.

## Initialization measurements

In three fresh JVM processes, the median Checker import time is 8.6 seconds.
The median JVM peak resident memory is 1.06 GiB with a 2 GiB heap limit.
The first Rust and Wasm runs take 35.4 and 37.8 seconds. Their peak resident
memory figures are 1.21 GiB and 0.87 GiB. Wasm linear memory is a separate
measure. Node contributes to the Wasm process's resident memory.
The JVM uses its own parser and standard-library loading path. All three
probes measure Checker initialization followed by a command that returns
`true`. [Startup comparison](../experiments/checker-feasibility/checker-startup-performance.json)

Samply places 89% of native startup samples inside the parser.
Header discovery accounts for 19% of all samples. The header query now
stops after the module name and its layout. It uses the same parser.
In a paired native run, initialization fell from 36.0 to 29.8 seconds.
Peak resident memory stayed near 1.21 GiB. The new Wasm run takes
25.0 seconds under Node and uses 831 MiB of linear memory at the end.
All runs return the same initialization result.
[Profile and measurements](../experiments/checker-feasibility/checker-startup-performance.json)

The parser now keeps waiting continuations in agenda order. The agenda
already prevents duplicates. Two native runs per version averaged 30.8
seconds before this change and 27.6 seconds after it. Peak resident memory
fell by about 35 MiB. The new Wasm run initializes in 23.2 seconds under Node.
All runs return the same result and use the same number of interruption polls.
The Wasm ambiguity and official module checks pass.
[Continuation measurements](../experiments/checker-feasibility/checker-startup-performance.json)

A follow-up experiment moved the waiting list out of the call during reduction
to avoid copying it. The first pair took 27.90 seconds with the existing copy
and 28.08 seconds with the move. Other builds and probes overlapped the later
timings. Peak memory stayed near 1.17 GiB. The runtime keeps the existing copy.
[Waiting-list experiment](../experiments/checker-feasibility/checker-startup-performance.json)

The new Samply run contains 5,673 samples. Parsing accounts for 87% of them.
Full module parsing accounts for 66%. Module header discovery now accounts
for less than 1%. Hash-table insertion, allocation, and deallocation are
the largest named operations at the top of the sampled stacks.
[Current profile counts](../experiments/checker-feasibility/checker-startup-performance.json)

Each parser item now gets its call head from the production it already
identifies. In two paired native release runs, mean startup fell from 28.2
to 24.9 seconds. Mean peak resident memory fell by 129 MiB. All four runs
returned `true` after the same number of interruption checks.
[Compact parser item measurements](../experiments/checker-feasibility/checker-startup-performance.json)

The first Rust call to `check` reaches the default for `rascalTplVersion`.
It rejects the competing imported copies of `getCurrentRascalTplVersion`.
The pinned JVM sees four copies of the same declaration. It tries the
`ADTandGrammar` copy first.
Passing the version explicitly moves the same candidate-order diagnostic
to `asubtype` at line 665. Both lookups run before the checker opens the test source.
The JVM accepts the small integer-function case and reports a wrong return
type at offset 30 with length 6 in the invalid case.
[Execution probe and reference result](../experiments/checker-feasibility/checker-execution-frontier.json)

Support for the [known import order](IMPORTED_DISPATCH.md) lets the Rust probe
pass both lookups. It now calls `check` and reaches `compilerConfig.typepalPathConfig`
in Checker.rsc at line 588. The field comes from a separate datatype extension.
The reduced JVM case reads both explicit and default values for such a field.
It also accepts an update to the field. The Rust baseline rejects all five
reads and updates in the reduced case.
[Distributed field comparisons](../experiments/checker-feasibility/checker-distributed-field.json)

The runtime now reads explicit values with the visible datatype's keyword
field type. It also supports updates and checks their types. Reading a default
from a separate extension still needs support for the declaring environment.
The unchanged checker passes the read and update of `typepalPathConfig`.
It then calls `isEmpty(mlocs)`. The runtime now includes the visible standard
collection and string overloads alongside the source overloads. The checker
passes that call and reaches `IO::exists` in Checker.rsc at line 79 in native
Rust and Wasm.
[Execution probe](../experiments/checker-feasibility/checker-execution-frontier.json)

The same JVM checker accepts the valid module under `memory://checker-study/`.
For the invalid module, it reports the return type error at offset 30 with length 6.
This run uses the unmodified file-based checker and no external library files.
[Memory-backed reference cases](../experiments/checker-feasibility/checker-memory-jvm.json)

The user approved a session-local memory filesystem for the first end-to-end
checker test. The runtime now supports the text reads, text writes, directory
creation, file and directory predicates, and modification times in the memory
IO reference cases. Reset clears the files.
[D31](DECISIONS.md#d31-session-local-memory-filesystem-for-checker-tests)

The JVM checker writes a `.tpl` file for each small module. A second check of
the unchanged valid source leaves its `.tpl` modification time unchanged.
[Memory-backed reference cases](../experiments/checker-feasibility/checker-memory-jvm.json)

The memory-backed run passes the first `IO::exists` call. Imported
constructors now participate in overload selection with source functions.
A missing resolver raises the catchable `IO` exception used by the checker.
The generated Wasm copy passes the timing call with the approved elapsed clock.
Native uses the original checker. Both targets then reach TypePal collection
updates and the checker patterns that contain lexical and parameterized list holes.
[Execution probe](../experiments/checker-feasibility/checker-execution-frontier.json)
[D32](DECISIONS.md#d32-browser-checker-timing)

The checker next reads the default for `DefInfo.vis`. The runtime now evaluates
datatype defaults in their module scopes. Native tests match the JVM for private
helpers, dependencies on earlier keyword values, and extension copies.
[D33](DECISIONS.md#d33-module-scoped-datatype-keyword-defaults)
[Default comparisons](../experiments/checker-feasibility/checker-distributed-field.json)

The checker hashes declarations and initializes the TypePal solver. Native Rust
and the browser timing copy in Wasm now reach the same failure in
`ConfigurableScopeGraph.rsc` at line 566. The runtime cannot compare the
overloaded functions that are inside the solver values. The JVM distinguishes
direct function equality, tuple equality, and the identity used for hashed
collection keys. A representation change for shared overload identity is
pending user confirmation.
[Execution and JVM equality checks](../experiments/checker-feasibility/checker-execution-frontier.json)

The scope graph now passes its comparison of the same solver value. The
runtime checks the identity of shared value payloads before it compares their
contents. The focused JVM cases also confirm that a memoized call can reuse
the same argument when it contains an overloaded callback.
[Shared value checks](../experiments/reference/collection-expression-results.json)

The next two import-dispatch checks now pass. The runtime can skip a clause
when the argument has a different constructor. It can also use an
unconditional Boolean default when all competing defaults return the same
value for the same parameter types.

The original native checker now reaches the limit of eight active try
statements in TypePal's solver. An isolated trial with a limit of 16 reaches
`Node::setKeywordParameters` in native Rust and Wasm. The native trial records
nine active try statements at 15 function calls. A separate stress program
passes with 16 active try statements and 95 function calls in both targets.
The 17th try returns a resource diagnostic. At that milestone, the
production try limit was eight. The user later approved 16 for the
wrong-argument checker case.
[Decision D39](DECISIONS.md#d39-active-try-limit-for-the-checker)
[Solver probes and try limit trial](../experiments/checker-feasibility/checker-execution-frontier.json)

The isolated build now gets past the solver on native Rust and Wasm.
`Node::setKeywordParameters` replaces explicit keyword parameters. The
checker can call `Map::range` beside constructors that have the same name.
Concrete-only `visit` follows the tree children that the JVM visits. This
avoids the depth limit on the checker's post-processing pass. The runtime
also ignores competing defaults for keyword values that the caller supplies.
The driver now calls `Relation::range` alongside `Map::range` and the
constructors. The grammar pass can match untyped `start(t)` against
`AType` when the module also imports `Symbol::start`. Native Rust and Wasm
then reach the default-layout production call in `ADTandGrammar.rsc`.
[Checker probe results](../experiments/checker-feasibility/checker-execution-frontier.json)

The component probe passes both small-module cases in native Rust and Wasm
with the production try limit. It calls `rascalTModelComponent` with official
parse trees and memory-backed source files. Both targets return an empty
error list for the valid module. Both report the JVM's return-type error on
line 2, columns 8–14, at offset 30 with length 6. An isolated full driver
probe passes grammar generation and stops when it tries to save a `.tpl`
file.
[Component inputs and results](../experiments/checker-feasibility/checker-component-probe.json)
[Full driver probe results](../experiments/checker-feasibility/checker-execution-frontier.json)

One timed run per target measures both modules together after checker
initialization. Each pair includes parsing and solving. The second pair
reuses the same session.

| Target | First pair | Second pair |
| --- | ---: | ---: |
| Native Rust | 1.96 s | 342 ms |
| Wasm under Node | 2.92 s | 370 ms |
| Pinned JVM | 10.56 s | 203 ms |

[Timing inputs and results](../experiments/checker-feasibility/checker-component-probe.json)

The native Samply profile covers 24 repeated pairs after a warm pair.
Of 1,388 samples from the repeat window, 544 include scope or import lookup,
177 include concrete matching, and 70 include parser or grammar code.
The counts include callers and can overlap. Scope and import lookup is the
largest of these three measured costs for the repeated check.
[Warm solver profile](../experiments/checker-feasibility/checker-startup-performance.json)

In a focused native benchmark, 100 visits of the same expression took
259–273 ms before the traversal change and 4.6 ms after it. The loop starts
after parsing and one warm visit. This measures the concrete traversal loop.
[Benchmark inputs and measurements](../experiments/checker-feasibility/checker-startup-performance.json)

A diagnostic module also calls the original `rascalTModelComponent` with a
pre-parsed module. The standard `delete` overloads now work alongside source
functions with the same name. Native Rust passes the map deletion and reaches
`IO::exists` in ModuleLocations.rsc at line 66. Wasm reaches the component's
earlier call to `Benchmark::cpuTime`. The browser clock interface supplies
elapsed time. The checker asks for per-thread CPU time at this point.
With real memory files, the JVM component returns the expected results for
both modules. With trees alone, it reports that the file location is incompatible.
[Component probe](../experiments/checker-feasibility/checker-component-probe.json)
Checker and TypePal remain useful language-coverage targets because they contain substantial Rascal source.
The remaining work includes source declarations, official syntax trees, concrete patterns, types, and host services.

The reference is Rascal revision `92135ec11c531a9d92697ba4ea158f16a496d119` with TypePal `0.17.3`.
The current Java LSP source is an integration reference. It is not the execution oracle.
No checker adapter or BetterRascal diagnostic service is implemented.

## Implementation after the refresh

The [Module-tree work](../experiments/official-module-trees/README.md) now implements escaped production labels,
complemented follow conditions, grouped alternatives, and bootstrap module metadata.
Its official public-tree JVM corpus is recorded.
At the Module-tree checkpoint, original Checker preparation stopped at `util::Benchmark::heapDump`, at Benchmark.rsc line 28.
The unchanged official grammar now passes source preparation and initialization.
Its public `#Module` type reifies. All 14 official tree/error observations match in native Rust and Wasm.
Chromium and Firefox each pass the 30-observation Module suite.
See [the completion report](../experiments/official-module-trees/module-completion.md).
String precede operands pass reduced native, JVM, and Wasm checks.
Unambiguous line-start conditions use the existing source index.
Positive and negative prefix class conditions use the existing parser restrictions.
Unescaped `left` and `right` production labels pass focused native and JVM checks.
Parameterized grammar definitions and uses pass reduced native and Wasm checks.
Production-label exclusions after lookahead are implemented.
Nested associativity groups are implemented. One rejected-chain error range still differs from the JVM.
The follow-on [bootstrap concrete increment](../experiments/official-module-trees/bootstrap-concrete-report.md) passes 23 reduced JVM comparisons.
It covers scalar/list holes, concrete function parameters, fixed-versus-local grammar selection, and captured input regions.
Twenty-two focused native tests and 151 selected Wasm checks pass.
The original checker closure was not rerun for the bootstrap concrete increment.
The subsequent [Benchmark increment](../experiments/benchmark-library/README.md) reran bounded preparation.
It removes the Benchmark gate and recorded `util::Monitor::jobStart` as the next blocker.
The subsequent [Monitor increment](../experiments/monitor-library/README.md) implements the headless reference behavior.
Its bounded preparation probe stopped at `util::Reflective::getLineSeparator`, at Reflective.rsc line 30.
The subsequent [Reflective increment](../experiments/reflective-library/README.md) implements selected native operations and fixes qualified syntax types.
The Reflective checkpoint stopped at the configured `@memo` tag in ModuleLocations.rsc at line 105.
The subsequent [memo increment](../experiments/memo/README.md) implements configured memoization with collector integration.
The memo checkpoint stopped at the datetime type in CheckerCommon.rsc at line 99.
The subsequent [datetime increment](../experiments/datetime/README.md) implements the primitive and selected values.
After a budget-limited probe, a higher-bound preparation probe reaches inline typed parsing at CheckerCommon.rsc line 272.
This result does not establish DateTime library support or checker initialization.
The subsequent [inline parsing increment](../experiments/inline-parsing/README.md) implements selected `[Type] expression` forms.
Its bounded preparation probe stops at the multiple-index relation lookup in CheckerCommon.rsc at line 356.
Nineteen JVM observations match native Rust and Wasm. Ambiguous input remains explicitly unsupported.
The subsequent [relation selection increment](../experiments/relation-selection/README.md) implements multiple indices and corrects a comment boundary ambiguity.
CheckerCommon now passes source preparation. The next diagnostic is in RascalConfig.rsc at line 521, column 63.
It requires a separated repetition type inside a concrete pattern hole.
Thirty-five reduced JVM observations match native Rust and Wasm. Checker initialization remains unverified.
The subsequent [separated hole increment](../experiments/separated-holes/README.md) implements selected separated list holes and the required parameterized scalar hole.
Nineteen reduced JVM observations match native Rust. Sixteen focused native tests pass.
The unchanged workspace reaches an Ambiguity diagnostic for RascalConfig after the previous line-521 syntax gate.
The initial 2 GiB process aborted on allocation. A bounded 3 GiB process returned the diagnostic.
No checker initializer ran. Wasm and browser checks were deferred for this increment.
The [source comment correction](../experiments/checker-comments/README.md) resolves the RascalConfig ambiguities.
The bounded workspace probe now reaches CollectStatement before interruption.
A second run reaches the 3 GiB address limit before it can report a further source diagnostic.
The follow-up whitespace rule lets CollectStatement finish at about 998 MiB of peak resident memory.
The full workspace now stops at the missing `Location::relativize` binding.
The [Location increment](../experiments/location-library/README.md) supplies that binding and the portable operations in the original module.
The full workspace now stops at a comma-separated while guard in Layout.rsc at line 54.
The [while guard increment](../experiments/while-guards/README.md) passes that syntax gate.
Preparation now stops at the missing `lang::manifest::IO::readManifest` binding.
The TypePal collector can construct its synthetic tree with `appl(...)[src=...]`.
See the [Tree constructor checks](../experiments/tree-construction/README.md).
The [manifest increment](../experiments/manifest-io/README.md) supplies that binding.
The next load probe stops at the unregistered `util::SemVer::satisfiesVersion` declaration.
TypePal uses the same module's `equalVersion` operation in its version check.
The [SemVer increment](../experiments/semver/README.md) supplies the portable version operations.
The next load probe stops at a local documentation tag in TypePal Solver.rsc at line 685.
The [local tag increment](../experiments/local-tags/README.md) passes Solver.rsc.
The original workspace now stops at the unregistered `util::IDEServices::browse` declaration.
The [headless IDE bindings](../experiments/ide-services/README.md) pass that declaration.
The loader then passes TypePal ConfigurableScopeGraph.rsc with explicit local function visibility.
It now stops at the unregistered `DateTime::now` declaration.
The [DateTime increment](../experiments/datetime-library/README.md) passes that module.
The unchanged workspace reaches the missing `lang::rascalcore::check::AType::eq` binding.
The probe takes 17 seconds and uses about 1.21 GiB of peak resident memory.
The [structural equality increment](../experiments/atype-equality/README.md) binds `AType::eq`.
The next probe stops at the `Range* ranges` typed pattern in Characters.rsc at line 364.
The [typed syntax pattern increment](../experiments/repeated-syntax-types/README.md)
passes Characters.rsc and the separated repetition types in Symbols.rsc.
The unchanged workspace now stops at the `rat r` pattern in muRascal/AST.rsc at line 1865.
The load probe takes 28 seconds and uses about 1.21 GiB of peak resident memory.
The [Wasm load probe](../experiments/repeated-syntax-types/checker-wasm-load.json) reaches
the same diagnostic in 22.4 seconds under Node. Linear memory is 953 MiB at that point.

A separate preparation probe replaces the one `rat r` pattern with `value r`
in a temporary copy. This finds work beyond the current syntax gate.
It reaches the Java-backed HTML I/O declarations imported by the dependency viewer.
The fixed registry now accepts the four original declarations. Calls report
`UnsupportedOperation`. Focused native tests verify the unchanged HTML I/O import
and all four diagnostics. The temporary copy is used only for preparation.
Preparation of that copy now succeeds with all 80 modules and no missing imports.

A second temporary copy omits the same rational declaration and runs the load
probe. Initialization reaches `TextEdits.rsc` at line 37. It rejects the
two-argument `changed` constructor, which adds an arity to the existing
`FileSystemChange` datatype. [The reference cases](../experiments/textedit-constructors/README.md)
verify both constructor arities and the helper function on the pinned JVM.
The runtime now passes those constructor declarations in the temporary load.
The next initialization error is `extend Content;` in `util::IDEServices` at line 5.
See the [follow-up load](../experiments/textedit-constructors/checker-load-after.json).
The runtime now supports extension of the available `Content` and `ParseTree` declarations.
The temporary load passes both extensions and stops at the same-arity `defType`
constructors in TypePal's `Collector.rsc` at line 61.
See the [load record](../experiments/parsetree-extension/checker-load-reduced.json).
The [constructor overload support](../experiments/constructor-overloads/README.md)
passes the `defType` declarations and the source constructors that share names
with ParseTree constructors. The next initialization diagnostic is for
`baseSyntaxRoles - nonterminalId()` in `BasicRascalConfig.rsc` at line 99.
The [set subtraction increment](../experiments/set-element-subtraction/README.md)
passes that initializer. The temporary load now stops at `KeywordArguments`
in `ComputeType.rsc` at line 374.
The quotation resolver now also supplies the function's parameter type.
The [diagnostic load](../experiments/separated-holes/checker-load-parameterized-formal.json)
passes ComputeType.rsc and stops at a constructor name collision in
`CheckerCommon.rsc` at line 71.
The [constructor lookup increment](../experiments/constructor-variable-names/README.md)
passes the name collision. The diagnostic load reaches `#TModel` at line 435.
It stops when the reifier rejects an incomplete datatype definition.
The [extended reification increment](../experiments/extended-reification/README.md)
includes keyword declarations from datatype extensions and all constructor overloads.
The temporary load now passes `#TModel` and stops at a repeated keyword name
in `vis::Graphs` at line 844.
The runtime now accepts a keyword name shared by a datatype and its constructor.
The [native diagnostic copy](../experiments/extended-reification/checker-init-reduced.json)
completes checker initialization in 37.6 seconds and returns `true` from a command.
The [same copy in Wasm under Node](../experiments/extended-reification/checker-init-reduced-wasm.json)
initializes in 31.4 seconds with 721 MiB of linear memory at the end of the probe.
Both probes load all 80 modules with one rational declaration omitted.
Before support for the `rat` type, the unchanged workspace stopped at the `rat r` pattern in muRascal/AST.rsc
at line 1865 in [native Rust](../experiments/extended-reification/checker-load-original-native.json)
and [Wasm](../experiments/extended-reification/checker-load-original-wasm.json).
The [rational type increment](../experiments/rational/README.md) passes that declaration through
the existing type system. The original workspace initializes in 35.4 seconds in native Rust
and 37.8 seconds in Wasm under Node. Native peak resident memory is about 1.21 GiB.
Wasm linear memory at the end of the probe is about 837 MiB.
The rational constructor pattern can be declared. Rational values and arithmetic still need support.
The tables below retain the initial refresh observations. They are not a rerun of the complete source inventory.

## Refreshed evidence

The 2026-11-22 probes used runtime commit `735ee043a25234a06ecdc3afe028a6ff0a09df12`.
No interpreter implementation changed during this refresh.
See [coverage-refresh.json](../experiments/checker-feasibility/coverage-refresh.json) for commands and artifact hashes.

The static closure remains 80 source modules and 1,206,863 source characters.
It contains 43 compiler modules, 16 TypePal modules, and 21 standard-library modules.
Another 16 imported module names use the native module registry. No static source dependency is missing.
This inventory does not establish native service coverage or dynamic dependency coverage.

Each source was submitted alone to production non-executing workspace preparation.
The initial bounds were 15 million interruption polls, 15 seconds, and 2 GiB address space per process.
Four budget-limited cases were rerun with 60 million polls and 30 seconds.
All four reached explicit preparation diagnostics.

| Combined individual-source result | Initial study | Current refresh |
| --- | ---: | ---: |
| Own syntax conversion accepted | 27 | 31 |
| Own preparation blocked | 53 | 49 |
| Unresolved after the higher-budget pass | 0 | 0 |

The initial current scan contains 31 syntax acceptances, 45 own-source blockers, and four budget limits.
The combined table includes the higher-budget results.
The new own-syntax acceptances are Message, the compiler Keywords module, util::PathConfig, and util::UUID.
A missing dependency after syntax conversion counts only as own-syntax acceptance.
It does not establish module loading, function execution, or successful type checking.

All three unchanged load controls still pass: Graph, the HTML AST module, and Memo.
The pinned JVM passes all 12 checker harness cases and all eight reduced feature cases.
The native reduced features now pass seven of eight cases. Multi-column relation selection remains unsupported.
A preparation-only `test` function specimen now passes too. This does not establish a Rascal test runner.

## Complete-group frontiers at the initial refresh

The Checker and Summary groups were each submitted in prepare and load modes.
The bounds were 100 million polls, 30 seconds, and 2 GiB address space per process.
Both modes reach the same first blocker for each group:

| Group | Diagnostic | Original source location |
| --- | --- | --- |
| Checker | `UnsupportedOperation`: `bootstrapParser` is outside the supported inert-tag subset. | Checker.rsc, line 27, offset 1338, length 17 |
| Summary | `UnsupportedSyntax` at the local helper with `@memo`. | Summary.rsc, line 75, column 85, offset 2777, length 1 |

Chained assignment is implemented and no longer blocks Checker at line 195.
A diagnostic-only Summary copy replaces its one local `@memo` token with spaces.
That copy now reaches its original `@bootstrapParser` tag. It no longer stops at the later `test` declaration.
This copy is a preparation reduction. The unchanged Summary source remains blocked.
No checker analysis ran in Rust or Wasm.

## Remaining measured language gates

| Gate | Evidence | Consequence |
| --- | --- | --- |
| Module and declaration annotations | Checker and reduced Summary reach `bootstrapParser`; the original Summary fails at its local `@memo`. Other audited sources use `deprecated`. | Establish and implement their reference semantics before loading these sources unchanged. |
| Multi-column relation selection | The reduced ternary-relation case fails natively. The higher-budget TypePal Collector probe stops at line 881, column 57. | Scope graph operations remain blocked. |
| Rat and datetime types | Both reduced declarations fail. The muRascal AST probe stops at its rat parameter, line 1865. | Required source types remain unsupported. |
| Escaped grammar labels | The rules-only official grammar specimen fails at `\real`. A reduced escaped label fails while an ordinary label works. | The official grammar is not ready for the Module-tree milestone. |
| Regular-symbol antiquotations | ComputeType stops at its separated-list Pattern antiquotation, line 1021, column 53. | Checker concrete patterns need broader coverage than the gallery cases establish. |
| Native and resource services | The dependency audit includes timing, IDE services, timestamps, and value persistence. Selected source-native bindings do not cover every declaration. | Import closure alone cannot establish complete driver support. |

These are observed first failures and reduced probes. They are not an exhaustive list of later blockers.
Keep further unsupported cases explicit as each gate is cleared.

## Official syntax-tree gate

The checker consumes the official Rascal Module, Declaration, Expression, and Pattern syntax types.
It reads concrete labels, lists, production information, and source locations.
The interpreter's internal evaluator AST is a separate representation.

The grammar-only API still rejects full annotated module text by contract.
A rules-only diagnostic specimen retains the official rule body but replaces its annotated module header.
It fails at an escaped label before parsing the sample module.
The ordinary-label control recognizes `module Tiny`, but produces only a parser forest observation.
No interpreter-visible official Module tree was produced by these probes.

[CHECKER_MILESTONE.md](CHECKER_MILESTONE.md) sets the native, Wasm, browser, and JVM comparison requirements.
It includes layout, labels, public types, and Unicode source ranges.
Recognition or a reduced grammar alone will not complete the milestone.

## Service boundary after the tree milestone

TypePal's source modules in this closure contain no Java declarations.
The checker driver still depends on module resolution, parsing, timestamps, progress, timing, and TPL persistence.
The current browser resource interface supplies individual reads. It does not supply that complete filesystem contract.

`rascalTModelComponent` exposes a smaller core around official trees, a configured Collector, import handling, and Solver execution.
TypePal also provides `collectAndSolve`.
A future adapter could reduce driver filesystem requirements. It would still require correct trees and module semantics.
Selecting that adapter or the complete driver remains future design work.
The first BetterRascal integration does not require the Java LSP transport.

## Records and reproduction

The [checker experiment guide](../experiments/checker-feasibility/README.md) lists the commands, inputs, bounds, and result files.
Its latest JSON records describe the 2026-11-22 run.
The [initial language audit](../experiments/checker-feasibility/language-audit.md) retains dated source investigation and earlier measurements.
The [dependency audit](../experiments/checker-feasibility/dependency-audit.md) identifies the service call sites.
Raw extracted sources, JVM classes, generated inputs, and logs remain in ignored `build/` directories.
No compiler or TypePal source was added to the production package.
