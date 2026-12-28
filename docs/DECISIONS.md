# Architecture decisions

Date: 2026-11-06.
Status: the initial direction is confirmed. Detailed architecture choices remain open.

## User confirmation

On 2026-11-06, the user approved Rust and authorized the proposed direction with revised priorities.
The user requested a browser REPL first, early module execution, and early user-defined syntax.
The user identified Salix as a long-term goal.

This confirmation permits Rust implementation work within that scope.
The user later approved the shared parser engine, worker execution model, and explicit module source loading.
The session scope store and tracing collector are confirmed for closure ownership.
Do not require another confirmation of Rust or the product priorities.

## D1. Implementation route

Status: confirmed.

Implement the interpreter in Rust and compile it to WebAssembly.
Do not require Java interoperability or the complete Rascal packaging system.
The initial direction uses a new interpreter rather than a Java-to-Wasm adaptation.

Reason: the user explicitly approved Rust for this project.
The parser core now builds natively and for Wasm.
The Wasm probes execute in Node. The first REPL also passes Chromium interaction checks.
No Java adaptation experiment is required before Rust work.

## D2. Source input and user-defined syntax

Status: confirmed on 2026-11-06.

The user explicitly approved choice 1 after its explanation.
Use a shared Rust engine adapted from the reference parser.
Use runtime grammar data for base syntax and user languages.
Preserve staged concrete-fragment parsing.

The browser REPL must accept Rascal source directly.
Module execution is an early target.
User-defined syntax is a central early requirement.
A JVM AST conversion can serve as a development tool, but it does not satisfy browser source execution.

The parser design must account for:

- Base Rascal commands and modules.
- User grammar declarations, including lexical rules and layout.
- Left recursion and ambiguity.
- Precedence, associativity, and grammar restrictions.
- Parse-tree values and source locations.
- Concrete syntax construction and patterns with typed holes.
- Grammar visibility through the selected module system.

The first implementation can support a documented subset.
Do not select an approach that silently replaces ambiguous parsing with ordered choice.
Do not defer all user grammar support until after Salix.

Alternatives considered:

| Option | Benefit | Main cost |
| --- | --- | --- |
| Adapt the existing generalized parser to Rust | Direct reference for Rascal grammar behavior | Large Java runtime and generator adaptation |
| Implement a generalized parser with runtime grammar data | New grammars can execute without runtime code generation | Must implement grammar lowering, forests, and Rascal restrictions |
| Use an existing Rust generalized-parser implementation | Potentially reduces parser implementation work | Must check dynamic grammars, scannerless input, forest access, and Wasm support |

The base-syntax parser and user-grammar parser use the same engine with separate grammar data.
A deterministic parser for base Rascal alone does not resolve the user-grammar requirement.

Study result: [parser feasibility](PARSER_FEASIBILITY.md) records the JVM baseline, Rust candidate probes, and source adaptation study.
Recommendation: adapt the reference engine to Rust with runtime grammar data for base and user syntax.
Preserve the staged concrete-fragment parse.
This direction and the initial incremental scope are approved.
Begin with runtime productions, terminal matching, recursion, source spans, and shared forests.
Add grammar restrictions before claiming the corresponding Rascal declarations work.

## D3. Evaluator structure and memory

Status: AST evaluation is approved. The session scope store and tracing collector are confirmed.

Start with an AST evaluator rather than a bytecode VM.
The user authorized the proposed direction after the Rust and AST evaluator recommendation.
Do not add a compiler or optimizer without a demonstrated need and user confirmation.
D69 adds a compiler to Rust source. The evaluator stays the reference for the meaning of a program.

Preserve immutable values and the required behavior of variable bindings.
Closures can retain environments, and environments can retain functions.
Assess these cycles before selecting reference counting alone.

The user approved a session-owned scope store and tracing collector on 2026-11-06.
Closures refer to their defining scopes through scope identifiers.
After each command, retain scopes reachable from session bindings, including closures inside collections.
Remove unreachable scopes, including recursive-function cycles.
Do not collect active frames during evaluation. Reset discards the store.
D64 also frees a scope without captures when its block or call ends.
Exact AST and parse-tree interfaces must follow the parser design review.

On 2026-11-08, the user requested core matching. This increment uses the confirmed AST evaluator, typed results, scopes, and collector.
It adds incremental pattern search through those interfaces. See [the matching report](MATCHING.md).

## D4. Browser REPL boundary

Status: cooperative interruption confirmed on 2026-11-06.

The user approved replacing worker termination with an interrupt that preserves session context.
Use a shared flag, checked at parser and evaluator checkpoints.
The user also approved the required cross-origin isolation hosting headers.

An interrupt stops the active command and unwinds temporary scopes.
Globals, named functions, and imports remain available.
Completed assignments and output remain visible. Interruption does not roll them back.
Reset explicitly terminates the worker and discards the session.
Do not retain worker termination as the normal interrupt path or an automatic fallback.

The page shares a small SharedArrayBuffer with its worker.
The worker supplies a Wasm host function that reads the flag through Atomics.
The runtime polls that function at execution checkpoints.
Native callers can supply an equivalent predicate for tests or embedding.

Serve the application with COOP same-origin and COEP require-corp headers.
Reject a browser environment without the required isolation instead of silently changing interrupt semantics.

The UI remains on the main thread. Evaluation remains in one dedicated worker.
Results contain displayed values, captured output, or source diagnostics.
The first interface does not need Salix callbacks or a DOM patch protocol.

## D5. Modules and selected libraries

Status: explicit module source loading confirmed on 2026-11-06. Library coverage remains incremental.

The user explicitly approved choice 3.

Load module source supplied through the browser.
Do not require Maven, Java class loading, or Rascal project packaging.
The first module demonstration must define and call a function.
A later early demonstration must import a grammar and parse text with it.

The loader must define module names, source identities, dependency lookup, and initialization order.
The REPL must distinguish loading a module from evaluating an ordinary command.
Recommendation: accept an explicit map from module names to source text.
Report missing modules without automatic remote lookup.
The user approved this source-loading direction.

Select library operations for the REPL, modules, and parsing before selecting Salix operations.
Include the required ParseTree and type-value behavior in that inventory.
Excluding Java compatibility does not exclude required operations currently implemented in Java.

Source-loading direction: approved. Record supported library operations as implementation progresses.

On 2026-11-08, the user requested useful standard-library operations without JVM services or complex handling.
The increment extends the existing Rust bindings for selected List, Map, and Set operations.
It uses the current typed results, function calls, scope store, and collector.
It does not select or implement a general module loader.
The [standard-library inventory](STANDARD_LIBRARY.md) records supported signatures and limits.

## D6. Reference behavior

Status: initial JVM baseline executed.

All 71 recorded observations match their expectations.
The [reference experiment](../experiments/reference/README.md) separates 68 acceptance cases from two reference observations and a known internal assertion.

The separate [grammar REPL report](GRAMMAR_REPL_REFERENCE.md) records 16 further matching reference observations.
These observations do not change the 71-case baseline or select an internal value representation.

Use the pinned Rascal checkout for the first source and test comparisons.
Record its revision with each baseline result.
Report conflicting tests and known reference failures explicitly.
Do not change the reference revision without confirmation.

Salix declares Rascal 0.43.0, while the Rascal checkout declares 0.43.2-SNAPSHOT.
Check this difference when Salix work starts.
Do not make a Salix baseline a prerequisite for the initial language runtime.

## D7. Salix integration

Status: deferred to the long-term application stage.

Retain the source investigation as evidence of future runtime requirements.
The runtime does not need a Salix host interface in its first stage.
Before Salix implementation, confirm the adaptation scope, DOM boundary, handle lifetime, and event protocol.

## D8. Dynamic grammar declarations and retained values

Status: confirmed on 2026-11-16.
The user approved the clarified design with “if it s same as rascal behaviour, go”.
The first application target is plain QL Salix without the SpaceTime harness.

Grammar modules can arrive at runtime through browser-supplied source.
Direct lexical and syntax declarations in the REPL remain required.
ParseTree supplies the normal parsing interface. A Wasm rebuild is not required for new grammars.

Use [the confirmed storage design](GRAMMAR_VALUE_DESIGN.md).
Keep declaration environments in the existing session and modules.
Reified types own immutable grammar definition values.
Parser callables retain those values. Later declarations do not change an existing parser.
Trees retain productions, children, layout, source locations, and nonterminal types.
Use the existing shared engine and cooperative interruption.
Compile parser data per call for reified types. Concrete syntax patterns reuse compiled grammars (D63).

The [twenty JVM observations](../experiments/spacetime-ql/grammar-snapshot/results.json)
record retained grammar behavior. The [grammar REPL requirements](GRAMMAR_REPL.md) remain applicable.
Immutable values do not restrict dynamic imports or the session's available grammars.

Implementation on 2026-11-17 supports the selected plain QL path in native Rust, Wasm, and Chromium.
See [the example](../examples/plain-ql/README.md) for behavior and limits.

## Decision record procedure

For each confirmed decision, record its date, scope, reason, evidence, and permitted implementation work.
Keep unresolved choices marked as pending.
A confirmed product requirement does not automatically select its implementation mechanism.

## D9. Types during expression evaluation

Status: confirmed on 2026-11-07.

The user instructed: “for general semantic question, do same as original rascal”.
This confirms the proposed type-preserving result model, which follows the reference Result model.
Use the pinned reference for language behavior. Do not request another semantic choice when the reference establishes it.

Required behavior: tuple fields use declared field names. Assignments, arguments, returns, and projections must preserve the applicable Rascal type.
A value's runtime shape does not provide all declared type information.
Source evidence: `TupleResult.fieldAccess`, `TupleResult.fieldSelect`, and `ResultFactory.makeResult` in the pinned Rascal source.

Confirmed direction: each evaluated expression returns its value together with its Rascal type.
Use a private Rust record with two fields: `value: Value` and `ty: Type`.
Bindings already retain these two parts. Extend that treatment to intermediate expression results.
Keep an explicit marker for inferred bindings, so later assignment can widen their types.
An explicit `value` declaration must remain distinct from an inferred declaration.
Keep immutable values, the AST evaluator, the existing scope store, and the existing collector.
Do not add a separate type checker, bytecode compiler, or new memory owner in this increment.

Use the declared type when reading a binding or checking a function boundary.
Compute result types for the supported expressions. Tuple projection preserves selected field names.
A broader declared type can restrict visible operations, as the pinned interpreter does.
Replace the current partial `expression_type` guesses after the relevant evaluation paths carry their result types.
Do not add a second evaluation of an expression merely to recover its type.

The main cost is a change to internal evaluator calls and value extraction.
The benefit is one place to retain type information for fields and later language features.
A table keyed by expression location would require additional lifetime and scope rules. It is not recommended.

Permitted work: integrate typed expression results, field operations, and the selected assignment forms.
The existing evaluator, scopes, collector, and browser protocol remain in use.

D9 acceptance checks:

- A tuple binding exposes its declared field names.
- An inferred assignment retains the selected expression type.
- A typed parameter or return uses its declared tuple labels.
- Projection preserves field names when the selected labels are distinct.
- A single-field projection returns the field value and field type.
- An explicit `value` binding does not acquire undeclared field operations.
- Closures, interruption, and immutable updates keep their existing ownership rules.
- The existing native, Wasm, browser, and user-exercise checks do not regress.

## D10. Optional browser display for Content

Status: confirmed on 2026-11-08.

The user selected “Approve this design” for the default-off feature and sandboxed static display.

The user requested a feature flag for HTML display in the browser.
The pinned `Content.rsc` defines static HTML and plain-text wrappers, plus server callbacks and file responses.
Before this increment, the browser REPL returned display text. It retains no runtime result handles.

Confirmed initial scope:

- Add a Cargo feature named `browser-content`. Keep it disabled by default.
- Support static `Content::html(str)` and `Content::plainText(str)` through the current native library bindings.
- Preserve the Rascal result and its normal text display.
- When the feature is enabled, add an optional structured display payload to the evaluation response.
- Render HTML in a sandboxed iframe in the transcript. Do not permit scripts or access to the REPL document.
- Display plain text as text. Do not interpret ordinary string results as HTML.
- Report unsupported operations for file responses and request callbacks until their host interfaces are designed.

This is a browser host interface decision. Rascal source semantics alone do not select it.
It changes the evaluation response and browser presentation path.
The existing worker, scope owner, and collector remain in use.
Interactive JavaScript content and Salix event callbacks require later work.


D10 implementation: static Content and the optional display payload are implemented.
Default and enabled native, Wasm, and Chromium checks pass. See [the executed Content checks](CONTENT.md#executed-checks).
The feature remains disabled by default.

D10 scope extension confirmed on 2026-11-16.
The user approved the Content-first sequence in BROWSER_ADAPTER.md with “Ok yes I agree do”.
Implement Request/Response values and interpreter-side Content callback invocation using the existing value, scope, and collector model.
Keep the static display contract. Browser handles, event transport, DOM operations, and preview lifecycle remain unselected.
This approval does not authorize a server backend or an interactive browser host.

D10 runtime extension: implemented. Request/Response values and local callbacks pass the selected JVM comparisons.
The original Counter cycles pass in Rust and Wasm. See [the runtime report](CONTENT_RUNTIME.md).

## D11. BetterRascal editor and module reload

Status: confirmed on 2026-11-08.

The user requested the BetterOCaml interface in `betterrascal/`.
The editor contains a complete module. The REPL occupies the right panel.
The user confirmed a separate module scope with preserved unrelated REPL bindings.

Use the existing CodeMirror interface, static assets, Rust parser, Wasm worker, scope store, and collector.
Before a REPL command, compare the active module source with the last successful source.
Load a changed module into a separate scope. Replace the module scope only after successful initialization.
A failed load keeps the last valid module and blocks that command.
An unchanged module does not run its initializers again.
Module code does not execute selected editor text as REPL commands.
Reset discards the interpreter session but preserves editor text. Interrupt preserves completed REPL changes.

The first increment supplies one active editor module. Imports from other editor tabs remain outside this increment.
The interface files stay in `betterrascal/` for later repository separation.
Do not initialize a nested repository or change the reference checkout.
The initial implementation does not add a bundler, a remote code service, or a new memory owner.

The load request contains the REPL source and code, plus `module: {source, code}`.
A response retains the existing evaluation fields and can add `module: {name, reloaded}`.
The module report is present only when the requested module loads successfully. A command error can still contain that report.
Diagnostics use the original complete module source and its positions.

D11 interface refinement: the user requested browser-local saves through Ctrl+S and separate toolbar downloads.
Use the existing localStorage boundary for saved editor files. Restore their saved contents after a page reload.
Do not save unsaved edits automatically or send source to a server.
The tab asterisk records changes since opening the file or saving it in browser storage.
Tab names follow the module declaration. Remove persistent helper text and the large REPL action buttons.
Keep Enter submission, Ctrl+C interruption, and the toolbar Stop action.

## D12. Salix language prerequisites

Status: confirmed on 2026-11-08.

The user approved step 1 of the Salix assessment and requested completion of all four prerequisites.
Implement generics, keyword parameters with defaults, varargs, and function dispatch.
Include switch and guarded/default function clauses needed by the assessed Salix source.
Use the confirmed AST evaluator, typed values, generalized parser, scope store, and tracing collector.
Function alternatives and constructor defaults extend existing runtime values and scope references.
No new VM, memory owner, browser event host, or general source dependency loader is selected.
The task record defines shared implementation interfaces and acceptance checks.

D12 implementation is complete for the current runtime value types. See [the prerequisite report](SALIX_PREREQUISITES.md) for checks, reference limitations, and remaining Salix work.

## D13. Workspace module dependencies

Status: confirmed on 2026-11-08.

The user approved this extension to D11.
BetterRascal supplies all open editor modules as local source records.
The interpreter loads the active module and its source dependencies into separate scopes.
A changed dependency rebuilds that group before the command runs.
A failed rebuild retains the last valid group and blocks the command.
Unrelated REPL bindings remain available. Retained closures keep their original module scopes.
The existing scope store and tracing collector retain dependency scopes.
Use pinned Rascal behavior for import visibility, initialization, cycles, and ADT extension.
No network source resolver, Java package loader, or browser event host is selected.

The request replaces `module` with `workspace: {active, modules}`.
`active` identifies the active source URI. Each module record has `source` and `code`.
The response retains the existing optional `module` status.
Native callers use `ModuleSource` records with the same source and code fields.
The shared entry point is `evaluate_workspace_with_interrupt(source, code, active_source, modules, interrupt)`.

D13 implementation: local source dependencies, separate module scopes, atomic group replacement, shared ADT definitions, and current-type reification are implemented.
See [the module and reification report](MODULES_REIFICATION.md) for reference behavior, executed checks, and remaining limits.


## D14. Real-number representation

Status: confirmed on 2026-11-13.

The current Salix source requires real signatures and reified real types.
The pinned vallang implementation uses BigDecimal values.
Literal parsing preserves the coefficient and decimal scale.
Basic arithmetic is decimal. Division uses half-up rounding with the reference precision rule.
Direct numeric equality and collection-key equality have distinct rules.

Confirmed implementation: add a Rust decimal value with a BigInt coefficient and signed decimal scale.
Use the existing integer dependency, typed results, evaluator, scopes, collector, and Wasm protocol.
Keep unsupported numeric operations explicit.
This proposal selects a value representation. Reference semantics determine observable behavior.
The user instructed “Ok continue” after this proposal on 2026-11-13.
This confirms the proposed representation. The dependent implementation can proceed.

## D15. Location-value representation

Status: confirmed on 2026-11-15.

The user authorized location support as the next Salix dependency increment.
The reference study establishes language behavior. It does not select the Rust representation.
See [the location study](LOCATIONS.md) for the reference cases and implementation scope.

Confirmed implementation: add an owned location value to the existing `Value` enum.
Store normalized decoded URI components and an optional region.
Use signed 32-bit offset, length, and line/column fields, as in the pinned value factory.
Use local Rust URI validation and encoding helpers without an additional dependency in the initial increment.
Keep the existing diagnostic location record separate.

The existing parser, typed evaluator, scopes, collector, module loader, and browser protocol remain in use.
No host resolver, filesystem access, browser URL object, URI interning store, or new memory owner is selected.

The user confirmed the representation with “other all yes memory for internal is good”.
Dependent runtime implementation can proceed.
The user also requested investigation of a browser filesystem scheme.
That host feature is separate from location-value storage. See the browser filesystem note in LOCATIONS.md.

D15 implementation: location literals, interpolation, regions, reification, selected fields and updates, equality, keys, and ordering are implemented.
Native, Wasm, and Chromium checks pass. See [the implementation report](LOCATIONS.md).
An independent OPFS worker probe passes. The interpreter filesystem interface remains unselected.

## D16. Browser filesystem backend

Status: OPFS backend confirmed on 2026-11-15. Worker IO interface unselected.

The user stated: “I agree for backed OPFS support, add it to todo”.
Use OPFS for browser-private persistent files when this backlog feature is implemented.
The proposed resource scheme is `browser:///...`.
The independent worker probe passes file write, read, reopen, and removal checks.

The user requested a backlog entry and returned to the Salix roadmap.
This confirmation does not select the synchronous interpreter's IO bridge or change editor storage.
Prepare the concrete IO interface before requesting confirmation of that interface.
No further confirmation of OPFS as the backing store is necessary.

## D17. Regex pattern backend

Status: confirmed on 2026-11-16.

App now stops at its regex route pattern. See [the regex study](REGEX.md).
The pinned interpreter uses Java regex searches with ordered capture enumeration.
The existing Rust pattern matcher can retain the search alternatives and capture bindings.

Confirmed implementation: use `regex-automata` to compile Thompson NFAs.
Execute the public NFA states in an interruptible interpreter within the existing matcher.
Keep searches lazy. Bound source size, compiled size, and transition work.
Retain the existing scope store, collector, parser, evaluator, and Wasm interface.
Regex programs remain private matcher data. Do not introduce regex runtime values or a cache.

First support App's route patterns and the selected Java-compatible subset established by reference checks.
Reject unsupported Java features and unverified compatibility cases explicitly.
Do not emulate them with different matching results.
The high-level Rust regex search API does not expose an interruption callback within a search.
The proposed state interpreter permits interruption without browser regex calls or a Java bridge.

The user confirmed this design with “yes do” after the D17 proposal.
Dependent implementation can proceed.

D17 implementation: shared-parser regex literals, selected reference-compatible NFA searches, lazy captures, interruption, and resource limits are implemented.
See [the regex report](REGEX.md) for support conditions and checks.

The user confirmed an extension to D17 on 2026-12-22. Keep the Thompson NFA
for supported regular patterns. Add bounded, interruptible Rust matching for
backreferences and lookaround. Keep the existing Rascal capture and search interfaces.

## D18. First interactive Content browser host

Status: confirmed on 2026-11-16, including a standalone launcher.

The user approved D18 with “ok I overall agree”.
The user also requires a standalone page that loads module sources and the Wasm runtime.
Use the same iframe adapter in BetterRascal and in that page.
Provide a minimal HTML example. Do not require the IDE to host an application.
See [the full specification](INTERACTIVE_CONTENT.md) and [the executed study](../experiments/browser-adapter-study/README.md).

Confirmed first targets: the unchanged `counterWebApp()` in BetterRascal and in a standalone page through Content callbacks.
Use an independent, default-off `browser-salix` feature.
Keep D10's static iframe contract and feature unchanged.

Confirmed ownership: retain one active Content attachment in a detached session scope.
Make that scope a root of the existing collector.
Use an opaque token distinct from ScopeId, Content.id, and Salix handler IDs.
Remove the host root on close, replacement, successful module-group replacement, reset, or preview failure.
Ordinary REPL and module references retain their values under the existing collector rules.

Confirmed transport: opt-in Content capture during evaluation, plus one `content_request` Wasm export.
Reuse the current worker and transport buffers.
Invoke typed callbacks and use the current JSON writer. Do not construct Rascal source from browser input.
Keep one Wasm operation active at a time.

Confirmed browser boundary: an opaque iframe with a bundled, nonce-authorized bootstrap and a MessageChannel.
Do not execute application scripts. Preserve the pinned body patch and queued-event rules for the supported subset.
Begin with Counter clicks and empty command/subscription lists. Reject unsupported effects explicitly.
The specification defines reload, failure, interruption, and disposal behavior.

These confirmed choices add a host root, a public operation interface, and an interactive frame permission.
Implementation can proceed. The capability study remains separate from the production adapter.

D18 implementation: the selected callback root, host operation API, isolated frame, and both launchers are implemented.
The original Counter passes `0 → 10 → 7` in BetterRascal and the standalone page.
See [the implementation results](INTERACTIVE_CONTENT.md#implementation-results) and [the minimal standalone launcher](../examples/standalone/README.md).
The first host still rejects unsupported effects. General Salix compatibility is not established.

D18 extension on 2026-11-17: plain QL uses table and input elements, value/checked properties,
and targetValue decoding through the same worker, iframe, and Content operations.
Queued values and stale handlers follow the pinned client. No new host interface or script permission is added.

D18 change on 2026-12-28: an error in an event does not stop the application. The user requested this
("Is there a way to just ignore these error and continue ?"). `REPLContentServer.serve` also keeps the
application after an error of its callback. Salix stores the model, the view, and the event handlers only
after a complete event, so the next event starts from the last valid state. The host shows the error, because
an event without an effect and without a message is difficult to understand. An interruption, a resource
limit, and a response that the host cannot encode still stop the application.

## D19. Project files and module loading on demand

Status: confirmed on 2026-11-17.
The user stated “Ok I agree”.
Bundle standard-library source with the runtime. Fetch external libraries and project modules on demand.
See [the concrete source-loading proposal](MODULE_SOURCE_LOADING.md).
The user requested discussion of a classic project layout and loading only required modules.
The current standalone module source strings are interpreted at runtime. They are not compiled into Wasm.

Propose explicit source roots and file paths derived from module names.
Fetch source in the worker. Let Rust report missing sources during graph preparation before effects.
Keep the synchronous evaluator, existing scope ownership, and atomic group publication.
Replace the standalone source bundle with module files. Preserve editor-buffer source input.
The user confirmed this source-loading interface. Implementation can proceed.

D19 implementation: standard sources are bundled, external sources load through configured roots,
and module_prepare exposes effect-free dependency preparation. Both standalone examples use project files.
See [the loader report](MODULE_SOURCE_LOADING.md) for tests and limits.

## D20. Native operations in source modules

Status: confirmed on 2026-11-17.
The user stated “Yes I agree” after the D20 explanation.

See [the concrete binding proposal](SOURCE_NATIVE_BINDINGS.md).
The next SpaceTime blocker is the Java-backed `Graph.shortestPathPair` declaration.
Keep the graph alias and ordinary Rascal functions in the original source module.
Map selected standard-library native declarations to fixed Rust operations.
Use ordinary function scopes, generic binding, return checks, and collection.
No general FFI or host interface is selected by this proposal.
The source-module binding path is confirmed. Implementation can proceed.

D20 implementation: the source-module native binding path is implemented for `Graph.shortestPathPair`.
The graph alias and ordinary functions execute from the original source.
See [the implementation report](SOURCE_NATIVE_BINDINGS.md#implementation-and-results) for comparisons and limits.

## SpaceTime memoization deferral

Confirmed by the user on 2026-11-17.
Remove `@memo=maximumSize(16)` from `skeletonPositions` in the prepared copy of
`spacetime::view::Layout`. Keep the sibling source unchanged.
Defer bounded memoization support as future performance work.
This approval applies to this example adaptation. It does not make `@memo` an inert tag.
Caching can change observable behavior when a function has effects.
Record the original source hash and the prepared source hash in the dependency report.

## D21. Project resources from a server

Status: confirmed. The user stated “Yes I agree on design”.
The SpaceTime source group loads after private type declarations are accepted.
Application construction requires location input for parsing `tax.myql`.
See [the concrete resource proposal](PROJECT_RESOURCES.md).
The user questioned eager preload and requested a route similar to module loading.
The earlier snapshot proposal is withdrawn. No approval of that proposal was received.
Use configured project URI roots backed by on-demand HTTP reads.
A separate IO worker serves synchronous Wasm host requests through shared memory.
Keep the current evaluation stack while IO waits. Do not replay evaluation to fetch a resource.
The initial confirmation included static directory indexes for listings and metadata.
The later saved-image scope reduction defers those operations; start with file reads only.
Run an independent browser capability probe before production integration.
OPFS, writes, binary images, and widget assets remain separate work.
The user confirmed this IO boundary, which D16 left open. Implementation can proceed after the independent capability probe.
Project roots can be relative to the launcher URL, so deployment host and port do not enter Rascal source.
The user subsequently removed the saved-image view from the prepared example.
Directory enumeration is no longer required for its initial rendering.

## SpaceTime saved-image deferral

Confirmed by the user: remove saved-image features for now. Their Wasm design will change.
Remove the controls, message variants and handlers, model fields, Image datatype,
image-directory arguments, and listing helpers from the prepared SpaceTime example.
Keep the sibling source unchanged. Keep trace history, replay, drafts, and text state editing.
Record adapted source hashes and compare boot and initialization with the pinned JVM.
D21 now starts with on-demand file reads and location-based parsing.
Directory listing, directory indexes, file metadata, and binary image persistence are deferred.
OPFS remains approved future work. No replacement persistence design is selected here.

D21 capability result: the independent Chromium probe passes nine checks, including coordinator verification.
It demonstrates the two-worker channel, cancellation, and preservation of the caller stack in JavaScript.
Rust/Wasm host-import integration remains untested and unimplemented.
See [the probe report](../experiments/project-resources/README.md).

D21 implementation: configured project reads, the synchronous Wasm import, separate result buffer,
the two-worker browser bridge, and the native provider interface are implemented.
The JVM study has 28 cases; 25 match in native/Wasm and three remain explicit unsupported cases.
Actual Chromium passes 23 resource checks. SpaceTime reads tax.myql over HTTP and creates Content.
Its boot callback passes the selected inherited/imported dispatch path.
The later [stack increment](EVALUATOR_STACK.md) also permits boot and initialization.
See [the dispatch report](IMPORTED_DISPATCH.md) and [the resource report](PROJECT_RESOURCES.md#production-verification).
Directory operations, OPFS, writes, and binary persistence remain deferred.

D19 preparation correction during D21 verification: collect all currently discoverable missing modules per pass.
Deduplicate shared missing names. Preserve pure preparation and execute initialization once after source completion.
This is an implementation correction within D19. It adds no parser or source cache.
The complete SpaceTime HTTP module/resource check now passes construction, boot, and initialization after the stack follow-up.


## Evaluator stack follow-up

The user requested work on the 32-call limit after its explanation.
The implementation reduces stack reservations within the existing recursive AST evaluator.
It retains a finite call guard and sets the shared call/default limit to 64.
It does not select a new heap evaluation stack architecture.
SpaceTime requires 48 call levels for the selected boot and initialization requests.
See [the investigation and checks](EVALUATOR_STACK.md).

## D22. Salix application scripts and assets

Status: confirmed on 2026-11-18. The user stated “ok yes I agree” after the revised architecture explanation.
The earlier fixed-widget proposal remains withdrawn.
The user requires Salix applications to supply CSS and JavaScript, including widget code.
Do not carry the initial Counter host's application-script prohibition into the permanent host design.
See [the revised direction and open constraints](SPACETIME_FRAME.md).
The confirmed design retains the isolated frame and Wasm callback interface.
It executes the application document and original Salix client with a transport adapter.
Implement application document execution, the original Salix client, and the callback transport inside the opaque frame.
Use configured asset URLs and normal browser loading. Verify script order, CORS, pause, errors, and disposal before release.
The fixed-widget prototype is evidence for rendering and event behavior only.
Its source markers and prepared Cyto/View rewrites are not selected for production.

## D23. Parsed module reuse and shared runtime values

Status: confirmed on 2026-11-18.
The user approved the changes proposed in PERFORMANCE.md and requested native first-answer time comparable to the JVM.

Reuse parsed module headers and ASTs within a session, keyed by source URI and exact source text.
Reuse these parsed modules during dependency preparation and final loading.
Keep dynamic user grammar loading, source diagnostics, transactional reloads, and cooperative interruption.
Use shared immutable storage for nested runtime values. Copy the changed container or path during updates.
Preserve Rascal equality, value semantics, retained closures, and the session scope collector.
After these changes, reduce parser continuation hashing and prefix copying within the shared parser engine.
Measure the selected native, Wasm, and pinned JVM cases after each increment.
This approval does not promise a speedup factor. The requested performance target remains a checkable requirement.

D23 implementation checkpoint: module/header cache, shared value payloads, interned prefixes, and integer-state hashing are implemented.
The final selected first-answer medians are 85.8 ms in native release Rust and 82.4 ms in the pinned JVM.
Browser startup falls from 63 seconds to 7.25 seconds in the measured fresh-context flow.
All 540 native tests, both Wasm suites, stack checks, and selected browser checks pass.
The final Content replies still match the JVM. See PERFORMANCE.md for scope and remaining costs.

D23 library follow-up: the user requested imported upstream benchmarks and measured native library improvements.
The existing default List/Set sort now uses stable merge sort instead of insertion sort.
This implementation change uses the confirmed native library path. It introduces no new binding architecture.
User-defined comparator sorting remains unchanged.
All 15 timed cases pass on native, Wasm, and JVM. Two additional cases retain explicit coverage diagnostics.
See [the benchmark report](UPSTREAM_BENCHMARKS.md).
Module metadata sharing remains a proposal. This follow-up does not implement it.

## D24. Shared module metadata

Status: confirmed on 2026-11-18. The user stated “ok do module metadata thing”.
This approves the metadata sharing proposal in PROFILING_TOOLS.md.
Use the existing shared storage for module metadata tables and grammar environments.
Function calls share metadata. A declaration copies a shared table before mutation.
Preserve private type visibility, dynamic grammars, retained closures, transactional reloads, and REPL bindings.
Do not change the module source protocol or native binding interface.
Measure callback latency and metadata copy costs after this change.

D24 implementation checkpoint: metadata table sharing is implemented.
The selected native first-answer median falls from 85.2 ms to 36.8 ms in three fresh processes.
The new JVM median is 75.7 ms. The selected actual browser callback falls from 88.1 ms to 47.1 ms.
All 543 distinct native tests, both Wasm suites, and selected actual browser checks pass.
Retained functions preserve their aliases and constructor defaults across reloads.
A failed initializer preserves the last valid metadata group.
All seven native replies and five browser event replies still match the pinned JVM records.
Startup and peak parser memory remain separate targets. See MODULE_METADATA.md for evidence and limitations.

## D25. Prepared concrete pattern reuse

Status: confirmed on 2026-11-18. The user stated “ok go” after the ordered performance proposal.
Reuse successful concrete pattern preparations within a session.
Use the actual shared grammar snapshot, source object and span, and resolved outer/hole types as the key.
Snapshot identity is conservative: equivalent snapshots can miss, but changed snapshots cannot reuse stale patterns.
Keep at most 256 entries with FIFO eviction. Reset clears the cache.
Keep old grammar snapshots alive only while retained closures or bounded cache entries require them.
Never cache errors or interrupted preparations. Check interruption on hits.
Bind current match values on each use. Do not cache concrete expression results or captured variable values.
Preserve dynamic grammars, type specialization, reload transactions, source diagnostics, and closure behavior.
After this change, measure fixed built-in schema reuse and the remaining temporary type costs.

## D26. Fixed built-in schema reuse

Status: confirmed on 2026-11-18 by the user's “ok go” to the ordered performance proposal.
Build the fixed reification schema definitions once through `OnceLock` and borrow that table for read-only lookup.
Clone the table when a session or module needs a mutable type store.
The table contains fixed built-in definitions only. It does not cache user declarations or module bindings.
Preserve constructor visibility, imported overloads, session isolation, reloads, and reset behavior.
Measure this change separately from D25. No new dependency or public API is required.

D25/D26 implementation checkpoint: both changes are implemented.
The selected native first-answer median changes from 36.81 ms to 26.98 ms with pattern reuse, then to 18.19 ms with fixed-schema reuse.
The selected browser first callback changes from 47.09 ms to 36.72 ms, then to 28.48 ms.
All 547 native tests, both Wasm suites, and selected actual browser checks pass.
Pinned JVM reply comparisons remain successful. See PATTERN_SCHEMA_PERFORMANCE.md for evidence and limits.
The new profiles identify temporary type/signature construction as the next main candidate.

## D27. Avoid temporary call and value types

Status: confirmed on 2026-11-18. The user stated “ok go” to the next type-construction performance step.
Borrow existing call arguments and signature types while checking them.
Allocate packed arguments only when varargs or generic renaming require owned values.
Preserve open caller parameter renaming, reverse-order generic inference, and return-type restoration.
Avoid constructing temporary nominal types and single-function signatures only to compare them.
Preserve function overlap rules, exact type equality, nested missing-value checks, and native static signature checks.
Do not add a type cache, type interning, or a new type representation in this increment.
Measure the selected native and browser callbacks and compare their results to the pinned JVM.

D27 implementation checkpoint: borrowed call preparation and direct type checks are implemented.
Closed return checks also borrow their declaration type until an owned result is required.
Overload normalization remains active even when no parameter bindings are present.
The selected native first-answer median changes from 17.85 ms to 16.44 ms in fresh three-process batches.
The final selected browser callbacks take 23–26 ms.
All 551 native tests, both Wasm suites, new valid reference cases, and selected browser/JVM reply comparisons pass.
See BORROWED_TYPE_CHECKS.md for implementation boundaries, measurements, and limitations.

## D28. Private runtime packages and separate BetterRascal repository

Status: confirmed on 2026-11-19. The user approved private GitHub repositories, optional libraries, local packaging, file moves, commits, and removal of reference submodules after use.
Use `../BetterRascal` for the IDE. It consumes a built runtime directory rather than compiling a parent Rust checkout.
Produce a private runtime archive without npm publication.
The runtime directory contains the Wasm binary, flat browser modules, an entry module, a manifest, and notices.
Bundle the pinned standard-library source files in the Rust source repository.
Provide Salix and SpaceTime in optional library directories with Rascal sources, assets, manifests, and notices.
Applications select module, asset, and project roots from those packs. Their sources remain loaded on demand.
The default IDE build includes no optional library pack.
Keep existing comparison records and minimal required fixtures. Reference checkouts must not be production build dependencies.
Remove the original submodule worktrees and Git links after their required files and provenance are preserved and checks pass.
Create local commits in both repositories. Do not create remotes, push, or publish.

D28 packaging checkpoint: the runtime SDK and optional Salix/SpaceTime archives build from owned sources.
The extracted runtime passes Chromium checks for module loading, runtime grammar use, and preserved interrupt context.
All 551 native tests and 2,353 Wasm checks pass with the owned source paths.
Counter, plain QL, and seven SpaceTime browser checks pass after the source move.
The three clean reference submodules and their Git links are removed.
The IDE now has a separate source repository. Pages isolation remains pending.

## D29. Grammar playground example

Status: confirmed on 2026-11-26. The user selected these three items:

1. Add the playground as a new example of the runtime website in this repository. Do not add it to BetterRascal.
2. Convert parse trees to the playground JSON format with a Rascal helper module. Do not add a Rust export or change the Wasm response.
3. Do not include `implode` or `allowAmbiguity` in the first version. Implement `implode` next.

The page sends a workspace with the user grammar module and the helper module.
The helper prints the JSON tree. The page reads it from the evaluation output.
The JSON format is a page format. It is not a runtime interface.
A Rust tree export remains possible when the REPL inspection in GRAMMAR_REPL.md needs it.
See [the playground record](GRAMMAR_PLAYGROUND.md).

## D30. Grammar playground syntax colors

Status: confirmed on 2026-11-26. The user selected these two items:

1. Use CodeMirror 6 for the playground editors.
   Use the CodeMirror versions that the BetterRascal lock file pins.
   This repository contains the bundle source and the built bundle. The site build does not run npm.
2. Color both editors from parse trees with the rascal-lsp category rules.
   The program uses the user grammar. The grammar uses the bundled official Rascal grammar.

Reference: rascal-lsp `SemanticTokenizer.java` at revision `90af8b8e9`.
A production `@category` tag sets a category. Children without their own category inherit it.
A literal with only identifier characters or `-` becomes a keyword when no parent category applies.
TextMate grammars are not used. They need a regular-expression engine in the browser and do not cover user languages.

## Parse forest implementation

The user requested ambiguity support on 2026-11-27, after the playground decisions D29 and D30.
The forest converter replaces the earlier unambiguous converter. It follows the pinned reference flatteners.
`PreparedGrammar::parse` takes parse options and returns a failure with an optional Ambiguity payload.
No parser backend, host interface, scope owner, or cache decision changed.
`parser(...)` values keep their single reified grammar. Their keyword options remain unsupported.
See experiments/ambiguity/README.md for reference evidence and limits.

## GitHub Pages isolation deployment note

Status: requirement recorded on 2026-11-19. The user confirmed that the Pages site and deployed assets may be public.
The current runtime requires cross-origin isolation and SharedArrayBuffer for interruption and synchronous resource reads.
GitHub Pages cannot configure the required COOP/COEP response headers directly.
A service worker that supplies isolation headers is a deployment candidate. Its first-load reload and worker/iframe/resource behavior still require verification.
Recording this candidate does not mark it implemented or authorize an unverified Pages deployment.
A host with configurable headers can serve the packaged application now.

## Project license

Confirmed on 2026-11-19. The user selected MIT for the original code in the runtime and BetterRascal repositories.
Keep upstream licenses and notices for copied libraries, sources, and assets.
Include the MIT license in the runtime SDK and IDE distribution.
This selection does not change the license of the SpaceTime source snapshot.

## GitHub Pages isolation implementation

Confirmed on 2026-11-19. The user observed the deployed SharedArrayBuffer error and requested isolation support.
BetterRascal registers a service worker within its own deployment directory.
The worker supplies COOP and COEP headers for same-origin responses. It uses network responses without an offline cache.
The first unisolated visit reloads once after the worker takes control. Startup waits before creating an editor session.
An already isolated host starts directly. Worker updates do not force a running REPL to reload.
Verify the repository URL prefix, first visits, reloads, worker execution, interruption, resources, and Content frames before deployment.

The Pages server check passes first and repeat visits, worker updates, interruption, lazy module loading, project resource reads, and a Salix Counter frame.
Runtime 0.1.1 adds anonymous CORS defaults for application scripts and stylesheets. Explicit crossorigin attributes remain unchanged.
All 2,353 Wasm checks, the extracted SDK check, and 12 application document checks pass for this release.

## Checker feasibility study

Requested on 2026-11-19. The user selected the existing Rascal checker as a substantial language-coverage target.
The study uses the pinned Rascal checker and TypePal 0.17.3. It records static dependencies, bounded production-API probes, and JVM comparison cases.
This request authorizes the feasibility study. It does not select a new checker adapter, native service policy, runtime API, or editor integration.
See CHECKER_FEASIBILITY.md for measured results and recommended increments.

## Chained assignment

Confirmed on 2026-11-19. The user approved the next checker-coverage increment: chained assignment.
Follow the pinned Rascal Statement.Assignment evaluation order and assignable result values.
Use the existing statement-expression representation for an assignment on the right side.
Keep assignment as a statement, rather than adding assignment to general expressions.
Compare compound/default assignment, receiver results, side effects, failure state, and source locations with the pinned evaluator.
Rerun the unchanged checker after implementation and record its next preparation frontier.

Implementation checkpoint: chained assignment uses the existing statement-expression path.
All 555 native tests and 2,393 Wasm checks pass. All 36 selected JVM cases pass.
The extracted SDK passes chained assignment in Chromium.
The unchanged checker now stops at the unsupported `bootstrapParser` tag after parsing its source.
See CHAINED_ASSIGNMENT.md for the comparison scope and the recorded parser range difference.

## SpaceTime DSL gallery and UUID randomness

Requested on 2026-11-19. The user paused checker work and requested tabs for QL, Kata, Logo, SSLogo, and Meta Logo.
Use the existing standalone launcher and Content iframe host. Each tab has an independent application.
Start an application on its first tab visit. Preserve it when the user selects another tab.
Meta Logo uses the upstream `spacetime2` function with Logo's contract.
Retain the approved removal of saved-image persistence and the layout memo annotation.

Confirmed on 2026-11-19. The user approved a fixed `random_bytes` host function for UUID generation.
Browser workers use `crypto.getRandomValues`. Native Rust uses the operating system's random source.
Rust constructs UUID locations. This is a fixed standard-library binding, not a general FFI.

Confirmed on 2026-11-20. The user approved qualified HTML helper calls in the gallery's prepared Logo copies.
Qualify the identical HTML/SVG helpers `class`, `min`, and `max` with `salix::HTML::`.
Keep the owned library snapshots unchanged. Keep general ambiguous import ordering explicitly unsupported.

Confirmed on 2026-11-20. The user approved a 96-call evaluator guard for Meta Logo.
Keep the recursive evaluator. Check native stack limits, Wasm execution, interruption, and recovery.
The temporary native sample reached 67 calls and a stack span of about 474 KB.
This sample is not a worst-case bound.

The 96-call guard passes 162 selected observations in release Rust on a 2 MiB thread stack.
It passes the same 162 observations in Wasm with the existing stack allocation.
The observations include interruption, limit diagnostics, retained captures, and session recovery.
Unoptimized debug Rust exceeds a 2 MiB thread stack in nested collection, loop-block, and closure recursion.
The debug checks pass with a 4 MiB thread stack. The native debug regression uses that explicit allocation.
See experiments/evaluator-stack/results/dsl-96-* for the measured scope.

The supplied loading animation uses initial HTML and local CSS and JavaScript.
Standalone launchers remove it after the Content frame becomes ready, or after startup fails.
Gallery panels each own one overlay. BetterRascal owns local copies for initial IDE startup.
Reduced-motion mode removes the overlay without animation. Hidden panels do not delay completion.
Content readiness deadlines count visible time because browsers can suspend hidden iframe rendering.

QL branch-edit checkpoint, 2026-11-20: `List.getOneFrom` and `Set.getOneFrom` use the existing entropy host.
They select a random member and throw the reference empty-collection exceptions. No host ABI changed.
Typed formal binding repeats static matching in declaration order, as the pinned interpreter does.
This preserves open caller parameters when a QL draft is committed.
The browser check now covers selecting a past QL state, changing its source, and committing its aligned draft.

## Runtime GitHub Pages site

Confirmed on 2026-11-20. The user selected a separate site in the runtime repository.
Its home page explains browser execution and includes a small REPL.
The Examples menu links to one SpaceTime DSL gallery page. BetterRascal keeps its own repository and site.
Use the existing SDK and the checked isolation service worker. Keep URLs relative to the Pages project directory.
The workflow builds from this repository's owned sources and publishes the static site.

## Coverage refresh and checker milestone

Confirmed on 2026-11-22. The user requested a fresh language exercise and checker assessment.
Consolidate the current plan after measuring the results.
Set the next checker milestone: parse a small module with the official Rascal grammar and compare its public tree with the pinned JVM.
This task records the milestone. It does not select a checker service adapter or add editor diagnostics.


Implementation started after the user's request to continue the Module-tree milestone.
The source loader retains the pinned interpreter's bootstrap flag on the defining module scope.
It propagates through extensions, not imports. Scope retention preserves the flag after reload.
Ordinary `ParseTree.parse` remains independent of that flag.
At the metadata checkpoint, concrete parsing in flagged scopes remained unsupported until the fixed Rascal grammar path became available.
This is a measured implementation limit, not a selected change to Rascal semantics.
See experiments/official-module-trees/bootstrap-report.md for source and JVM evidence.
The shared parser engine, public UPTR tree target, and explicit module-source architecture remain unchanged.

The fixed Module-tree milestone completed on 2026-11-23.
All 14 pinned corpus observations match native Rust, Wasm, Chromium, and Firefox.
Ordinary Rascal code can receive, match, and inspect the official Module trees.
This result uses explicit module sources and the existing shared engine.
At milestone completion, the fixed bootstrap path for concrete expressions and patterns was the next coverage direction.
No checker service adapter or editor architecture was selected.
See experiments/official-module-trees/module-completion.md for the bounded evidence.

The user confirmed implementation of that path on 2026-11-23.
Selected bootstrap quotations and patterns now use the bundled official grammar through the existing shared engine.
The session owns the lazy fixed grammar data in its concrete-pattern cache. Reset clears that data.
The runtime keeps fixed grammar data separate from visible dynamic grammar data.
Ordinary explicit parsing and user grammar declarations retain their existing behavior.
No parser backend, host ABI, checker adapter, or global cache was added.
See experiments/official-module-trees/bootstrap-concrete-report.md for the executed comparisons and remaining limits.

## Benchmark services

The user requested Benchmark support on 2026-11-23.
The native implementation uses the existing D20 registry and unchanged source helpers.
Known JVM-only services remain explicit runtime errors. They do not block source import.
Native CPU clocks measure the current thread. They do not substitute elapsed time for CPU time.
The selected implementation and reference evidence are in experiments/benchmark-library/README.md.

Browser clock extension status: confirmed by the user on 2026-11-23.
Add two fixed host clocks: Unix milliseconds and monotonic elapsed time.
The browser host uses Date.now() and performance.now().
CPU clocks, JVM heap statistics, heap dumps, and forced GC remain unsupported in Wasm.
Both imports return f64 milliseconds. Rust converts monotonic milliseconds to integer nanoseconds.
The reported unit does not imply nanosecond measurement precision.

## Headless Monitor implementation

The user requested the next checker dependency on 2026-11-23.
Monitor uses the existing D20 fixed binding registry and the pinned NullRascalMonitor behavior.
The runtime discards progress events. It returns zero from jobEnd and retains the declared void result of jobIsCancelled.
The source helpers remain unchanged. Existing cooperative interruption checks still apply.
No new monitor protocol, ownership model, host interface, or progress UI was selected.
See experiments/monitor-library/README.md for the semantic evidence and checks.

## Reflective parser implementation

The user requested the next checker increment on 2026-11-23.
Selected Reflective bindings reuse the approved fixed grammar, resource reader, and D20 native registry.
Parsing returns the public tree without evaluating module declarations.
The existing qualified-type table now also registers closed module syntax types.
No new parser backend, host interface, ownership model, or checker adapter was selected.
Other Reflective operations remain explicit unsupported calls.
See experiments/reflective-library/README.md for the reduced test-module boundary and original dependency blockers.

## Memo cache ownership

Confirmed by the user on 2026-11-23.
The session owns memo caches with weak links to their function owners.
The scope collector traces cached arguments and results only for reachable owners.
It removes unreachable caches. Reset clears all caches.
Retained functions keep their cache after reload. New function instances have separate caches.
Expiration uses the existing monotonic clock. No new host interface is selected.

Implementation uses the existing Scopes owner and collector entry points.
A least-recently-used queue enforces configured capacity. Idle expiration uses whole monotonic seconds.
JVM soft-reference behavior and Caffeine admission policy are not reproduced.
The bounded survival order is not an API guarantee. Exact backend eviction parity remains outside the verified cases.
See experiments/memo/README.md for the pinned comparisons and collector checks.
The earlier SpaceTime annotation-removal adaptation remains until a separate application checkpoint.

## Datetime scalar implementation

The user requested the next checker increment on 2026-11-23.
Datetime uses the existing primitive type, value, parser, field, and reification paths.
Date values retain calendar components. Timestamp values retain a numeric timezone offset.
Comparison operators and collection-key equality remain separate, as in the pinned interpreter.
No host default timezone is assumed for floating timestamp input. That input remains explicitly unsupported.
No host interface or ownership decision changed.
See experiments/datetime/README.md for reference observations and remaining limits.

## Inline typed parsing implementation

The user requested the next checker increment on 2026-11-23.
Inline parsing reuses the approved parser, defining module scopes, fixed bootstrap grammar, and resource reader.
The operand executes once before target type resolution, as in the pinned Expression.AsType implementation.
The shared concrete grammar selector also serves inline parsing. No new cache or parser backend is added.
No host interface, scope ownership, or architecture decision changed.
Ambiguous input remains explicitly rejected. This is a recorded limit, not full AsType parity.
See experiments/inline-parsing/README.md for reference evidence and checks.

## Multiple-index relation selection implementation

The user requested the next checker increment on 2026-11-23.
Subscript expressions now retain an ordered list of indices. Assignment targets remain unchanged.
The implementation extends the existing typed relation selection and projection paths.
Scalar, set, and wildcard selection follow the pinned Expression.Subscript and relation result implementations.
No parser backend, host interface, scope owner, or architecture decision changed.
See experiments/relation-selection/README.md for reference checks and explicit limits.

## Separated concrete hole implementation

The user requested this next checker increment on 2026-11-23.
Separated star and plus holes use the existing syntax symbol, quotation, and pattern paths.
Parameterized scalar holes use existing grammar templates and bounded parameter expansion.
Closed instances remain distinct from templates when quotation preparation inserts hole productions.
List captures use the declared regular production, as in the pinned ConcreteListVariablePattern.
No parser backend, host interface, module scope, or cache ownership decision changed.
See experiments/separated-holes/README.md for the selected reference comparisons and limits.

## Rational-number representation

Status: confirmed by the user.

Use `num-rational` with the existing BigInt type for finite rational values.
The pinned interpreter also has zero-denominator values.
Handle those cases explicitly before invoking finite arithmetic.
Use the existing evaluator, typed results, collector, and Wasm protocol.
See [the rational comparisons](../experiments/rational/README.md).

## D31. Session-local memory filesystem for checker tests

Status: confirmed by the user.

Use the Rascal `memory:` scheme for the first end-to-end checker test.
The session owns the test source files, directories, modification times, and
temporary checker output, including any `.tpl` files it produces. Reset clears
this filesystem. The test works without browser filesystem permissions,
server directory listings, or persistent storage.

Use the pinned JVM behavior to verify the IO operations and checker results.
The reference cases cover valid and invalid modules and record the source range
of the type error. The binary file format and checker timing support are separate
implementation questions.
[Memory-backed reference cases](../experiments/checker-feasibility/checker-memory-jvm.json)

## D32. Browser checker timing

Status: confirmed by the user.

Generate a browser copy of the pinned checker for the feasibility study.
Use `getNanoTime` for the checker's elapsed-time log. Remove the unused CPU
timer in the module save path. Use the original sources for the native and
JVM comparisons. These changes apply only to the checker's timing code.
Wasm still reports that per-thread CPU timing is unavailable through Benchmark.

## D33. Module-scoped datatype keyword defaults

Status: confirmed by the user.

Store datatype keyword defaults on the existing module scopes. Evaluate the
defaults in the module that declares them. When a module extends another
module, copy the defaults into the extending scope.
The existing import and closure references keep the relevant scopes alive.
Use JVM comparisons for private helpers, keyword dependencies, and extension
state.

## D34. First small-module checker milestone

Status: confirmed by the user.

Use the pinned `rascalTModelComponent` to check the two memory-backed modules.
Supply official parse trees. Use the original checker source in native Rust
and the timing copy from D32 in Wasm. Compare the error list and source range
with the pinned JVM.

Defer the full `check` driver and binary `.tpl` persistence. Both solver
cases pass with the production limit of eight active try statements.

## D35. Import order on resolved function candidates

Status: confirmed by the user for implementation and measurement.

Keep the import-order flag on each resolved candidate. The candidate
shares its function declaration with the defining scope. Preserve
candidate order, matching, and the diagnostic for uncertain import order.
Keep the existing function identity and memo ownership for calls that
can run. Compare dispatch behavior and measure the four-module checker
case before and after the change.

## D36. Optional BetterRascal checker

Status: confirmed by the user.

Ship the pinned browser checker as an optional asset in the runtime SDK.
BetterRascal starts a separate interpreter worker on the first browser save
after the user enables type checking. Reuse the worker for later saves.
Show progress and diagnostics for the saved source in the editor.
Use the checker component from D34. Defer the full driver and `.tpl` files.

## D37. JVM-compatible type model files

Status: confirmed by the user.

Implement the JVM Vallang binary value format in Rust. Use the existing
`ValueIO` API and resource interfaces for `.tpl` files. Verify reads with
the JVM's standard-library models, and verify writes by reading a saved
user module's model in the JVM. Use the pinned model version checks.
This work extends the checker milestone in D34 and D36.

Package standard-library models with the optional checker SDK. Use models
whose source matches the SDK source. Load them on demand. Allow an explicit
output location in the checker adapter. Use `memory:` for model writes.

## D38. Build-time checker parsing experiment

Status: confirmed by the user for a native comparison.

Use the existing Rust parser to prepare declarations for the bundled checker.
Load those declarations in a fresh native process and run the normal module
loader and checker. Record startup time, memory, and artifact size. Compare the
diagnostics and source ranges with source loading in the same native build.
Check the source URI and exact text before using prepared declarations.
This experiment leaves SDK packaging and the browser worker as they are.
Follow the native results before selecting an SDK artifact.

## D39. Active try limit for the checker

Status: superseded by D68. Confirmed by the user. Browser and stack checks passed.

Raise the limit from eight to 16 active `try` statements after verification.
The wrong-argument checker case reaches the current limit in TypePal.
Keep cooperative interruption, the function-call limit, and session recovery.
Verify a run at the new limit and a resource diagnostic at the next level.

Native Rust and Wasm reached 16 active try statements at 95 calls. Both
rejected the 17th try with a resource diagnostic and supported later
evaluation. The BetterRascal browser test reports the JVM diagnostic and
selects the invalid string argument.

## D40. Reuse grammar definitions during checker startup

Status: confirmed by the user for the experiment and for module-loader reuse.

Count how often a module group requests the same grammar definitions. In the
trial, reuse a successful result only within the current group load. Compare
the complete ordered declarations and their defining modules and dependencies.
Check a grammar edit and compare checker diagnostics with the control run.
Use the result to assess build-time preparation. Keep the SDK and browser
worker outside this trial.

The experiment found 41 uses of one grammar input. Reuse reduced native
startup from 29.62 s to 19.75 s when loading source. With prepared module
declarations, it reduced startup from 9.50 s to 1.07 s.
[Grammar reuse results](CHECKER_PREPARED_STARTUP.md#grammar-reuse-results)

The user approved module-loader reuse after the experiment. Share successful
definitions within one module-group load. Use the complete ordered declaration
text, defining modules, and dependency lists as the key. Start with an empty
cache on each load.

## D41. Type hover for saved editor sources

Status: confirmed by the user.

Return inferred types with the diagnostics from the existing saved-module
check. Use TypePal's physical source ranges, prefer specialized facts,
and use the Rascal checker's type formatter. Include types for checked local
sources. The editor shows the smallest matching range under the pointer.
It discards ranges when the editor source differs from the checked source.
Hover reads the saved result and sends no new checker request.

## D42. Definition navigation for saved workspace modules

Status: confirmed by the user.

Add TypePal's use-to-definition links to the saved-module checker response.
Use physical source ranges for both ends of each link. Include links between
workspace files in the checked snapshot. The editor uses the current saved
result for Ctrl+click and Cmd+click. It opens the target tab and selects the
definition range. If the checker gives several targets, the editor shows a
choice. Discard a link when either editor buffer differs from its checked source.

## D43. Local SDK release command

Status: confirmed by the user.

Run the release from committed runtime and BetterRascal sources in temporary
Git worktrees. Build the checker SDK and test it with BetterRascal before the
first push. Publish the tested archive and verify its hash before pushing the
BetterRascal pin. Keep the release state in the local Git directory so the same
command can complete a partial release. Dry runs inspect the repositories and
show the plan.

## D44. Rascal reference revision 01991b1c25

Status: confirmed by the user on 2026-12-01.

Move the pinned Rascal reference from `92135ec11c531a9d92697ba4ea158f16a496d119`
to `01991b1c25ea380044ce082eac799ac8ab44cccc` (upstream `main`, 189 commits later). The new revision uses
TypePal 0.17.4 and vallang 1.1.2.

- Origin: fetch the reference from `https://github.com/usethesource/rascal`.
  The fork `jbdoderlein/rascal` does not contain the new revision.
- Type models: no release contains the new checker. Build the standard-library
  `.tpl` files with the pinned checker on the JVM and package those files.
  They replace the models from the released `0.43.0-RC21` jar.
- Fixtures: run every JVM comparison again at the new revision. Record each
  changed observation. Follow the new reference behavior.

Reasons: the checker merges imported type models in a fixed order (#3014,
workaround for #2934), computes overload types once per type (#2992, #3000),
and writes smaller type models with shared values (#2976). Other changes fix
module names and definition targets (#2979, #3004, #2977, #2955).

Result on 2026-12-01:

- `stdlib/`: 11 files changed upstream. The snapshot had no local edits.
- Runtime changes that follow the new reference:
  - `shortestPathPair` accepts an empty graph (#3005).
  - `writeBinaryValueFile` accepts `optimizeSharing`. This writer emits no
    reference windows. A JVM file written with sharing reads correctly.
  - A map lookup with a type-parameter key uses the parameter bound, as
    vallang `comparable` does (`MapResult.subscript`). The new checker calls
    `analysis::graphs::Graph::order`, which needs this.
- The browser checker copy qualifies the new overload filters (see
  PACKAGING.md), as approved for identical inherited helpers on 2026-11-20.
- JVM runners: 75 of 101 pass at the new revision. The other 26 also fail at
  the old revision in a fresh worktree. They need the `salix-core` checkout,
  generated inputs, or arguments. Their records are unchanged.
- The type models are 34.7 MB for 188 modules (38.5 MB for 181 before).
  The SDK archive is 37.6 MB (41.4 MB before). A small check takes the same
  time (about 18.7 s natively). Most of it is checker startup.
- The native suite has three failing tests: `salix_diff`, `type_subtype`, and
  `value_io`. They fail on `origin/main` too.

## D45. Dr Ambiguity demo page

Status: confirmed by the user on 2026-12-03.

Publish Dr Ambiguity as a site example at `examples/drambiguity/`, linked from the home page.

- Source: vendor `https://github.com/cwi-swat/drambiguity` at
  `a165d2339842d38ae7eebfa7cf69733ba01d943b` into `libraries/drambiguity/`, with its
  BSD-2-Clause license and a `provenance.json` (origin, revision, SHA-256 hashes).
  The user selected the upstream repository. Its `src/` equals the fork revision that the
  native probe ran without bypasses.
- Assets: `DrAmbiguity.rsc` loads Bootstrap, jQuery, and Popper from CDN URLs. The library
  contains these files with their MIT licenses. `library.json` and the page `assetRoots` map
  the CDN URLs to them, as the SpaceTime library does for Cytoscape. The page requests no
  external files.
- Page: `examples/drambiguity/` with an entry module, built by `scripts/build-standalone.py`.
  `scripts/build-site.py` publishes it on the shared packaged runtime, as the SpaceTime gallery.

Reasons: Dr Ambiguity runs unchanged since DA-29. A vendored snapshot keeps the site build
independent of sibling checkouts and CDNs, and follows the Salix and SpaceTime libraries.

Result on 2026-12-03: `tests/drambiguity.cjs` (standalone) and `tests/site.cjs` (site, with
service worker isolation) pass in Chromium. The page starts in about 6.5 s. All four tabs render.
Format and Commit work.

## D46. Downloads from application frames

Status: confirmed by the user on 2026-12-03.

Add `allow-downloads` to the sandbox of the interactive Content frame:
`sandbox="allow-scripts allow-downloads"`. The frame keeps its opaque origin and has no
`allow-same-origin`, `allow-modals`, or `allow-popups` permission.

Reason: Salix `downloadTextFile` creates a link with a `download` attribute in the
application document. Chromium blocks that download in a frame without `allow-downloads`.
Dr Ambiguity File > Save uses it through `salix::util::SaveLoad`.

Alternatives not selected: a relay through the host page (changes the owned `salix.js`
client and the host bridge), and no downloads (Save has no effect).

## D47. Release checks in GitHub Actions

Status: confirmed by the user on 2026-12-08.

The workflow `.github/workflows/release-checks.yml` starts on each pushed `v*` tag
and on a manual request. It has two jobs:

- The native release test suite: `cargo test --locked --release --no-fail-fast`.
- The upstream Rascal test comparison for the groups basic, concrete, functionality,
  library, and modules. It uses the recorded JVM baselines at the pinned revision.
  It does not run the JVM. The job writes a coverage table to the job summary and
  uploads the native results.

The workflow reports results. It does not stop a release, because
`scripts/release-sdk.py` publishes the release after it pushes the tag.

Alternatives not selected: a release gate in `release-sdk.py` that waits for a green
run before it tags (slower releases), and a run on each push to `main` (more Actions
minutes on a private repository).

## D48. Property tests with random arguments

Status: confirmed by the user on 2026-12-09.

Run Rascal tests that have parameters, as the JVM `TestEvaluator` and `QuickCheck` do.

- Generator: port vallang 1.1.2 `Type.randomValue`, `RandomUtil`, and
  `TypeFactory.randomType` into the runtime crate. The generator uses the session
  type store for data types, aliases, and type parameters. It uses a seeded
  SplitMix64 generator in the crate. No new dependency.
- API: one public session method runs a property test with a seed. It reads `@tries`
  (default 500), `@maxDepth` (default 5), `@maxWidth` (default 5), and `@expected`.
- No shrinking. A failure reports the seed and the failing arguments. JVM shrinking
  changes only the failure message.
- Comparison: pass or fail only. The JVM probe records the property test results.
  A test whose JVM result is not stable has a separate status and is not a failure.

Alternatives not selected: generation in the test runner through printed literals
(no access to aliases and data types), and a port of the shrinking loop.

## D49. Deploy the runtime site for each SDK release

Status: confirmed by the user on 2026-12-09.

The Pages workflow `.github/workflows/pages.yml` starts on each pushed `v*` tag and on
a manual request. A push to `main` does not deploy the site. `scripts/release-sdk.py`
pushes `main` and the release tag in one atomic push, so the release checks (D47) and
the deployment start together. The site builds the runtime from the tagged commit.

The `github-pages` environment had a branch rule for `main` only. A tag rule for `v*`
lets the tag runs deploy. A manual run from `main` can still deploy.

## D50. Missing standard-library functions in the Rust modules

Status: confirmed by the user on 2026-12-09 (choice "Rust now, migrate later").

The runtime implements `List`, `Set`, `Map`, `Type`, `IO`, `String`, `Boolean`, `Node`,
and `lang::json::IO` in Rust (`modules::native_module`). It does not load their `.rsc` source.
Thus a function that the source writes in Rascal is missing until it is written in Rust.

Add the missing functions that the upstream tests call to these Rust modules.
This includes the functions that the source writes in Rascal, for example `isSorted`,
`group`, `classify`, `comparable`, and `equivalent`.
Follow the pinned Rascal source and its Java class for each function.
Check each function with the upstream test modules that call it.

Loading these modules from source and binding only their `java` functions (the D20 path)
is a later, separate decision. It is not approved by this entry.

## D51. Coverage and code size in the release checks

Status: confirmed by the user on 2026-12-09 ("Job summary only" and
"Java without generated AST").

The Rascal JVM CI measures Java line coverage with JaCoCo and uploads it to Codecov
(`.github/workflows/build.yaml` and `pom.xml` in the Rascal repository).
The release checks (D47) get two report jobs:

- `coverage` runs the native tests and the five upstream groups under `cargo llvm-cov`.
  It writes the total and the per-file line coverage of the runtime to the job summary,
  and uploads `lcov.info` as an artifact. Files under `tests/` and `examples/` are excluded.
  No external service and no token. Test failures do not stop the report: the other jobs
  judge the test results.
- `code-size` runs `scripts/sloc-report.py`. It counts the Rust code lines of `src/` and of
  `tests/` and `examples/` with cloc. It compares `src/` with the stored count of the pinned
  JVM: Java under `src/org/rascalmpl` without the generated `ast/` package
  (`experiments/sloc/jvm-<revision>.json`).
  After a change of the Rascal pin, record the count again with
  `scripts/sloc-report.py --record references/rascal`.

## D52. IO functions, charsets, and the tmp scheme

Status: confirmed by the user on 2026-12-09 ("Session memory" and
"Defer, report unsupported").

This batch continues D50 for the `IO` module.
The file functions operate on the session memory file system. Their behavior follows
`Prelude.java` and the `org.rascalmpl.unicode` package of the pinned interpreter.
Writing adds the byte order mark that `UnicodeOutputStreamWriter` adds.
Reading with an inferred charset follows `UnicodeInputStreamReader` and `UnicodeDetector`.

- `tmp:///` files are stored in the session memory file system, in a root separate from
  `memory://`. They last until the session resets.
  `resolveLocation(|tmp:///x|)` returns `|tmp:///x|`. The JVM returns a `file:///` path in
  the host temp folder. The runtime has no host file system, so this difference is documented.
- The `file:///` scheme, `watch`, `registerLocations`, `unregisterLocations`, and
  `findResources` report `UnsupportedOperation`. They need a host file system, asynchronous
  events, or a class path. They are a later, separate decision.

Implementation:

- `src/unicode.rs` has the charsets. The project resource reads (`ParseTree.parse` of a
  location, `readTextValueFile`, and `util::Reflective`) use the same decoder. This replaces
  the earlier UTF-8-only decoder.
- `src/session/io_library.rs` has the IO functions. It replaces `resource_call` in
  `src/session/resources.rs`.
- `src/session/memory_fs.rs` stores a creation time for each entry and keeps a separate
  root for each scheme and authority.

## D53. JSON reader and writer parity

Status: confirmed by the user on 2026-12-09 ("First declared").

This batch continues D50 for `lang::json::IO`.
The reader follows `JsonValueReader` and the writer follows `JsonValueWriter` of the
pinned interpreter. `readJSON` and `writeJSON` use the session file system of D52.

The pinned reader is lenient also when `lenient=false`, because it reads through the
lenient Gson reader. The reader models the Gson token rules in `src/json_cursor.rs`
and replaces the strict `serde_json` decoder.

Decision: when the expected data type has several constructors, the reader reads a JSON
object with the first declared constructor. The JVM uses an arbitrary one: the first element of
a hash set, with a warning. `Datatype::order` records the declaration order.
For the `json-parse-adt` reference case, the JVM chose `item` and the reader chooses `leaf`.

Other documented differences:

- A datetime string without a zone letter, and a written date-only value, use UTC.
  The JVM uses the time zone of the host.
- The datetime parser supports the letters `y M d H k h m s S Z X`.
  Other letters give `UnsupportedOperation`.
- The error offset is the character offset. The JVM offset comes from the internal
  Gson buffer and can be one smaller.

Implementation:

- `src/json_cursor.rs`: tokens, positions, and the JSON path.
- `src/session/json_reader.rs`: the typed reader, null inference, and origins.
- `src/session/json_library.rs`: the options and the writer.
- `src/datetime_format.rs`: `parse` for `dateTimeFormat`.
- `src/session/math_library.rs`: `util::Math::fitDouble`, which `JSONIOTests` uses.
  It follows `Math.fitDouble`: the result is `BigDecimal.valueOf` of the double value.

Results: the upstream comparison passes 5,930 of 6,512 tests. The library group gains
26 tests and no group loses a test. `JSONIOTests::dealWithNull` still fails, because it
reads the module variable `defaultJSONNULLValues` and native modules cannot export
variables. That needs a separate decision.

See [the JSON support record](JSON_LIBRARY.md).

## D54. Native file access

Status: confirmed by the user. The user selected native `file:///` access
for project execution and JVM comparisons.

Native hosts enable file access explicitly with
`Session::set_native_file_access(true)`. The host grants trusted Rascal
code the process's OS file permissions. Each session starts with this
setting disabled. Reset preserves the host setting.
The same backend resolves `cwd:///` against the process working directory,
as in the reference `CWDURIResolver`.

The native backend uses `std::fs`. It shares byte reads, encoding,
source ranges, and Rascal error handling with the session file backend.
The browser continues to use the existing session and project providers.
`project://` remains a separate read-only interface for configured roots.

This increment covers reads, writes, appends, directory creation, listing
and removal, file and directory checks, and timestamps. Native directory
listing sorts names. Reads retain the existing resource byte limit.
Native filesystem watches, access probes, and file copy and rename
are separate increments.

## D55. Native project launcher

Status: confirmed by the user. Run trusted Rascal projects from their root
with the native interpreter.

Read source roots and the optional entry point from `META-INF/RASCAL.MF`.
Use the POM's top-level `artifactId` for the project name if the manifest
has no name. Accept explicit local source roots for external libraries.
The launcher does not run Maven, resolve Maven dependencies, or start a JVM.

Use the existing session module preparation API to find missing imports.
Read their sources before running any initializers. Use the existing
resource provider for `project://` and enable D54 for `file:///`.
Pass arguments after `--` as a single `list[str]` argument to the entry
function. The browser has separate launch and resource configuration.

The user also requested a `rascal` command and an Arch Linux package.
`rascal FILE.rsc ARGS...` runs a single Rascal module from disk.
Pass all arguments after the filename to the entry function `main`.
Use the bundled standard library. Project metadata and local import roots
apply only to `rascal run`. The Arch recipe builds from the local checkout.

`rascal run` accepts a positional module name.
When the argument list is empty, the launcher selects an exported
zero-parameter alternative if present. It initializes the module once.

The user confirmed that bare `rascal` opens a native REPL. Keep one
interpreter session until the user exits. Use Rustyline for editing and
session history. Use the existing parser to detect incomplete input.
Reuse the native project source roots and the session interruption callback.

## D56. Compressed session streams

Status: confirmed by the user.

Reuse the session file store for compressed bytes. Support gzip, bzip2,
xz, and Zstandard streams in native Rust and Wasm. Use `flate2` and
`ruzstd` for gzip and Zstandard. Use the Rust backends of `bzip2` and
`lzma-rust2` for bzip2 and xz.

## D57. Source datatypes with built-in names

Status: confirmed by the user.

Give a source datatype a module-qualified identity if its name matches a
built-in datatype that the module does not import. Keep its source name
available in the declaring module. Resolve imported types with the existing
module scope rules. A single imported source datatype supplies the unqualified
name. A qualified built-in name, such as `ParseTree::Symbol`, still selects
the built-in type.

## D58. Prepared checker modules in the SDK

Status: confirmed by the user on 2026-12-23.

Parse the checker workspace at package time with the same source revision as
the Wasm build. Ship the parsed modules as `checker/modules.prepared`
(gzip-compressed JSON). The browser worker loads this file before the first
evaluation. The runtime uses a prepared module only if the source URI and the
hash of the source text match. It rejects a file from a different runtime
version. The workspace still supplies all source text for diagnostics.

This follows the D38 and D40 experiments. The same request approves browser
measurements, interpreter optimization of imported function lookup and pattern
preparation, and then a new assessment of a Rust checker.

## D59. Element assignment changes a collection in place

Status: confirmed by the user on 2026-12-23.

`m[k] = v` and `xs[i] = v` on a plain variable change the collection without a
copy. Compound operators such as `+=` are included. The statement releases the
reference of the variable before the change. A collection that another value
also holds is still copied.

Use this path only if the variable holds the collection that the statement read,
and the new element matches the declared element type. Run all checks that can
fail before the release. In all other cases, use the normal assignment path.

The pinned interpreter gets the same effect from persistent maps
(`Assignable.java`, `IMap.put`). D65 adds indexed maps and sets.

## D60. Agent setup and local checks

Status: confirmed by the user on 2026-12-23.

`.claude/settings.json` blocks Git commands that discard uncommitted work.
These rules apply to Claude Code only. They match command text, so they are not
a full protection.

`scripts/check.sh` runs the format check and Clippy with warnings as errors.
It does not run tests. Select tests as [the test strategy](TESTING.md) says.

`AGENTS.md` lists the commands. Agents search this file and the other long
documents for their task. They do not read all of them first.

## D61. Library model paths

Status: confirmed by the user on 2026-12-23 ("no need to show me for this, do the fix").

The prebuilt library type models record source paths of the build machine. A
browser session has no such files.

- The packaging step replaces each `file:` location in the library sources with a
  `stdlib:///` location (`examples/relocate_models.rs`). Another `file:` location
  stops the step.
- The rewrite changes location records in the binary data only. Shared values stay
  shared.
- `exists`, `isFile`, and `isDirectory` answer for `stdlib:///` from the embedded
  library sources. `stdlib:///` is the scheme that this interpreter already uses
  for those sources.


## D62. Left-recursive list rules

Status: confirmed by the user on 2026-12-24 ("yes, make all list rules
left-recursive and adapt error recovery").

A right-recursive list rule makes parse nodes for each run from item `i` to item
`j`. Memory grows with the square of the list length.

- The interpreter lowers each `+`, `*`, `{X sep}+`, and `{X sep}*` list to a
  left-recursive helper rule. The number of nodes grows with the list length.
- The user grammar and the shape of parse trees do not change.
- Error recovery changes to work with these rules.

## D63. Compiled grammar cache

Status: confirmed by the user on 2026-12-24 ("if handle correctly yes cache the
grammar"). This replaces the D8 rule against a grammar cache.

One check of a small module compiled the whole Rascal grammar 312 times, once
for each concrete syntax pattern.

- The session keeps the compiled grammars of one set of grammar definitions, and
  of its extensions for syntax holes. Other definitions replace them.
- The definitions are immutable and shared. The cache compares their address, so
  a changed grammar never uses an old entry.
- A syntax hole adds a rule to the compiled grammar. The rule exists only while
  the parser reads that pattern.
- If a program loads the pinned `lang::rascal::syntax::Rascal`, that grammar is
  also the fixed Rascal grammar.
- A resolved pattern is valid only for the type tables that it was resolved with.
- Reified types and parser functions still own their definitions (D8).

## D64. Early release of scopes

Status: confirmed by the user on 2026-12-24 ("if tests pass and it allow to gain
more perf go for it").

The collector runs after a command. One command can check a whole program, and it
kept all its scopes until the end.

- The scope store counts captures. Each function value and each constructor that
  keeps a scope adds one.
- A block, call, case, or iteration releases its scope at its end if the count
  did not change since the scope was made.
- Otherwise, the scope stays until the collector runs, as before.
- Code that makes a value with a scope identifier must call `Scopes::capture`.

## D65. Hash index in sets and maps

Status: confirmed by the user on 2026-12-24 ("good for me").

- A set or a map with 32 or more elements makes a hash index at its first
  search. An addition extends the index. Another change removes it.
- Elements keep their insertion order. The index finds candidates, and
  `Value::equal` decides.
- The hash reads a limited part of a value. Equal values have equal hashes.

## D66. Interned datatype and constructor names

Status: confirmed by the user on 2026-12-24 ("yes if you want"). The user
confirmed the extension to variable names on 2026-12-25 ("Ok i confirm both").

- Datatype and constructor names in values refer to one table in the process. A
  copy of a value does not copy its names.
- The table is never emptied. It grows with the number of different names, not
  with the number of values.
- Names of declared types, aliases, and tuple fields in types use the same table.
- Names of variables, functions, and labels in the syntax tree and in scopes use
  the same table. A scope compares the address of a name, not its text.
- Names of untyped nodes are ordinary strings, because a program can compute them.
- Names of type parameters are ordinary strings, because each call generates new
  ones.

## D67. Resolved patterns in the syntax tree

Status: confirmed by the user on 2026-12-25 ("Ok i confirm both").

- A pattern in the syntax tree keeps its resolved form. A match does not resolve
  type names, constructors, and literals again.
- An entry belongs to one module scope. A module that extends another module uses
  the same syntax tree with other declarations.
- An entry is valid only for the type tables and the module declarations that it
  was resolved with.
- An entry is not valid if a local scope binds a name of the pattern. The evaluator
  then resolves the pattern at each match, as before.
- A pattern with string interpolation or with a variable in a regular expression
  has no entry.
- A collection with 8 or more items remembers one type that all items match. A
  change removes the type, except for an added item that also matches.

## D68. One stack guard for recursion

Status: confirmed by the user on 2026-12-25 and implemented. It replaces D39 and
the limit of 96 calls.

- The evaluator measures the stack that an evaluation uses. It does not count
  calls, `try` statements, or visits.
- After 1.5 MiB in a native build or 1 MiB in a Wasm build, it returns a
  `ResourceLimit` diagnostic. The session stays usable.
- A Wasm build has a linear stack of 2 MiB. It was 1 MiB.
- The counters rejected nine of nine library modules in the checker. SDK 0.1.22
  also permitted recursion that used the complete Wasm stack. The trap stopped
  the runtime.
- The limit depends on the code of the evaluator. A later version can permit a
  different number of calls.
- [Measurements](EVALUATOR_STACK.md#stack-guard)

## D69. Compiler from Rascal modules to Rust source

Status: confirmed by the user on 2026-12-25 ("I agree"). The user approved an
experiment first, and a complete implementation if the results were good.

- The compiler reads Rascal modules and writes Rust source. A build with the
  variable `RASCAL_COMPILED` links this source with the interpreter.
- A linked module replaces the interpreted functions of a module only if the text
  of the module is identical. An edited module is interpreted.
- Compiled and interpreted functions call each other through the same function
  values. An overload set can contain both.
- Compiled code calls the operations of the evaluator. The compiler does not
  implement the semantics a second time.
- A construct without a direct translation runs in the evaluator. If that is not
  possible, the complete function is interpreted. The compiler reports the reason.
- Compiled code depends on names that `extend` or an import can add. The runtime
  tests these assumptions at each call. If one is false, it interprets the call.
- The browser cannot compile a module, because a build needs the Rust compiler.
  Each set of compiled modules is a different binary.
- [Method, tests, and measurements](../experiments/compiler/README.md)

## D70. Standalone compiled programs

Status: the rule for untranslated constructs is confirmed by the user on
2026-12-25 ("ok i agree with the rule"). The shared variables and the order of work
are confirmed on the same day ("ok"). The optimization options are confirmed on
2026-12-27 ("ok speed for native, small size for wasm. Or maybe a parameter like gcc").

- The compiler gets a second mode. It makes one executable from a module with a
  `main` function. The linked mode of D69 does not change.
- A standalone program does not contain the AST evaluator. It contains the
  compiled code and the parts of the runtime library that it uses.
- If a construct has no translation, the standalone mode reports an error with
  its location. It does not include the evaluator.
- A program that uses its own syntax definitions contains the grammar parser.
- The standalone mode rejects a program that evaluates Rascal code from text.
- Both modes: a variable that a closure shares with its function lives in a runtime
  scope. All other local variables stay in Rust.
- The order of work is: shared variables; an error for each untranslated construct;
  module variables, defaults, and the call of `main`; static tables in place of module
  loading; direct calls of library functions.
- `-O3` selects speed and `-Os` selects small size. The default is `-O3` for a native
  program and `-Os` for Wasm.
- A later target, requested by the user on 2026-12-27, is a Salix application as one small
  compiled Wasm file. The example is `state-studio` with the Maven plugin.

## D71. Compiled Salix application as one Wasm file

Status: confirmed by the user on 2026-12-27 ("yes for 1 2 and 3") and implemented. The three points are: the
replacement of only the Wasm file, the checkout as the source of the runtime for the Maven
plugin, and a build that stops at a rejected construct.

- Keep the JavaScript host, the application frame, and the asset files. Replace only the Wasm
  file. The compiled file has the same buffers and the same JSON answers as the interpreter.
- Project files and CSS stay separate files. The Wasm file contains the runtime, the library,
  the application, and the grammars.
- The compiler adds a function with the expression at the end of the application module. The
  expression can thus use the private declarations and the imports of the module, and no position
  in the module changes. The user confirmed this on 2026-12-28 ("ok on all 4 decision you can do
  it"). It replaces the separate entry module of the first version.
- `repl_evaluate` starts the application once, and keeps the `Content` value and the session.
  It rejects an expression that is different from the compiled expression.
  `content_request` calls the callback, as it does in the interpreter.
- The compiled file has no module loader. The page gives no entry module and no module roots.
  The worker requires the two module exports only if the page asks for module loading.
- The interrupt flag and the stack guard stay. There is no new time limit. After a Rust panic,
  the application stops and the page shows an error.
- The Maven plugin gets an optional compiled mode. The interpreter stays the default. The
  compiled mode uses `-Os`. A parameter names a checkout of this repository at the revision of
  the plugin. The machine of the developer needs Rust and the target `wasm32-unknown-unknown`.
- If the compiler rejects a construct, the Maven build stops and shows the locations. It does
  not use the interpreter in its place.

## D72. Maven plugin for web applications

Status: confirmed by the user on 2026-12-25 and implemented.

- The plugin adds a web application to the build of a JVM Rascal project. The JVM project configuration stays.
- A Rascal script on the JVM reads the application modules and reports the differences from rascal-wasm.
  The user selected JVM Rascal for this step. Rascal can parse its own source, and new rules are Rascal functions.
- The build does not execute the application.
- Problems are Maven warnings. A problem that prevents startup also prevents the application output.
  The `strict` option stops the build.
- The interpreter supplies the list of supported library modules and functions. A comparison of source files is not
  sufficient, because Rust modules replace some library modules.
- The plugin is installed locally. A public repository is a pending choice.
- The `serve` goal supplies the packaged site with the required headers. Automatic rebuild is a later increment.

Alternatives not selected: the Wasm runtime on the JVM (Chicory), and the native `rascal` program.
See [the plugin documentation](MAVEN_PLUGIN.md).

## D73. Standalone checker

Status: confirmed by the user on 2026-12-28 for the SDK ("ok on all 4 decision you can do it", "we
should package checker as compiled in betterrascal"). The location of the type models for a native
program is pending.

The pinned checker compiles without the evaluator. See
[the experiment](../experiments/compiler/checker/README.md).

- **Use in the SDK.** `package.py --checker` adds the compiled checker `checker/checker.wasm`. The
  checker sources and the prepared modules for the interpreter stay in the SDK. The compiler is an
  addition: it does not remove or replace a capability of the interpreter, and the checker is also
  a test for the interpreter. The manifest has `checker` for the interpreter and `compiledChecker`
  for the compiled file.
- **Use in BetterRascal.** BetterRascal uses the compiled checker. In Chromium, the first result comes
  28 to 47 % sooner, and the next checks of large modules need 37 to 41 % less time. The download is
  9 % smaller after gzip.
- **Interface.** The file is a compiled Salix application (D71). A `Content` request gives the entry
  module as the path and the module texts as the parameters. The last line of the output is the
  JSON report. There is no dedicated export.
- **Texts of library modules.** The checker parses the text of some library modules. The program
  contains the texts of the modules that have a type model (`RASCAL_TEXTS`).
- **Type models of a native program.** Pending. The experiment reads them from the working
  directory. Recommendation: a command option for the location.

## D74. Free lists for small blocks in Wasm

Status: confirmed by the user on 2026-12-28 ("ok on all 4 decision you can do it").

`src/allocator.rs` keeps free lists for blocks of up to 256 bytes in front of the allocator of the
Rust library. It exists only in a Wasm module with one thread, and it contains `unsafe` code. An
event of a compiled Salix application needs 6 to 9 % less time, and a repeated check needs 3 to 5 %
less. The files grow by less than 0.1 %.

## D75. Manual compiler checks in GitHub Actions

Status: requested by the user on 2026-12-28 ("maybe we could add a github action (for now make it
manual only) to check ?").

The Rascal project tests its compiler in these places (observed on 2026-12-28):

| Place | Start | Content |
| --- | --- | --- |
| `rascal`, `build.yaml`, job `compiler-tests` | Each push | The tests in `lang/rascalcore/check/tests`, and a type check of the standard library |
| `rascal-core-big-tests`, `run-compiler-test.yml` | Manual | Translate Rascal and its tests to Java, compile the Java code, and run the tests |
| `rascal-core-big-tests`, `run-integration-test.yml` | Manual | Type check 18 projects, again after a change, and the packager |

`.github/workflows/compiler-checks.yml` starts only on a manual request. Each job compares compiled
code with the interpreter:

| Job | Content | Related Rascal check |
| --- | --- | --- |
| Compiled library | The upstream tests and the native tests, with and without the compiled library | `run-compiler-test.yml` |
| Compiled Rascal checker | The compiled checker on the modules in the tests of the Rascal checker | `compiler-tests` |
| Compiled programs and applications | Language constructs, standalone programs, and Salix applications, native and Wasm | None |

The checker job reads the checker files from the last SDK release, so it does not build Rascal with
Maven. The comparison with 18 projects has no equivalent here.
