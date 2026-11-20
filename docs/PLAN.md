# Project plan

D28 starts private packaging and moves the IDE to the separate `../BetterRascal` repository.
The runtime archive and optional library packs use owned source snapshots.
See [packaging](PACKAGING.md). BetterRascal implements Pages isolation with a service worker.

Updated: 2026-11-19.
On 2026-11-19, the user paused checker work and requested the [SpaceTime DSL gallery](../examples/spacetime-dsls/README.md).
The gallery uses independent Content frames for QL, Kata, Logo, SSLogo, and the two-level Meta Logo application.
The user selected the upstream checker as a new language-coverage study target.
The [initial checker feasibility study](CHECKER_FEASIBILITY.md) records the measured parser, AST, and native-service gates.
[Chained assignment](CHAINED_ASSIGNMENT.md) now passes selected JVM, native, Wasm, and browser comparisons.
The unchanged checker now reaches the unsupported `bootstrapParser` tag after source parsing.
Status: Rust and the initial direction are approved. Detailed architecture choices remain open.
The [parser core](PARSER_CORE.md) records the implemented parser increments.
Stage criteria below describe the remaining product targets.

The plain QL Salix target is complete for the selected browser checks.
The user selected the single-level SpaceTime QL application as the next target on 2026-11-17.
The [SpaceTime dependency report](SPACETIME_DEPENDENCIES.md) records the current work.
Its source group now passes module extension, executable grammars, documentation tags,
map composition, [text value input](VALUE_IO.md), and [selected Relation functions](RELATION_LIBRARY.md).
[Relation closure](RELATION_CLOSURE.md) is implemented. The Java-backed
`Graph.shortestPathPair` declaration was resolved under the confirmed [D20 binding path](SOURCE_NATIVE_BINDINGS.md).
The user approved removal of the layout memo annotation from the prepared SpaceTime copy.
Memoization is future performance work. The reference source remains unchanged.
[Private alias and data declarations](PRIVATE_TYPES.md) now follow the reference type-store rules.
The full source group loads and application construction reads `tax.myql` through its original project URI.
[D21](PROJECT_RESOURCES.md) is implemented. Actual browser reads and cancellation pass.
SpaceTime constructs Content in native Rust, Wasm, and Chromium.
[Inherited/imported function dispatch and Type.subtype](IMPORTED_DISPATCH.md) now pass the selected reference cases.
[Reduced evaluator stack use](EVALUATOR_STACK.md) permits 96 active call/default levels. The gallery checks record the revised stack requirements.
SpaceTime boot and initialization now pass the selected JVM reply comparisons.
[D22](SPACETIME_FRAME.md) is confirmed. The browser host now executes application-provided CSS and JavaScript.
The original Salix client, SpaceTime layout, and Cytoscape execute inside the opaque frame.
The earlier fixed-widget proposal is withdrawn. Its isolated rendering probe remains available as capability evidence.
The document host passes the selected Counter, plain QL, and recorded SpaceTime checks.
The actual SpaceTime browser check now passes answer changes, trace selection, Go live, Pause/Run, and close.
Seven native replies and five actual browser event replies match the pinned JVM.
[Generic function types and map ordering](GENERIC_FUNCTION_TYPES.md) resolve the event blockers.
The gallery regression now checks a source edit from a past QL state and its draft commit.
State edits and other draft operations remain unverified.
HTTP dependency discovery returns missing sources in batches. Before D23, browser startup took 63–75 seconds.
The final D23 browser startup measurement is 7.25 seconds. Native first-answer latency has a median of 85.8 ms, compared with 82.4 ms in the JVM.
This observation is not a controlled performance comparison.
See [the reference findings](REFERENCE_FINDINGS.md) for observed defects and performance candidates.
The [runtime performance investigation](PERFORMANCE.md) identifies repeated module parsing and deep value copies as the main current costs.
D23 is implemented: parsed-module reuse, shared value storage, interned parser prefixes, and integer-state hashing.
The selected native first-answer target is achieved. First-time parsing and peak parser memory remain optimization candidates.
[Specialized profiling](PROFILING_TOOLS.md) identified module metadata snapshots as the next callback cost.
[D24 shared metadata](MODULE_METADATA.md) now removes that copy cost.
The selected native first-answer median falls from 85.2 ms to 36.8 ms, compared with a new JVM median of 75.7 ms.
Parser state-table storage, growth peaks, and first header scans are the next startup candidates.
The [upstream benchmark comparison](UPSTREAM_BENCHMARKS.md) adds 15 timed cases and two coverage checks.
It also measures the default-sort change from insertion sort to stable merge sort.
The pinned JVM boot and initialization baseline remains available.
Trace, replay, drafts, state editing, and the graph widget belong to this target.
The user deferred saved-image persistence for a new Wasm design.
The prepared example removes its UI and persistence code; directory listing is outside the first D21 increment.

The [plain QL example](../examples/plain-ql/README.md) now runs in native Rust, Wasm, and a standalone browser page.
Its selected Content replies match the pinned JVM.
Runtime grammar imports, selected concrete syntax, and module extension support this path.
The iframe supports QL tables, input values, and checked properties.
See [the execution report](../experiments/plain-ql/README.md) for checks and limits.

D19 confirms project-file loading on demand. Standard-library source ships with the runtime.
External libraries and project modules use configured source roots.
[Rust/Wasm extensions](NATIVE_EXTENSIONS.md) are a separate proposed follow-up. No general FFI is implemented yet.

## Product target

Build a browser REPL for a useful Rascal subset in Rust and WebAssembly.
Support module execution and user-defined syntax early.
Use Salix as a long-term application target.

The browser must parse and execute new source without a JVM or remote parser service.
General Java interoperability and complete Rascal packaging are outside the requested scope.
Unsupported constructs need explicit errors with source locations.

## Stage 0. Resolve the parser risks and establish the reference

Start parser investigation before fixing the AST, grammar representation, or module interfaces.
User-defined syntax must influence the initial architecture.

Work:

- Establish a reproducible JVM baseline for small REPL, module, and grammar examples.
- Record revisions, tool versions, commands, and expected results.
- Compare a Rust adaptation of the existing parser, a new generalized parser, and suitable existing Rust implementations.
- Check left recursion, ambiguity, scannerless input, runtime grammars, and Wasm constraints.
- Compare one engine for base and user syntax with separate base and user parsers.
- Propose the parser approach and initial grammar subset for confirmation.
- Propose the browser execution model and source-loading interface for confirmation.

The bounded parser experiment must account for:

| Case | Required observation |
| --- | --- |
| Recursive expression grammar | Left-recursive productions accept valid input |
| Ambiguous expression | Alternatives remain observable instead of silently selecting the first parse |
| Priorities and associativity | The selected tree follows the declared rules |
| Lexical rules and layout | Token boundaries and whitespace follow the grammar |
| Empty production and recursion | Parsing terminates with the specified result or explicit cycle handling |
| Invalid input | The error identifies the input source and position |
| Runtime grammar definition | New grammar data does not require a JVM or server-side code generation |

Use selected reference tests from the source investigation.
Inspect parse-tree structure as well as accepted strings.
A recognizer alone is not sufficient for concrete syntax and pattern matching.

Completion criteria:

- The parser recommendation has evidence from the selected cases.
- The user confirms the architecture needed by the next implementation stage.
- Known restrictions and unresolved grammar constructs are explicit.
- The reference cases run independently of Salix.

This experiment is not a commitment to full grammar support in the first REPL.
Do not implement multiple production parsers as speculative alternatives.

### Current study result

The [parser feasibility report](PARSER_FEASIBILITY.md) records the executed bounded experiments and the proposed architecture.
The JVM baseline has 71 matching observations.
Rust candidate probes expose forest-conversion failures and remaining Rascal-specific work.
The user approved the shared parser, cooperative interruption, and explicit module sources on 2026-11-06.

## Stage 1. Execute source in a browser REPL

Status: the first browser REPL subset is implemented and tested in Chromium.
The terminal interface supports Enter submission, parser-driven continuation, session history, and keyboard interruption.
See [REPL scope](REPL.md) for implemented commands and remaining language features.
Interrupt now preserves session context. Reset discards the session. See decision D4.

Create the Rust build and the approved parser/evaluator path.
Build the browser interface with the approved execution model.
Use a small language subset for the first complete interaction.

Initial behavior:

- Evaluate literals, integer arithmetic, and selected expressions.
- Declare a variable and use it in a later command.
- Execute assignment and a simple function call.
- Display result values, printed output, and diagnostics.
- Accept multiline source through an explicit submission action.
- Reset the session and cancel evaluation through the approved mechanism.

Distinguish complete input, incomplete input, and invalid input where the interface needs that distinction.
Do not determine syntactic completeness through brace counting alone.
Keep command history in the current session. Do not add persistent history or editor infrastructure without a requirement.

Completion criteria:

- The browser loads the Wasm artifact.
- A declaration in one command remains available in the next command.
- Values and errors match selected JVM reference cases.
- Syntax and unsupported-feature errors identify source positions.
- An error leaves the REPL able to accept another command.
- Reset removes session bindings.
- Cancellation stops a nonterminating test program and follows the specified session rule.
- Source parsing and evaluation execute locally in the browser.

The accepted language subset can remain small at this stage.
User-defined grammar work starts in parallel after approval of its interfaces.

## Stage 2. Execute a module and a user grammar

BetterRascal supplies all open module sources. D13 confirms source dependencies and replacement of the active group after successful reload.
The interface retains unrelated REPL bindings and blocks a command after a failed load.
Module dependencies, current-type reification, and the selected runtime grammar path are implemented.
Additional grammar forms and browser tree inspection remain required work.
See [the module and reification report](MODULES_REIFICATION.md).
See [the BetterRascal guide](../betterrascal/README.md).

Keep the first module system small.
Load browser-supplied source, resolve the selected imports, and execute module initialization in the specified order.
Define a function in a module and call it from the REPL.

Add the first user-language path:

1. Define a small grammar directly in the REPL through separate lexical and syntax declarations.
2. Keep these declarations available to later commands in the same session.
3. Parse a string with a reified nonterminal type, such as `parse(#Expr, input)`.
4. Inspect the resulting typed parse tree and its source location.
5. Submit different input without rebuilding the Wasm artifact.

Use a recursive expression language as the first grammar example.
Include precedence and associativity tests in this stage.
Check an ambiguous grammar separately.
Do not flatten an ambiguous forest into an arbitrary tree.
Define whether the selected parse operation returns ambiguity or reports it, according to the reference behavior.

Completion criteria:

- A module function executes from the browser REPL.
- A grammar module becomes available through the selected import behavior.
- The browser parses new text with the user grammar.
- Left recursion, layout, and the selected disambiguation rules match reference cases.
- Invalid text produces a useful diagnostic.
- Unsupported grammar constructs produce explicit errors.
- No Java parser generation or remote parsing occurs at runtime.

Stages 1 and 2 form the first product target.
Do not require the full standard library or Salix to complete them.

## Stage 3. Construct, match, and transform concrete syntax

Complete the early metaprogramming path after parsing works.
Add concrete syntax quotations, typed holes, and the selected concrete syntax patterns.
Add the visit behavior required to transform the first example language.

Track the distinction between Rascal AST nodes, grammar definitions, and user-language parse trees.
Preserve layout, production information, nonterminal types, and source locations where the selected operations require them.
Test grammar visibility across module imports.

Completion criteria:

- A concrete fragment constructs a value of the declared nonterminal type.
- A typed hole inserts a compatible syntax value.
- A concrete pattern binds a subexpression.
- A small transformation changes an expression and produces the expected text.
- Incompatible holes and unavailable nonterminals produce the specified errors.
- Selected parse-tree and visit cases match the reference.

Demonstration: define an expression language, parse input, match a subexpression, transform it, and display the result in the REPL.
This demonstration precedes Salix work.

## Stage 4. Expand the language semantics

Expand the subset from executable examples and selected upstream tests.
Implement each feature before an early example requires it.
This stage does not postpone prerequisites of stages 1–3.

| Area | Checks |
| --- | --- |
| Immutable values | Nested updates preserve previous collection values |
| Equality | Numeric comparison and collection-key equality retain their distinct rules |
| Types and ADTs | Constructor identity, aliases, parameterized types, and required subtype relations |
| Closures | Captured bindings remain accessible and writable as required |
| Matching | Conditions can request another list split or set permutation |
| Dispatch | Pattern failure retries before default selection |
| Modules | Initialization, imports, extension, and visibility match the selected reference cases |
| Collections | Enumeration, comprehensions, reducers, and required relational operations |
| Traversal | Default, directed, and repeated rewriting have their specified behavior |
| Text and numbers | Unicode operations, rational arithmetic, and real precision match the supported scope |

Core matching now supports bindings, tuples, lists, sets, splices, positional constructors, and condition search.
See [the matching report](MATCHING.md) for reference checks and limits.
The current increment supports string interpolation and all five template forms.
It also supports list/set/map comprehensions, simple typed or untyped generators, guards, quantifiers, and reducers.
Definedness, fallback, default assignment, slice assignment, multiple declarations, escaped names, and `do`/`while` are implemented.
Typed expression results, positional ADT fields, tuple projections, nested field updates, and tuple/constructor destructuring are also implemented.
The [user exercise report](LANGUAGE_EXERCISE.md) records 63 complete passes and 19 unsupported cases.
Generic functions, aliases and ADTs, keyword fields and defaults, varargs, function dispatch, and switch are implemented.
See [the Salix prerequisite report](SALIX_PREREQUISITES.md).
Map generators, accumulating statements, and all visit strategies are implemented for current values.
See [the traversal report](TRAVERSAL.md) for reference behavior and explicit limits.
Additional numeric types, remaining pattern forms, and the direct grammar REPL path remain required work.
[Decision D9](DECISIONS.md#d9-types-during-expression-evaluation) is confirmed. The [field report](FIELDS_REFERENCE.md) records the implemented checks.

The user confirmed the session scope store and tracing collector for closure ownership.
Track retained memory during repeated commands and grammar operations.
Selected List, Map, Set, String, Boolean, Node, and static Content operations now use local Rust bindings. See [the supported signatures](STANDARD_LIBRARY.md).
Select further library functions from the current examples, rather than from the whole Salix dependency graph.

## Stage 5. Begin Salix integration

Start this stage after the browser language runtime supports the required subset.
Check the Rascal/Salix version baseline at this point.
Use the existing investigation to identify missing features and native operations.
Confirm the browser adaptation before changing Salix-related interfaces.

Proposed progression:

1. Complete: execute the original Counter application transitions without a DOM.
2. Complete for Counter: render and process events in BetterRascal and a standalone page.
3. Check message mapping with two independent components.
4. Add commands, input, subscriptions, SVG, and TodoMVC incrementally.

Counter acceptance includes initial `0`, ten increments, three decrements, and final `7`.
Also check event order, handler identity, stale events, and obsolete handle release.
Passing Counter does not establish general Salix support.

Do not add DOM patches, application callback handles, or Salix transport to the initial REPL interface.

## Parallel work for different agents

Use provider-independent task descriptions with these fields:

| Field | Required content |
| --- | --- |
| Objective | One observable result |
| Inputs | Source revisions, relevant files, and confirmed decisions |
| Write scope | Exact writable files or directories |
| Interface | Shared types or signatures and their approved revision |
| Checks | Commands and expected results |
| Completion report | Changed files, executed checks, and unresolved issues |

Useful early work areas are parser research, reference cases, Rust evaluation, and the browser REPL.
Grammar lowering, parse-tree values, and module loading require agreed interfaces before parallel implementation.
These work areas do not require separate packages.
Review integration through one coordinating contributor.

## User exercise coverage

The supplied LanguageExercise module is preserved under `experiments/language-exercise/modules/`.
All 82 original tests pass on the pinned JVM.
The [coverage report](LANGUAGE_EXERCISE.md) records 63 passing complete cases and 19 unsupported cases in Rust and production Wasm.
The adapter preserves test bodies and removes only the `test` modifier for REPL submission.
Use this inventory to guide feature work. Keep partial feature support separate from a passing complete case.

## Verification policy

Compare small fixed cases with the reference before executing broad upstream suites.
Keep successful cases, failures, unsupported features, and unresolved reference behavior separate.
Compare unordered values structurally rather than through display order.
Record the expected behavior of ambiguous parsing for each API.

Test source parsing, grammar lowering, parse forests, evaluation, and the browser session independently.
Then test the complete source-to-result path.
Browser tests must cover session state, diagnostics, cancellation, and execution without a remote parser.
A native test does not establish browser behavior.

Measure startup, artifact size, parse time, evaluation time, and retained memory when executable prototypes exist.
The source investigation does not support reliable effort or performance estimates.

## Complete portable library target

The user requests the remaining standard library that can execute without a JVM.
The [source inventory](STDLIB_PORTABILITY.md) covers every pinned library source and its dependency candidates.
The target includes portable operations with Java implementations in the reference.
Do not treat a `java` annotation as a permanent exclusion.

Current native bindings cover selected collections, text, Boolean conversions, node inspection, and Content values with local callbacks.
The [supported signatures](STANDARD_LIBRARY.md) remain the runtime support record.
Additional pattern forms, relations, numeric types, and remaining module features block additional source modules.
Implement those prerequisites before claiming their complete library modules work.
Filesystem, process, IDE, and server operations need separate host interfaces.
Static browser Content is approved under D10. Its feature is disabled by default.

## Immediate next action

The four approved Salix language prerequisites are complete.
Local module dependencies and current-type reification are also implemented.
Map generators, accumulating statements, and current-value traversal are now implemented.
General nodes, node patterns, and node traversal are implemented. See [general nodes](NODES.md) for the selected Salix decoder requirements.
Single-function and constructor collection keys are implemented. The Salix encoding adapter checks partial-handler caching and application switching. See [callable equality](CALLABLE_EQUALITY.md) for limits.
Selected inert module tags and Boolean enumeration are implemented. The unchanged `salix::Node` module passes source execution checks. See [the implementation report](MODULE_TAGS_ENUMERATION.md).
Selected `util::Maybe`, integer `util::Math` extrema, and Type inspection/casts are implemented. See [the library report](SALIX_LIBRARIES.md).
Selected string JSON operations and parenthesized types are implemented. The extracted Core form-event decoder passes comparison checks.
See [the JSON report](JSON_LIBRARY.md).
The base-grammar sequence fix removes the observed suffix growth and keeps the selected large-module parsing checks bounded.
See [the large-module parsing report](MODULE_SEQUENCE_PARSING.md).
Real signatures, decimal values, arithmetic, and JSON conversion are implemented under D14.
The unchanged Core, HTML, and Node sources execute through supplied dependencies. A counter fixture exercises integer and real-valued handlers.
See [real numbers and source execution](REAL_NUMBERS.md).
Selected relation types, projections, single-key selection, and ordinary collection products are implemented.
The unchanged LCS and Index modules pass source execution checks.
See [relations and source dependencies](RELATIONS.md).
Location values are implemented under confirmed D15. The complete exercise location case passes.
The [location report](LOCATIONS.md) records 123 JVM observations and 32 exact diagnostic checks.
The unchanged Diff, LCS, and vis::Text sources now execute through their selected dependencies.
The [Diff report](SALIX_DIFF.md) records matching patches, including a Counter fixture that changes 0 to 7.
Selected ParseTree declarations and ListRelation carrier are implemented.
App exception handling is implemented. LanguageExercise now passes 63 of 82 cases.
The [exception report](EXCEPTIONS.md) records catch, finally, runtime values, and explicit limits.
Selected regex patterns are implemented under confirmed D17. See [the regex report](REGEX.md).
Interpolated string patterns now execute through the existing literal matcher and string evaluator.
The unchanged App source executes for the selected Counter request cycles.
The selected Content and util::Webserver declaration target is complete. See [the runtime report](CONTENT_RUNTIME.md).
See [the string-pattern report](STRING_PATTERNS.md) for exact behavior and cached-context limits.
The browser OPFS probe passes write, read, reopen, and removal checks.
The user approved OPFS as the browser filesystem backend and requested its addition to the backlog.
The IO interface remains to be selected before implementation.
Keep OPFS on the backlog while continuing the Salix dependency work below.
The user recorded a possible later direct-Rust JSON handler. Keep the current JSON path. See [the deferred note](JSON_LIBRARY.md#possible-later-json-handler).
Complete App's remaining language and library requirements before the interactive Salix host.
The original Counter request cycle passes in Wasm without a DOM.
The first confirmed browser host is implemented for Counter in BetterRascal and a standalone page.
Use selected pinned reference cases for each bounded increment.
Direct lexical and syntax declarations followed by `parse(#Exp, text)` remain a central requirement.
A module file must not be a prerequisite. See [the corrected requirements](GRAMMAR_REPL.md).
Investigate grammar-value storage and grammar-update choices before asking for an architecture decision.
The implemented closure, collection, string, and generator subsets use the approved AST evaluator and session scope store.
Rust and the revised product priorities do not need another approval.

## Browser filesystem backlog

Status: OPFS backend confirmed by the user on 2026-11-15. Implementation deferred to the backlog at the user's request.

- Add browser-private persistent file access backed by OPFS.
- Use `browser:///...` as the proposed resource scheme.
- Define the first Rascal IO operations and the worker interface before implementation.
- Check IO errors, interruption, and persistence across page reloads.
- Keep the existing editor save behavior until an editor integration is explicitly selected.

The isolated OPFS probe already passes write, read, reopen, and removal checks.
The backing-store choice is confirmed. The worker IO protocol remains unselected.
See D16 and [the location report](LOCATIONS.md#browser-filesystem-follow-up).

## Next Salix increment

The unchanged `salix::Diff` target is complete for the selected patch and source checks.
App exception handling is complete for the selected reference checks.
The selected regex target is complete. See [the regex report](REGEX.md).
The App string-pattern target is complete. See [the implementation report](STRING_PATTERNS.md).
The selected util::Webserver/Content dependency is complete. See [the runtime report](CONTENT_RUNTIME.md).
The user confirms Content as the next dependency and asks for the browser boundary to remain separate.
The [browser boundary assessment](BROWSER_ADAPTER.md) explains the existing Salix layers and proposed implementation sequence.
D18 confirms the host protocol and retained attachment interface. The first Counter host is implemented.
See [the Diff report](SALIX_DIFF.md) for completed checks and explicit limits.

1. Complete: selected ParseTree declarations and ListRelation carrier.
2. Complete: unchanged Diff source and JVM patch comparisons for text, attributes, handlers, and child changes.
3. Complete: selected exception, regex, and interpolated string-pattern handling. The selected Webserver/Content declarations and pure operations are also complete.
4. Complete: original Counter cycle in Wasm. Boot, begin, ten increments, three decrements, and final count 7 pass.
   The original Content callback also returns the expected patch after one increment.
5. Complete for Counter: [the first interactive Content host](INTERACTIVE_CONTENT.md), confirmed under D18.
   BetterRascal and the standalone page use the same iframe adapter.
6. Continue with a text-input example and a mapped component before commands, subscriptions, and SVG.

These are incremental targets. The first parser or loader diagnostic does not establish all later requirements.
The later D8 implementation supports runtime grammar parsing for plain QL.
Further grammar forms remain outside that selected path.

## Deferred case-matcher state

The pinned switch and visit implementation retains case matchers across calls.
Interpolated string patterns in these contexts remain explicitly unsupported.
Define matcher identity, retained-value ownership, collection, and module-reload behavior before adding persistent case state.
This is separate from App's conditional route patterns. See [the observed semantics](STRING_PATTERNS.md#cached-context-limit).

## Next performance work selected by the user

The user selected prepared concrete pattern reuse as the next implementation step.
The user first requested [interpreter-level measurements](INTERPRETER_COSTS.md) outside that preparation cost.
That measurement is complete. It identifies name/import lookup, temporary type work, and repeated built-in schema construction.
The measurement does not select a cache architecture or alter production evaluation.

## D25/D26 performance checkpoint

[Prepared concrete patterns](CONCRETE_PATTERN_REUSE.md) and [fixed built-in schema reuse](BUILTIN_SCHEMA_REUSE.md) are implemented.
The selected native first answer falls from 36.8 ms to 18.2 ms.
The selected final browser callbacks take 25–31 ms, compared with 47–62 ms in D24.
All 547 native tests, both Wasm suites, actual SpaceTime checks, and selected JVM reply comparisons pass.
See [the report](PATTERN_SCHEMA_PERFORMANCE.md) for intermediate checkpoints and limitations.
Temporary type/signature construction is the next measured candidate. No type-cache architecture is selected.

## D27 type-work checkpoint

[Borrowed call and value type checks](BORROWED_TYPE_CHECKS.md) remove temporary argument/type wrappers without a type cache or representation change.
The selected native first-answer median changes from 17.85 ms to 16.44 ms.
The final selected browser callbacks take 23–26 ms.
All 551 native tests, both Wasm suites, actual SpaceTime checks, and selected JVM comparisons pass.
The remaining broad evaluator, type, matching, comparison, lookup, and collector costs need another measured choice before implementation.

The SpaceTime DSL gallery now runs QL, Kata, Logo, SSLogo, and Meta Logo in separate frames.
Browser events and state retention pass. The supplied animation covers standalone and IDE startup.
The full native release suite passes 577 tests. The Wasm suite passes 2,512 checks.
See [the gallery verification record](../experiments/spacetime-dsls/README.md) for limits and reproduction commands.

The runtime has a separate GitHub Pages site. Its home page contains a small REPL.
The Examples menu opens the SpaceTime DSL gallery. Both pages share the packaged runtime.
See [the website instructions](WEBSITE.md) for its build, checks, and deployment.
