# Checker language audit

Historical source audit from 2026-11-19. Its measurements below describe the initial study.
The JSON result files now contain the 2026-11-22 refresh.
Use [the current checker report](../../docs/CHECKER_FEASIBILITY.md) and `coverage-refresh.json` for current counts and frontiers.
The initial result files remain available in Git history before this refresh.

Date: 2026-11-19.
Status: source audit. This audit adds no runtime implementation or checker architecture decision.

The checker is a useful language-coverage target. Current evidence does not establish that it executes in Rust or Wasm.
Syntax preparation, module initialization, official syntax-tree production, and successful checking are separate requirements.

## Sources and evidence limits

- Rascal reference: `references/rascal/`, revision `92135ec11c531a9d92697ba4ea158f16a496d119`. The revision was checked with Git.
- Checker source: `references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/`.
- Owned grammar and library source: `stdlib/`.
- TypePal: version `0.17.3`. The extracted `build/typepal/analysis/typepal/` tree contains 18 Rascal modules, including `refactor/Rename.rsc`.
- Runtime source: `src/command.rs`, `src/grammar_module.rs`, and `src/session*`.

This audit inspected sources and the coordinator's existing JSON results. It executed no language probe, JVM command, build, or test.
The coordinator built the pinned JVM with Maven and ran the checker baseline. Results are recorded below.

The coordinator completed the preparation rerun with exact decoded source bytes, including CRLF.
`prepare.py` now uses `read_bytes().decode()` instead of newline-normalizing text reads.
Source-character counts, classifications, and diagnostics remained identical: 80 probes, 27 accepted, 50 blocked, and 3 budget-limited.
Use source hashes and the exact submitted text when comparing diagnostic offsets.

## Recorded preparation results

[preparation-results.json](preparation-results.json) records 80 bounded individual-source probes:

| Classification | Count | Meaning |
| --- | ---: | --- |
| Own-source preparation blocked | 50 | The submitted source produced a preparation diagnostic. This is not a checker execution result. |
| Own-source syntax accepted | 27 | Preparation reached missing dependencies or a diagnostic in another source. The source's own syntax conversion passed. |
| Budget exhausted | 3 | The result is unresolved. A budget limit is not an unsupported-language result. |

The accepted sources include TypePal `AType`, `GetLoc`, `ICollector`, `ISolver`, and `TypePal`.
TypePal `Collector` exhausted the initial budget. The higher-budget follow-up below resolves that preparation result. These results do not establish closure or callback execution.

The recorded bounds are 15,000,000 interruption polls, 15 seconds, and 2 GiB per individual process.
[environment.json](environment.json) records runtime commit `be5e1fb5af25559b7053b4aa74fef0e2f765d725` and probe hashes.
[group-results.json](group-results.json) records both `prepare` and `load` attempts for Checker and Summary.
Both modes stop at the same root-source syntax locations. They establish no successful initialization.

The public preparation entry explicitly omits initializers and command execution: [modules.rs:464](../../src/session/modules.rs#L464).
Preparation parses the active module at [modules.rs:668](../../src/session/modules.rs#L668).
An accepted function body can still require unavailable operations when called.

## Measured feature controls and JVM checker baseline

[feature-results.json](feature-results.json) now records eight successful pinned JVM feature cases.
[feature-rust-results.json](feature-rust-results.json) records the Rust comparisons.
The coordinator supplied the eighth Rust result after the initial seven comparisons.
The later JVM artifact also records a successful eighth combined control.

| Case | Pinned JVM | Native Rust |
| --- | --- | --- |
| Chained assignment | Accepts, result `<3,3>` | `UnsupportedSyntax` |
| Two-column selection on a ternary relation | Accepts, result `{3}` | `UnsupportedSyntax` |
| Map-generator control | Pass | Pass |
| Field-map-generator control | Pass | Pass |
| Call/fallback/map-generator control | Pass | Pass |
| Single-column relation selection control | Pass | Pass |
| Separate assignment statements | Pass | Pass |
| Combined field/map/call/fallback control | Pass, later artifact | Pass, reported by coordinator |

These are selected native feature cases. They do not establish complete construct coverage or Wasm checker execution.
Set-valued results must be compared by Rascal equality, not display order.

[checker-jvm-results.json](checker-jvm-results.json) now records 12 successful harness cases: seven imports and five analysis checks.
These include a valid module, a wrong return type, an undeclared name, non-execution of a failing initializer, and a structural source-range check.
The valid module helper returns `true`. The two invalid-module helpers also return `true` because they detect their expected errors.
Those `true` values do not mean that the invalid modules are accepted as valid.
The artifact records helper results and a successful check that error ranges belong to the submitted source and have positive length. It does not contain a full raw diagnostic listing.

The first checker calls raised `ConstructorResult.fieldUpdate` NPEs during baseline setup.
The REPL scope lacked the PathConfig constructor. A direct `import util::PathConfig;` resolved the setup issue.
This observation is not a checker defect or a Rust language-coverage result.
The successful baseline does not establish execution of the checker in Rust or Wasm.

## First priorities from recorded diagnostics

### 1. Assignment with an assignment on its right side

Original source, [Checker.rsc:195](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/Checker.rsc#L195):

```rascal
ms.changedModules = topModuleIds = toSet(mids);
```

Recorded result: `UnsupportedSyntax`, line 195, column 38, in both group modes.
The reported position is the second assignment operator.
The minimized native comparison confirms a gap: the pinned JVM accepts chained assignment and Rust rejects its syntax.

Static explanation: Rust accepts `Assignable operator TerminatedExpr` at [command.rs:1682](../../src/command.rs#L1682).
`TerminatedExpr` accepts an expression and selected compound statements at [command.rs:2206](../../src/command.rs#L2206).
It has no recursive assignment alternative. `StmtKind::Assign` stores an expression on its right side at [command.rs:367](../../src/command.rs#L367).
The official grammar instead permits a statement on the right side: [Rascal.rsc:635](../../stdlib/lang/rascal/syntax/Rascal.rsc#L635).

Suggested minimized probe, not executed by this audit:

```rascal
module Chain
int f() { int a = 0; int b = 0; a = b = 1; return a + b; }
```

The measured block control produces `<3,3>` on the JVM. The full module above remains an additional candidate.
Further side-effect cases must check evaluation order. Do not infer it from a source rewrite.

### 2. Summary: local-function annotation blocker

Original source, [Summary.rsc:75](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/Summary.rsc#L75):

```rascal
return (key : cachedPrettyAType(tm.specializedFacts[key] ? tm.facts[key]) | key <- tm.facts);
```

Recorded result: `UnsupportedSyntax`, line 75, column 85, in both group modes.
This position is near the generator. The module-fragment reductions show that it misdirects diagnosis toward the comprehension.

Rust has a map-comprehension production at [command.rs:2327](../../src/command.rs#L2327).
The measured map, field-map, and call/fallback controls pass in Rust and the JVM.
The combined field/map/call/fallback control passes in Rust. The later JVM artifact records a pass for it too.
These results contradict a general missing-map-comprehension explanation.

The original function has a nested `@memo` declaration at [Summary.rsc:73](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/Summary.rsc#L73).
[fragment-results.json](fragment-results.json) records these native preparation reductions, with additional modifier/type cases:

- A local helper with field-map access, fallback, a call, and `return` prepares without a diagnostic.
- The same module with `@memo` on that helper produces `UnsupportedSyntax` at the annotation.
- An expression-bodied map-comprehension function prepares without a diagnostic.
- A block-bodied function returning a map comprehension prepares without a diagnostic.

Thus local-function annotation syntax is a measured preparation blocker.
The original Summary module remains unprepared. The reductions do not establish that the annotation is its only blocker.
Do not classify the original line-75 diagnostic as missing map comprehension or missing `return` support.
Memoization execution semantics remain a separate unresolved requirement.

Suggested reduction sequence, not executed by this audit:

```rascal
module Maps
map[int,int] a(map[int,int] m) = (k : m[k] | k <- m);
map[int,int] b(map[int,int] m, map[int,int] n) = (k : n[k] ? m[k] | k <- m);
int id(int x) = x;
map[int,int] c(map[int,int] m, map[int,int] n) = (k : id(n[k] ? m[k]) | k <- m);
```

The coordinator already measured equivalent feature controls and both function-body forms.
The definitions above document the reduction dimensions. This audit did not execute these exact proposed modules.

### 3. Selection on multiple relation columns

Original TypePal source, [ConfigurableScopeGraph.rsc:208](build/typepal/analysis/typepal/ConfigurableScopeGraph.rsc#L208):

```rascal
defs = tm.paths[current, pathRole];
```

Recorded result: individual-source `UnsupportedSyntax`, line 208, column 41.
The minimized native comparison confirms JVM acceptance and Rust syntax rejection for two-column relation selection.
`Paths` is a ternary relation: [TModel.rsc:89](build/typepal/analysis/typepal/TModel.rsc#L89).

Static explanation: expression indexing accepts one expression at [command.rs:2484](../../src/command.rs#L2484).
The evaluator also accepts one index value at [session.rs:1297](../../src/session.rs#L1297).
Relation selection tests only the first column and returns the tail at [relations.rs:396](../../src/session/relations.rs#L396).
The official syntax accepts a nonempty comma-separated list of subscripts: [Rascal.rsc:217](../../stdlib/lang/rascal/syntax/Rascal.rsc#L217).
The syntax gap is measured. Runtime multi-column selection remains unmeasured because syntax rejection occurs first.

Suggested minimized probe, not executed by this audit:

```rascal
module RelIndex
set[int] f() { rel[int,str,int] r = {<1,"p",2>}; return r[1,"p"]; }
```

Compare scalar keys, set-valued keys, remaining column types, and empty results.
Do not replace this operation with a tuple key or assume repeated indexing has the same result type.

### 4. Bootstrap parser selection

Original source, [BasicRascalConfig.rsc:27](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/BasicRascalConfig.rsc#L27):

```rascal
@bootstrapParser
module lang::rascalcore::check::BasicRascalConfig
```

Recorded result: individual-source `UnsupportedOperation`, line 27, with the unsupported inert-tag diagnostic.
Rust's tag whitelist is at [command.rs:2900](../../src/command.rs#L2900).

This tag is not merely documentation in the reference interpreter.
The interpreter detects it at [Import.java:975](../../references/rascal/src/org/rascalmpl/semantics/dynamic/Import.java#L975).
The fragment parser selects bootstrap parsers at [Import.java:547](../../references/rascal/src/org/rascalmpl/semantics/dynamic/Import.java#L547).
An inert-tag whitelist change alone would not establish equivalent behavior.
The next measurement should separate header acceptance from concrete-fragment parsing with the official grammar.
No replacement parser design is selected here.

## Additional source findings and predicted gaps

| Area | Original source evidence | Current coverage and next check |
| --- | --- | --- |
| Fixed-point `solve` | `solve(nreferPaths, ncalculators, nrequirements, nfacts, nopenUses)` at [Solver.rsc:1612](build/typepal/analysis/typepal/Solver.rsc#L1612). Also `solve(bounds)` at [CollectDeclaration.rsc:536](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/CollectDeclaration.rsc#L536). | Predicted gap. The statement enum at [command.rs:363](../../src/command.rs#L363) has no solve variant. The official production is at [Rascal.rsc:629](../../stdlib/lang/rascal/syntax/Rascal.rsc#L629). Probe stabilization, watched variables, bounds, and interruption. No solve probe was executed by this audit. |
| Concrete patterns over Rascal syntax | `void collect(current: (Pattern) ...` at [CollectPattern.rsc:68](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/CollectPattern.rsc#L68). [CollectExpression.rsc:83](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/CollectExpression.rsc#L83) uses separated holes and statement-list holes. | Concrete patterns exist at [command.rs:104](../../src/command.rs#L104). Current hole syntax accepts a Type plus optional repetition at [command.rs:2246](../../src/command.rs#L2246). Official separated holes and parameterized syntax need individual probes. |
| Parameterized grammar declarations | `KeywordArgument[Pattern]` in [CollectPattern.rsc:285](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/CollectPattern.rsc#L285). The official grammar declares `KeywordArgument[&T]` at [Rascal.rsc:443](../../stdlib/lang/rascal/syntax/Rascal.rsc#L443). | Predicted declaration gap. Current grammar declarations require a name followed by `=` at [grammar_module.rs:389](../../src/grammar_module.rs#L389). ADT type parameters do not establish parameterized grammar support. |
| Generic visit with guarded replacement | `&T toLogicalLocs(&T v)` and `return visit(v){ case loc l => physical2logical[l] when l in physical2logical };` at [Collector.rsc:1002](build/typepal/analysis/typepal/Collector.rsc#L1002). | Visit strategies and guards have implementation paths. [traversal.rs:225](../../src/session/traversal.rs#L225) handles guards and replacements. Probe keyword fields, nested syntax trees, and preservation of the generic result type. Do not classify visit as absent. |
| Named failure and retry | `fail overloadedAType;` and `fail;` at [ATypeBase.rsc:101](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/ATypeBase.rsc#L101) and [ATypeBase.rsc:117](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/ATypeBase.rsc#L117). | Function matching retries alternatives at [functions.rs:643](../../src/session/functions.rs#L643). Visit handles failure at [traversal.rs:245](../../src/session/traversal.rs#L245). Probe the original overload families and matching state. No general backtracking absence follows from this source. |
| Function-valued fields and retained callbacks | `AType(Solver s) getAType` at [Collector.rsc:65](build/typepal/analysis/typepal/Collector.rsc#L65). `void (Tree tree) enterScope` at [ICollector.rsc:28](build/typepal/analysis/typepal/ICollector.rsc#L28). | Runtime function values and function types exist at [value.rs:115](../../src/value.rs#L115). The large Collector/Solver closure groups need execution checks for field dispatch, captures, overloads, and callback return types. Preparation cannot check these effects. |
| Memoization | `@memo` at [Summary.rsc:73](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/Summary.rsc#L73). | The reduced local-function annotation produces `UnsupportedSyntax`; its unannotated control prepares cleanly. This is measured syntax coverage. Memoization behavior remains unresolved. Do not remove it or assume it is inert. |

Minimal original pattern examples:

```rascal
// CollectPattern.rsc:68
void collect(current: (Pattern) `{ <{Pattern ","}* elements0> }`, Collector c){
// CollectPattern.rsc:285
void collect(current: (KeywordArgument[Pattern]) `<Name name> = <Pattern expression>`, Collector c){
```

These are source excerpts, not standalone modules. Their imported syntax and Collector definitions are necessary.
Their acceptance is unresolved until the exact source and its grammar are prepared together.

## Official AST and source-location assumptions

The checker consumes official Rascal concrete syntax trees. It does not consume the Rust evaluator's internal `Expr` or `Stmt` enums.
[CheckerCommon.rsc:304](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/CheckerCommon.rsc#L304) calls `parseModuleWithSpaces(mloc.top).top`.
[Reflective.rsc:40](../../stdlib/util/Reflective.rsc#L40) declares that operation as Java-backed, with result `start[Module]`.
No corresponding binding was found in `src/standard_native.rs` during this audit. This is a static finding, not an executed call result.

The following assumptions need explicit comparison:

1. The parse value has the official `Module` syntax type and production labels. Its start wrapper exposes `.top`.
2. Child fields such as `pt.header.name.src` work. Checker uses this path at [Checker.rsc:329](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/Checker.rsc#L329).
3. Separated syntax lists retain separators and layout. Concrete matching must bind the intended elements.
4. `.src` contains source identity, offset, length, and line/column positions for the original text.
5. Logical-to-physical location conversion preserves diagnostic ranges.
6. Syntax extension and fragments use the grammar visible at the relevant module version.

`.src` is a keyword field, not the obsolete `Tree@\\loc` annotation.
The owned declaration is at [ParseTree.rsc:405](../../stdlib/ParseTree.rsc#L405).
TypePal reads `t.src` and falls back to child ranges at [GetLoc.rsc:22](build/typepal/analysis/typepal/GetLoc.rsc#L22) and [GetLoc.rsc:49](build/typepal/analysis/typepal/GetLoc.rsc#L49).
The checker explicitly rejects the old Tree annotation at [CollectExpression.rsc:1238](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/CollectExpression.rsc#L1238).
Do not combine legacy annotation coverage with parse-tree keyword-field coverage.

The runtime already has UPTR-style trees, syntax-list extraction, and grammar snapshots.
See [concrete.rs:75](../../src/session/concrete.rs#L75) and [runtime_grammar.rs:104](../../src/session/runtime_grammar.rs#L104).
D23 parsed-module reuse and D25 concrete-pattern reuse do not establish official Rascal AST compatibility.
A shared parser engine is not the same as the complete official Rascal grammar.
ParseTree keyword options are explicitly rejected at [runtime_grammar.rs:138](../../src/session/runtime_grammar.rs#L138).

## Tiny checker oracle candidates

Each code cell below is a complete module. None imports a standard-library module.
Use a file named after the declared module under the configured source root.
These are proposed checker inputs. This audit did not run them on the JVM or Rust.
The checker itself still needs its libraries, parser operation, and path configuration.

### Valid return

```rascal
module ReturnOK
int f() = 3;
```

Expected: no error message. Warnings and optional informational messages are separate.
The declaration is copied from `returnOK1` at [FunctionTCTests.rsc:32](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/tests/FunctionTCTests.rsc#L32), with a module header added.

### Invalid return

```rascal
module ReturnBad
int f() = false;
```

Expected error family: `Return type %t expected, found %t`, with expected int and actual bool.
The declaration is copied from `returnNotOK1` at [FunctionTCTests.rsc:35](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/tests/FunctionTCTests.rsc#L35).
`makeReturnRequirement` builds the callback at [CollectDeclaration.rsc:678](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/CollectDeclaration.rsc#L678).
`returnRequirement` constructs the message at [CollectDeclaration.rsc:694](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/CollectDeclaration.rsc#L694).
Its source argument is the return expression. Compare the diagnostic range to `false`.
Rendered type spelling and additional diagnostics remain to be measured.

### Undefined name in an uncalled function

```rascal
module NameBad
int f() = missing;
```

Expected error family: `Undefined ... missing`, with the source range on `missing`.
The name collector registers the occurrence at [CollectExpression.rsc:981](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/CollectExpression.rsc#L981).
TypePal's solver creates undefined-name messages at [Solver.rsc:1748](build/typepal/analysis/typepal/Solver.rsc#L1748) and [Solver.rsc:1761](build/typepal/analysis/typepal/Solver.rsc#L1761).
This is a source-derived candidate. It is not a copied complete upstream test.
It distinguishes static checking from evaluating `f()`.

### Undefined type

```rascal
module TypeBad
X n;
```

Expected error family: `Undefined ... X`, with the source range on `X`.
The declaration follows `undeclaredType1` at [DeclarationTCTests.rsc:34](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/tests/DeclarationTCTests.rsc#L34).
The collector registers type uses at [CollectType.rsc:454](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/CollectType.rsc#L454).
The undefined-name solver paths above supply the message.

### Valid generic return

```rascal
module GenericOK
&T add(&T x, &T y) = y;
```

Expected: no error message.
The declaration is copied from `typeParamsOK1` at [FunctionTCTests.rsc:50](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/tests/FunctionTCTests.rsc#L50).
This adds generic type binding after the plain return pair works.

For every candidate, collect `Message` severity, text, source URI, offset, length, and line/column range.
The upstream harness distinguishes errors and warnings at [StaticTestingUtils.rsc:124](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/tests/StaticTestingUtils.rsc#L124).
It calls `rascalTModelForLocs` with `dummy_compile1` at [StaticTestingUtils.rsc:139](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/tests/StaticTestingUtils.rsc#L139).
The dummy callback returns no compiler messages: [Checker.rsc:113](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/Checker.rsc#L113).
This avoids using generated code as the checker oracle. The driver can still perform filesystem operations.

Do not use uninitialized-variable cases as an initial oracle.
The upstream helper returns `true` without checking at [StaticTestingUtils.rsc:342](../../references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/tests/StaticTestingUtils.rsc#L342).

## Recommended measurement order

1. Retain the completed exact-byte preparation records and resource limits. Keep the initial budget results distinct from the completed higher-budget follow-up.
2. Retain all eight JVM feature results. Extend assignment and relation-selection semantic controls.
3. Keep Summary local-function annotation syntax separate from its accepted comprehension controls.
4. Measure official grammar loading, representative separated/parameterized concrete patterns, and source-bearing parse values.
5. Probe solve, callback fields, generic callbacks, visits, and failure-driven overload retry separately.
6. Expand the successful JVM checker baseline to raw diagnostic ranges and the tiny oracle set. Then select official checker tests.

Do not rank a resource-limit case as an unsupported feature.
Do not report checker success from module syntax acceptance.
Do not remove annotations or substitute an approximate AST to improve the apparent coverage count.
Any production architecture change requires separate confirmation.

Changed file: `experiments/checker-feasibility/language-audit.md` only.
Checks executed: source inspection, pinned revision check, TypePal module inventory, and reading existing coordinator JSON results.
Unresolved: execution of the original Checker and Summary, official AST production, and Rust/Wasm checker execution. The three initial budget cases are resolved as source-preparation failures in the higher-budget follow-up.
Runtime interface changes: none.

## Coordinator follow-up

[higher-budget-results.json](higher-budget-results.json) raises only the three initial interruption bounds to 60 million polls and 30 seconds.
All three reach syntax diagnostics within the 2 GiB address-space bound:

- TypePal Collector, line 881: multi-column relation selection.
- ComputeType, line 1021: a concrete pattern with a separated-list antiquotation.
- muRascal AST, line 1865: a rat-typed pattern parameter.

The combined preparation result is therefore 27 sources whose own syntax is accepted and 53 sources blocked in preparation.
This is a source-module frontier, not a language-feature percentage or a count of executable modules.

[summary-frontier.json](summary-frontier.json) also records a diagnostic-only copy of Summary with the local @memo token replaced by spaces.
Its first syntax error advances from line 75 to the test function at line 177.
This confirms that the annotation blocks the earlier function, and exposes test declaration syntax as another gate.
No altered Summary is loaded or used for checking.

The additional fragment cases reject test function modifiers, the bootstrapParser module tag, rat types, and datetime types.
The grammar-only API does not accept full annotated modules. That is an API-contract limit, not a production-coverage measurement.
The rules-only specimen in [grammar-results.json](grammar-results.json) preserves the official grammar body and fails at the escaped production label `\real`.
A reduced escaped-label grammar fails. Its ordinary-label control prepares and parses a small input without ambiguity.
No official interpreter-visible Rascal Module tree is produced by these probes.

[load-controls.json](load-controls.json) records successful unchanged loads of Graph, HTML AST, and Memo.
These controls do not execute the checker or its solver.
