# Source investigation

Date: 2026-11-06.
Status: source inspection, with proposed project scope.
The initial source investigation did not execute tests.
The later [parser feasibility study](PARSER_FEASIBILITY.md) records the executed JVM and Rust experiments.

## Confirmed product priorities

On 2026-11-06, the user approved Rust and revised the order of work.
The browser REPL is the first target.
Module execution and user-defined syntax are early targets.
Salix remains a long-term target.

The Salix findings below describe future requirements, not prerequisites of the first runtime.
Use grammar tests to guide the early parser design.


## Evidence boundary

The investigation uses the two pinned submodules listed in [the README](../README.md).
The Rascal checkout contains the interpreter, grammar, parser generator, and tests.
The core value library, vallang, is a Maven dependency rather than a separate checkout here.

The reference interpreter is the initial semantic reference.
The compiler and interpreter do not always agree.
Some upstream tests identify known errors or crashes.
Selected tests require review before they become acceptance tests.

## What Rascal requires

Rascal combines typed values, functions, pattern matching, collection operations, and imperative control flow.
Its metaprogramming facilities add extensible grammars, parse trees, concrete syntax patterns, and traversal.

A subset can omit features.
For each supported feature, the implementation must retain the selected reference behavior.
A similar-looking JavaScript operation is not sufficient evidence of equivalent behavior.

| Feature | Observed behavior or risk | Proposed position |
| --- | --- | --- |
| Values | Lists, sets, maps, tuples, nodes, and constructors have language-specific operations | Core |
| Numbers | Integers, rationals, and precision-controlled reals are separate kinds | Integers first, extend explicitly |
| Types | Declared types and runtime value types can differ | Required for dispatch and assignments |
| Data declarations | Modules can contribute constructors to a shared ADT | ADTs early, Salix message extensions later |
| Functions | First-class functions, closures, overloads, defaults, varargs, and keyword parameters | Simple functions early, advanced forms incrementally |
| Matching | A match can generate multiple bindings through backtracking | Core semantic risk |
| Generators | Loops and comprehensions combine enumeration, matching, and conditions | Add when an early language example requires it |
| Assignment | Values remain immutable, while variable bindings can change | Required |
| Modules | Import and extension have different environment behavior | Required selected subset |
| Visit | Traversal order and replacement rules affect the result | Early concrete syntax transformations |
| Type values | Reified types such as `#Msg(str)` are runtime values | Early parsing API, later Salix dispatch |
| Strings | Interpolation and templates require parsing and evaluation | Incremental scope |
| Locations | A `loc` is a value with URI and optional source-position data | Values and diagnostics first |
| Exceptions | Language exceptions differ from matching failure and function return | Required selected subset |
| Relations | Sets or lists of tuples support relational operations | Later unless a selected dependency needs them |
| Grammars | User-defined syntax and concrete fragments need generalized parsing support | Central early requirement |
| Java and packaging | Existing code uses Java functions and Maven/project facilities | No general compatibility target |

“Core” and “required” describe proposed requirements.
They do not describe implemented support.

## Semantic risks

### 1. Equality has more than one role

The reference tests allow numeric values of different kinds to compare equal.
The same tests require sets and maps to retain those values as distinct elements or keys.

For example, an integer, its real conversion, and its rational conversion occupy three set entries.
A single host-language equality operation must not define every Rascal comparison and key operation.

Evidence: [Equality.rsc](../rascal/src/org/rascalmpl/library/lang/rascal/tests/basic/Equality.rsc), lines 128–151.
Related implementation: [Result.java](../rascal/src/org/rascalmpl/interpreter/result/Result.java), from line 82.

### 2. Immutable values do not imply immutable bindings

A nested function can update a variable in an enclosing environment.
Returned closures can retain parameters and local bindings.
Nested collection or field assignment must reconstruct values without changing earlier values.

Closure capture must therefore preserve the required binding behavior.
A copy of the captured value does not always produce the same result.

Evidence: [Functions.rsc](../rascal/src/org/rascalmpl/library/lang/rascal/tests/basic/Functions.rsc), lines 127–138 and 325–348.
See also [AssignableEvaluator.java](../rascal/src/org/rascalmpl/interpreter/AssignableEvaluator.java), from line 130.
The [assignment tests](../rascal/src/org/rascalmpl/library/lang/rascal/tests/functionality/Assignment.rsc) cover nested updates and tuple assignments.

### 3. Matching is a search

List splices can match several partitions.
Set patterns can match several permutations.
Later conditions can reject the first match and require another solution.

The pattern `{int a, int b}` over `{1,2}` must support both ordered binding pairs.
Binding scope and restoration form part of this behavior.
This does not imply that arbitrary side effects receive transaction rollback.

Evidence: [Backtracking.rsc](../rascal/src/org/rascalmpl/library/lang/rascal/tests/functionality/Backtracking.rsc), lines 26–63.
See [AndResult.java](../rascal/src/org/rascalmpl/interpreter/matching/AndResult.java), from line 43.

### 4. Function dispatch includes patterns and failure

Overload selection includes argument types and formal patterns.
A function body can execute `fail` and request another formal-pattern solution.
Primary candidates precede default candidates.

Do not reduce dispatch to name plus argument count.
Do not select a default after only the first unsuccessful partition.

Evidence: [Overloading.rsc](../rascal/src/org/rascalmpl/library/lang/rascal/tests/basic/Overloading.rsc), from line 119.
See [RascalFunction.java](../rascal/src/org/rascalmpl/interpreter/result/RascalFunction.java), from line 334.
See [OverloadedFunction.java](../rascal/src/org/rascalmpl/interpreter/result/OverloadedFunction.java), from line 368.

### 5. Modules are more than source inclusion

Module evaluation declares types before other declarations.
Global variable initialization follows other declarations.
Extension places inherited functions in the receiving environment.

Imports, extensions, constructor visibility, overloads, and module initialization need separate tests.
Import cycles have reference tests.
Extension cycles have explicit rejection paths.
The reference source also identifies an unresolved issue for closures stored in inherited variables.

Evidence: [Module.java](../rascal/src/org/rascalmpl/semantics/dynamic/Module.java), from line 58.
See [Environment.java](../rascal/src/org/rascalmpl/interpreter/env/Environment.java), from line 1090.
See [Import.java](../rascal/src/org/rascalmpl/semantics/dynamic/Import.java), from line 274.

### 6. Visit changes the result according to traversal order

Default traversal is bottom-up.
The reference tests distinguish default and top-down rewriting with results `[306]` and `[106]`.
A return inside a visit can exit the enclosing function.
Traversal also needs to account for keyword values.

Repeated rewrite strategies add termination and cancellation concerns.
A generic recursive walk does not establish equivalent visit behavior.

Evidence: [Visit1.rsc](../rascal/src/org/rascalmpl/library/lang/rascal/tests/functionality/Visit1.rsc), from line 16.
See [Visit2.rsc](../rascal/src/org/rascalmpl/library/lang/rascal/tests/functionality/Visit2.rsc), from line 30.
See [Visit.java](../rascal/src/org/rascalmpl/semantics/dynamic/Visit.java).

### 7. Numeric and text representations need explicit checks

Rascal exposes numeric precision operations.
Its library documentation describes real and integer implementations through BigDecimal and BigInteger.
A Wasm integer or JavaScript number is not a complete substitute.

Unicode strings also need checks for indexing, slicing, length, escapes, and source offsets.
Do not assume that UTF-8 byte offsets, Unicode positions, and JavaScript UTF-16 indices agree.

Evidence: [util::Math](../rascal/src/org/rascalmpl/library/util/Math.rsc), lines 348–362 and the `toInt` documentation.
Use [Integers.rsc](../rascal/src/org/rascalmpl/library/lang/rascal/tests/basic/Integers.rsc) and the string tests for comparison.

## Parsing: two different tasks

### Base Rascal source

The base grammar defines precedence, patterns, closures, locations, strings, and declarations.
It also recognizes concrete fragments as a special syntax.
The checked-in parser is generated Java code.

The grammar bootstrap creates that parser and the Java AST classes.
It merges pattern productions into expression productions for AST generation.
A new implementation must choose its own AST boundary.

Evidence:

- [Rascal.rsc](../rascal/src/org/rascalmpl/library/lang/rascal/syntax/Rascal.rsc), lines 195–273, 303–308, 614–650, and 877–895.
- [Bootstrap.rsc](../rascal/src/org/rascalmpl/library/lang/rascal/grammar/Bootstrap.rsc), lines 18–27 and 50–63.
- [RascalParser.java](../rascal/src/org/rascalmpl/library/lang/rascal/syntax/RascalParser.java).
- [Parser syntax tests](../rascal/src/org/rascalmpl/library/lang/rascal/syntax/tests).

### User-defined languages and concrete fragments

The reference generator creates Java parser source and compiles it through `JavaBridge`.
The import process first parses a module and later processes concrete fragments.
The base parser identifies concrete fragments.
A parser for the visible user grammar then processes each fragment with hole syntax.

This path cannot move to the browser by renaming the output artifact to Wasm.
It needs a separate parser strategy.
The user requires this feature early, independently of Salix.
The first subset must include a path from grammar declarations to browser-local parsing.
Concrete syntax construction and matching follow in the early metaprogramming stage.

Evidence:

- [ParserGenerator.java](../rascal/src/org/rascalmpl/parser/ParserGenerator.java), lines 222–232.
- [Import.java](../rascal/src/org/rascalmpl/semantics/dynamic/Import.java), lines 453–573 and from line 659.
- [ConcreteSyntax.rsc](../rascal/src/org/rascalmpl/library/lang/rascal/grammar/ConcreteSyntax.rsc), `addHoles` and `holes`.

### Early grammar reference cases

The [expression grammar tests](../rascal/src/org/rascalmpl/library/lang/rascal/syntax/tests/ExpressionGrammars.rsc) cover left recursion, layout, priorities, associativity, and concrete patterns.
The [test grammars](../rascal/src/org/rascalmpl/library/lang/rascal/grammar/tests/TestGrammars.rsc) include recursive expression rules and empty productions.
The [parser tests](../rascal/test/org/rascalmpl/test/parser) include ambiguity, left recursion, and epsilon cases.
Use these cases when comparing parser approaches.
They are reference sources, not tests that the new runtime already executes.

## Standard-library boundary

Much of the standard library has Rascal declarations with Java implementations.
Removing general Java compatibility still leaves a need for equivalent selected library operations.
Examples include collection size, node inspection, type operations, and value conversion.

Importing Prelude is not a small dependency choice.
It extends collection, grammar, IO, type, value IO, and other modules.
Prelude is not automatically imported.

Evidence: [Prelude.rsc](../rascal/src/org/rascalmpl/library/Prelude.rsc).
See the Java declarations in [Node.rsc](../rascal/src/org/rascalmpl/library/Node.rsc) and [Type.rsc](../rascal/src/org/rascalmpl/library/Type.rsc).

The implementation plan needs both a module inventory and an exact native-function inventory.
The absence of a Java interoperability target does not permit silent omission of imported declarations.

## Salix: concrete feature target

### Execution path

The current application cycle contains these steps:

1. Construct the application and retain its model.
2. Render the initial document.
3. Install properties and event handlers.
4. Decode an event into a `Msg` value.
5. Execute the update function and collect commands.
6. Render the new view and compute patches.
7. Apply patches, execute commands, and update subscriptions.

Salix represents requests as `boot`, `begin`, and `message`.
It represents responses as `document`, `next`, and `noop`.
This interface exists independently of the HTTP wrapper.
It is a candidate browser integration boundary.

The boot request creates HTML without runtime properties and events.
The begin request supplies their patches.
The existing browser client patches `document.body`.
A first port must account for this full-document contract.

Evidence: [App.rsc](../salix-core/src/main/rascal/salix/App.rsc), lines 28–116.
See [Diff.rsc](../salix-core/src/main/rascal/salix/Diff.rsc), from line 53.
See [salix.js](../salix-core/src/main/rascal/salix/salix.js), from line 389.

### Features already needed by Counter

Counter extends `Msg`, uses patterns, and interpolates its model into text.
Its view calls HTML functions with attributes and closures.
The reusable framework adds generics, varargs, keyword parameters, maps, tuples, slices, reducers, and comprehensions.
Conditional function clauses such as `when` also occur in event decoding.

Core stores values, including functions, as map keys and assigns integer handles.
It also caches partial applications.
Function identity and handle lifetime therefore affect rendering and event behavior.

Typed handler decoding uses reified types such as `#Msg` and `#Msg(str)`.
Node construction uses keyword fields.
Initial HTML conversion uses `visit`.

Evidence:

- [Counter.rsc](../salix-core/src/main/rascal/salix/demo/basic/Counter.rsc), lines 26–43.
- [Core.rsc](../salix-core/src/main/rascal/salix/Core.rsc), from lines 52, 93, 131, 174, 216, and 457.
- [Node.rsc](../salix-core/src/main/rascal/salix/Node.rsc), from lines 15 and 47.
- [HTML.rsc](../salix-core/src/main/rascal/salix/HTML.rsc).

### Called functions versus imported modules

This table lists active standard-library calls found in the reusable application path.
It is an initial inventory, not a complete reachable dependency graph.

| Module or entry point | Calls to account for |
| --- | --- |
| Core | `size(list)`, `println(value)`, `split(str,str)`, `toInt(str)`, `typeCast(type,value)`, `parseJSON(type,str)` |
| Node | `intercalate(str,list)` |
| Diff | `size(list)`, binary `min(num,num)` |
| App.makeApp | `nothing()`, `just(model)`, optional debug output |
| App.webApp | Content response helpers, resource lookup, JSON parsing, conversion, MIME data, and callback registration |
| App.standalone | Webserver `serve`, `shutdown`, and output |

Some calls execute only for particular event kinds or debugging.
Counter does not establish that every decoding path works.

Several operations currently use Java bindings.
Others, including `intercalate` and binary `min`, have Rascal implementations.
The project must distinguish native primitives from reusable Rascal code.

Direct imports cause a much larger dependency graph than these active calls suggest.
For example, String imports ParseTree, and IO imports filesystem-diff support.
Diff imports LCS and visualization code, but its active child differencing uses positions.
The LCS implementation in Diff is commented out.

A call inventory alone cannot justify ignoring imports.
The module strategy must explicitly address this gap before claiming unchanged Salix support.

Evidence:

- [Core.rsc](../salix-core/src/main/rascal/salix/Core.rsc), from lines 160, 186, 363, 394, and 451.
- [Diff.rsc](../salix-core/src/main/rascal/salix/Diff.rsc), from lines 95, 140, and 156.
- [App.rsc](../salix-core/src/main/rascal/salix/App.rsc), from lines 129 and 188.
- [List.rsc](../rascal/src/org/rascalmpl/library/List.rsc), from lines 20 and 260.
- [String.rsc](../rascal/src/org/rascalmpl/library/String.rsc), from line 21.
- [IO.rsc](../rascal/src/org/rascalmpl/library/IO.rsc), from line 20.
- [Type.rsc](../rascal/src/org/rascalmpl/library/Type.rsc), from line 303.
- [JSON IO](../rascal/src/org/rascalmpl/library/lang/json/IO.rsc), from line 133.

### Browser integration risks

The existing client fetches initialization and sends events through an HTTP transport.
Large messages use sequential GET fragments.
Browser-local execution needs a replacement for that transport.

The DOM code expects specific constructor tags in encoded values.
The HTTP response path supplies encoding outside App itself.
A direct Wasm call must define equivalent data conversion or explicitly change the DOM interface.

The client processes messages sequentially.
It applies patches before commands and subscription updates.
It also handles queued events and pending input properties.
Removing the server must not introduce reentrant updates or change these rules accidentally.

The boolean decoder supplies a boolean, while the Rascal path compares against the string `"true"`.
The numeric input decoders supply strings.
These paths need baseline checks before the port defines expected behavior.

Evidence: [salix.js](../salix-core/src/main/rascal/salix/salix.js), from lines 223, 235, 277, 367, 394, 499, 619, 641, and 723.
See [Core.rsc](../salix-core/src/main/rascal/salix/Core.rsc), from line 372.
See [Content.rsc](../rascal/src/org/rascalmpl/library/Content.rsc), from line 105.

## Salix readiness after the current interpreter increments

Assessment executed: 2026-11-08.
This section updates the initial source-only investigation. It does not authorize a Salix host implementation.
The interpreter now has closures, tuple fields, immutable nested updates, collection operations, matching, and one active editor module.
Those features reduce the language work. They do not yet execute Salix.

### Executed evidence

The [assessment experiment](../experiments/salix-readiness/) records inputs, results, reference revisions, and a Wasm artifact hash.
The pinned Rascal source is `92135ec11c531a9d92697ba4ea158f16a496d119`.
The Salix source is `3a803dfd11ede584201f43a741a9ef56b62da5c2`.
Both reference checkouts remained unchanged.

The JVM imported the original Counter through a probe module.
The probe called `counterApp()`, `boot()`, `begin()`, ten increment messages, and three decrement messages.
A further boot response contained the count `7`. The initial response contained `0`.
All three JVM observations pass: import, the Counter cycle, and function-valued map-key lookup.
These checks establish Rascal app behavior, not JavaScript DOM updates.
Salix declares Rascal 0.43.0. This bounded check succeeds with the pinned 0.43.2-SNAPSHOT build.
It does not establish compatibility for every Salix application.

Fourteen production Wasm probes checked isolated requirements.
Positional matching, retained closures, and tuple/map updates pass.
Eleven requirements are rejected: source-module imports, generic aliases, keyword constructors, varargs, guarded functions, overloads, reification, visit, map generators, accumulating loops, and function-valued map keys.
These are gap observations, not a Salix coverage percentage.
The existing 35/82 exercise count is also not a measure of Salix readiness.

### Required language work

| Gap | Concrete source requirement | Scope |
| --- | --- | --- |
| Multiple source modules and shared imported ADTs | Counter imports App, HTML, and Index. Core, App, and Counter add to `Msg`. Node and Diff add constructors to shared types. | Required for source reuse. Existing within-module extension is insufficient. |
| Generic types and functions | `SalixApp[&T]`, `Maybe[&T]`, `Subs[&T]`, generic callbacks, and polymorphic helper functions. | Required for Counter through the framework. |
| Keyword defaults and varargs | `hnode`, `patch`, `edit`, `handler`, `makeApp`, `withIndex`, and `button(value vals...)`. | Required for Counter and most Salix code. |
| Switch and function dispatch | Counter updates use switch. Node rendering uses constructor-pattern parameters. Core event decoding uses overloaded functions, `when`, and `default`. | Required even though structural matching now exists. |
| Map iteration, accumulating statements, and visit | `attrs2str`, `diffMap`, and `bareHtml`. | Required for the original boot and diff path. |
| Reified types and selected libraries | `#Msg`, function type reification, `Maybe`, and binary `util::Math::min`. Type casts and typed JSON occur in further decoder paths. | Counter needs part of this group. Broader decoders need the rest. |
| Function and constructor identity as collection keys | Core stores handlers in `state.to` and caches closures using keys that contain functions. Current equality rejects function values. | Required for function-based handlers, partial applications, and composed apps. Counter click handlers encode message values. |

Selected `List`, `Map`, `Set`, `String`, and IO calls are already present.
For example, size, intercalate, split, and string-to-integer conversion have local bindings.
This does not make their complete source-module dependency graphs executable.
App imports Webserver and JSON support. Diff imports LCS and visualization support even though its active child diff does not use the commented LCS implementation.
An unchanged import graph needs those declarations. A browser-specific library split would be an explicit adaptation.
Do not silently ignore an import or approximate an unsupported declaration.

### Required browser work

The current browser protocol returns an evaluation value as display text and an optional static Content payload.
It has no Salix application start/event/dispose operations or structured Node/Patch serialization.
The static Content iframe has scripts disabled. Enabling `browser-content` does not enable Salix.

A local Salix host needs these functions:

1. Retain the application request/reply closure and its model in Wasm across events.
2. Send structured document, patch, command, and subscription data to JavaScript.
3. Send event payloads and handler identifiers back to the same worker.
4. Preserve sequential event processing, stale-handler checks, and patch/command/subscription order.
5. Render in an application preview. The original client patches `document.body` and must not replace the IDE body.
6. Dispose callbacks and subscriptions on reset, module replacement, or preview close. Define interruption and runtime-error behavior.

The existing worker, scope collector, and interrupt flag provide a foundation for this host.
Host-retained application handles must become collector roots or remain reachable through session bindings.
The transport, preview boundary, and handle lifetime are architecture proposals. They require confirmation before implementation.

`SalixRequest` and `SalixResponse` in App are independent of HTTP.
They provide a candidate local boundary around `boot`, `begin`, and `message`.
The HTTP `webApp` wrapper can be assessed separately, but its imports still affect unchanged module loading.
The original Index builds a full HTML document and loads `salix.js`.
A browser adaptation must account for that startup contract and the body-based diff.

### Recommended sequence

Step 1 is complete as of 2026-11-08. See [the prerequisite report](SALIX_PREREQUISITES.md).
The assessment results above record the interpreter before that implementation.
Module dependencies and current-type reification are also implemented. See [the implementation report](MODULES_REIFICATION.md).
Map generators, accumulating statements, and current-value visit are also implemented. See [the traversal report](TRAVERSAL.md).
The current complete exercise has 54 passing cases and 28 explicit unsupported cases.

1. Add the remaining framework language prerequisites. Prioritize generic types, keyword parameters, varargs, switch, and function dispatch.
2. Add multiple module sources, imported ADT sharing, map iteration, accumulating statements, visit, and the required reification/library operations.
3. Reproduce the JVM Counter cycle in Wasm without a DOM. Check its document and patch values as well as its final model.
4. Confirm and implement a local event/patch host. Run the interactive Counter in a preview.
5. Add a text-input application and a composed application. These expose function identity, partial caching, and event decoding.
6. Add commands, subscriptions, SVG, and larger examples.

Clock additionally needs real arithmetic, math functions, timers, and SVG namespaces.
TodoMVC needs input/checked handling, callback identity, partial application, and queued-input behavior.
File and alien-widget examples require further browser host interfaces.
The boolean and numeric decoder observations in the initial investigation remain separate reference questions.
Do not treat them as fixed by the successful Counter run.
User-defined grammars are not a prerequisite of Counter itself. They remain a central independent project target.

Reproduce the bounded assessment after building the default BetterRascal artifact:

```sh
python3 experiments/salix-readiness/reference.py
node experiments/salix-readiness/probe.cjs
```

The reference command requires the existing pinned JVM build and dependency classpath.

## Reference checks to select

The following names use the prefix `lang::rascal::tests::`.

| Concern | Candidate reference modules |
| --- | --- |
| Values and types | `basic::Equality`, `basic::Types`, `basic::Integers`, `basic::Lists`, `basic::Sets`, `basic::Maps` |
| Functions | `basic::Functions`, `basic::Overloading`, `basic::Generics`, `basic::DynamicDispatch` |
| Search and generators | `functionality::Backtracking`, `functionality::PatternList1`, `functionality::PatternSet1`, `functionality::Comprehension` |
| Assignment and control | `functionality::Assignment`, `functionality::Scoping`, `functionality::TryCatch` |
| Traversal | `functionality::Visit1`, `functionality::Visit2` |
| Modules | `imports::Imports1`, `imports::CyclicImports1`, `imports::ModuleInitRange`, `extends1::UseImportBaseExtended` |
| Keywords and type values | `functionality::KeywordParameter`, `functionality::DataDeclaration`, `functionality::Reification` |
| Text and locations | `basic::Strings1`, `basic::Strings2`, `basic::Locations`, `basic::EscapedNames` |

These are candidate sources, not a promise to execute every module unchanged.
Some test modules import libraries beyond the proposed first subset.
Parameterized tests also need concrete inputs or a property-test generator.

The assignment tests document a compiler/interpreter difference near line 141.
The visit tests include interpreter-crash annotations near line 310.
Do not treat these cases as unconditional expected results.

## Source reuse

Rascal declares BSD-2-Clause with exceptions for older Eclipse-licensed files.
Salix contains a BSD-style license.
Retain the applicable notices when copying or adapting source.
The project does not yet select a license for new code.

References: [Rascal license](../rascal/LICENSE) and [Salix license](../salix-core/LICENSE.md).

## Content dependency and Counter execution

Updated: 2026-11-16.
The selected Content values and local callback target is complete.
The original Counter internal cycle reaches 7 in Rust and Wasm, with matching JVM observations.
The original Counter Content callback returns the expected patch after one increment.
These checks use unchanged Salix source and local Request values.
They do not execute a server, browser events, or DOM patches.
See [the runtime report](CONTENT_RUNTIME.md) for source fixtures, checks, and explicit limits.
The next architectural step is a confirmed interactive browser host interface.

## Browser adapter capability study

Updated: 2026-11-16.
The [adapter study](../experiments/browser-adapter-study/README.md) compares three original Counter Content payloads.
Initialization and update JSON values match the JVM. Initial HTML differs only in attribute order.
An independent Chromium probe passes nine iframe, CSP, MessageChannel, and isolation assertions.
No production browser host is implemented.
The [first host specification](INTERACTIVE_CONTENT.md) remains proposed under D18.

## First interactive Content host

Updated: 2026-11-16.
D18 is confirmed, including the user's standalone launcher requirement.
The same isolated iframe adapter runs Counter in BetterRascal and a full-window standalone page.
Both real Chromium paths pass `0 → 10 → 7`. The original Salix application sources remain unchanged.
The host uses Content callbacks and the existing JSON writer. It does not add a second patch encoding.
See [the implementation and limits](INTERACTIVE_CONTENT.md#implementation-results).
