# SpaceTime QL execution report

Updated: 2026-11-17.
Target and commands: [the example](../../examples/spacetime-ql/README.md).

## Application observations

`run.py` prepares the source group and executes both the original JVM entry and the adapted entry.
Both entries complete seven steps: imports, factory, callback boot, boot body, and initialization JSON.
The adapted entry loads the generated module files. Its project resolver supplies only `tax.myql`.
Saved-image controls, handlers, model fields, and file helpers are removed from that copy.
The original sibling project is unchanged.

The adapted boot page has 5367 characters and the initial JSON has 4955 characters.
The original boot page has 5667 characters. The original image listing depends on its project files.
[The comparison](reference-comparison.json) records the expected different UI replies,
absence of saved-image controls, and the same 33 collected and loaded modules for the adapted entry.
Boot HTML and initialization JSON equality with the original are no longer acceptance criteria.
This comparison does not cover user events or edited QL source.

The current [native](native-results.json) and [Wasm](wasm-results.json) factory values match.
Both read tax.myql through D21 and construct Content. Their interruption checkpoint counts can differ by provider.
The [native Content requests](content-native-results.json) and [Wasm Content requests](content-wasm-results.json)
create the same preview and pass the selected `newHole(vbool())` dispatch and subtype checks.
Boot and initialization now pass after [reduced evaluator stack use](../../docs/EVALUATOR_STACK.md).
The selected replies match the pinned JVM after comparison accounts for unordered maps and sets.
See [the dispatch report](../../docs/IMPORTED_DISPATCH.md).
The [actual browser check](resource-browser-results.json) loads external module files and tax.myql over HTTP,
constructs the same application, and completes boot and initialization. No application frame is mounted.
[D21](../../docs/PROJECT_RESOURCES.md) is implemented and supplies the original project input without source adaptation.
The prepared Layout omits its memo annotation. VM, App, View, and the entry omit saved-image persistence.
Source adaptations and hashes are recorded by preparation. The sibling source is unchanged.
Memoization and a new Wasm persistence design remain future work.
The graph native binding and relation closure are implemented.
The interpreter now passes the earlier module extension and grammar requirements.
It also accepts SpaceTime's `@description` documentation tags and map composition.
Selected native ValueIO and Relation bindings remove the next two library declaration failures.
Each workspace probe has a limit of 150 million interruption checkpoints.
The Wasm run uses the freshly built `browser-salix` runtime from `web/`.

[The browser probe](browser-results.json) passes actual recorded JVM replies to the current frame validator.
Chromium 157 rejects `data-st-toggle` and disposes the recorded attachment.
This probe is a host capability check. It is not a working Wasm SpaceTime application.
Application scripts and external graph assets do not execute.

## Implemented independent language fix

`src/session.rs` now resolves visible ADT-qualified constructor values before module-qualified values.
It uses existing constructor declarations and their defining scopes.
This supports the open `Msg` constructor values used by SpaceTime VM and App.
It also corrects the native Request, Response, and Content return-type namespaces.
No module source interface or value ownership interface changed.

Executed checks:

- Ten focused constructor tests passed.
- Six Content tests, seven Content runtime tests, and seven module dependency tests passed.
- All 56 recorded JVM constructor observations passed.
- Fourteen new Wasm constructor checks passed.
- The existing default Wasm smoke suite passed 2293 checks.
- Python compilation, scoped Rust formatting, and `git diff --check` passed.

The existing Content test and smoke assertion changed where ADT lookup now reaches the correct member namespace.
The [constructor report](qualified/README.md) records the reference evidence and remaining limits.
Qualified patterns and general source helper-function namespaces are not added by this change.
`qualified/wasm.cjs` records the coordinator's additional Wasm checks.

## Grammar study

All twenty [retained grammar checks](grammar-snapshot/results.json) pass in the pinned JVM.
They establish additive declarations and retained old parser definitions.
They use Boolean results for comparisons with unordered values.
The source-location equality cases use a reified type stored in a `value` binding.
They do not establish equality for all statically typed concrete trees.
[D8](../../docs/GRAMMAR_VALUE_DESIGN.md) is confirmed. The selected runtime implementation now supports plain QL.

## Files and limits

Source preparation: `examples/spacetime-ql/prepare.py` and its README.
Generic native workspace probe: `examples/workspace_probe.rs`.
Execution probes and results: this directory.
Runtime change: `src/session.rs`.
Focused tests: `tests/qualified_constructors.rs`.
Updated expectations: `tests/content.rs` and `scripts/repl-wasm-smoke.cjs`.
Decision and status documents link to this target.

The sibling SpaceTime project and reference submodule revisions remain unchanged.
Its two pre-existing untracked Polyglot paths remain present.
Generated source bundles are ignored local output.
The source and browser audits identify further requirements. They are not additional executed failures.
No working browser QL result, project resource bridge, or graph-widget implementation is claimed.

## Current dependency increment

The [composition cases](composition/cases.json) contain 19 JVM observations.
The native test and the production Wasm check pass these observations.
They cover documentation tags, map direction, operator precedence and associativity,
set relation deduplication, list relation order and duplicates, empty operands,
numeric key distinction, and rejected operand types and arities.
Set and map results use Rascal equality rather than display order.
Function composition remains unsupported.
Error kinds and command source URIs are checked. Exact JVM error spans are not claimed.

Run `python3 experiments/spacetime-ql/composition/run.py`,
`cargo test --release --test composition`, and
`node experiments/spacetime-ql/composition/wasm.cjs` after building the runtime.
The full runner retains the original and reduced JVM initialization checks.
No reference module or sibling SpaceTime source was changed.

Composition increment regression checks: 500 native tests passed in 59 suites, including the empty doc-test suite.
The production Wasm passed 2322 terminal checks and 1603 BetterRascal checks.
The [check summary](dependency-checks.json) records these counts and the remaining application failures.
The interrupted-enumerator test now measures its baseline before it sets the interruption threshold.
It still checks preserved writes and scope cleanup. The added grammar rule changed parser checkpoint counts.
The BetterRascal runtime artifact is updated. No public interpreter or browser interface changed.

## ValueIO and Relation increment

The [text reader](../../docs/VALUE_IO.md) passes 56 JVM, native, and Wasm observations.
The [Relation subset](../../docs/RELATION_LIBRARY.md) passes 33 JVM, native, and Wasm observations.
Additional checks cover retained constructor defaults, schema mismatch rejection, interruption,
resource limits, reset, import visibility, and explicit unsupported file operations.
The text reader does not evaluate input code.

The final runtime passes 507 native tests in 61 suites, including doc-tests,
2322 terminal Wasm checks, and 1603 BetterRascal Wasm checks.
Native and Wasm report the same transitive-closure failure in Graph at offset 5591.
Both original and reduced JVM entries still pass seven initialization steps.
Their boot HTML and initial JSON remain equal. The collected source group now has 33 modules;
ValueIO and Relation use native facades.

Runtime additions: `src/text_value.rs`, `src/session/value_io.rs`, and `src/session/relation_library.rs`.
The existing module registry, dispatcher, and RuntimeException schema supply the new bindings.
`ListRelation.carrier` dispatch now checks that its module is imported.
Tests: `tests/value_io.rs`, `tests/relation_library.rs`, and the two linked experiment directories.
No public API, transport, resource bridge, widget interface, or reference revision changed.
That increment still rejected the graph closure expression; the later closure increment resolves it. No running SpaceTime application is claimed.

## Relation closure increment

Transitive and reflexive transitive closure pass 37 pinned JVM observations in native Rust and Wasm.
See [the closure report](../../docs/RELATION_CLOSURE.md) for list order, types, parser behavior, and limits.
The final runtime passes 510 native tests in 62 suites, 2323 terminal Wasm checks,
and 1603 BetterRascal Wasm checks. Native and Wasm report the same next failure:
the Java-backed `Graph.shortestPathPair` declaration at offset 6281.
The original and reduced JVM initialization comparisons still pass.

Runtime files: `src/command.rs`, `src/session.rs`, and `src/session/relations.rs`.
Checks: `tests/relation_closure.rs`, the new parser unit test, and `experiments/relation-closure/`.
The earlier arithmetic parser test now brackets a negative multiplication operand because the JVM
reports the unbracketed expression as ambiguous. `1+` now reports its closure type error;
`1/` checks incomplete-input behavior. The language-exercise adapter uses a one-million-checkpoint limit
in native Rust and Wasm. Its fixture and expected supported cases are unchanged.

No public API or ownership interface changed. BetterRascal's runtime artifact is updated.
[D20](../../docs/SOURCE_NATIVE_BINDINGS.md) proposes a source-module native binding path for the next blocker.
D20 was confirmed and implemented in the next increment. General FFI, project resources, and the graph widget remain separate work.

## D20 source-module native binding increment

The original Graph module now loads its alias and ordinary Rascal functions.
Its shortest-path declaration selects a fixed Rust body through the normal typed function frame.
The [D20 report](../../docs/SOURCE_NATIVE_BINDINGS.md) records 27 passing JVM/native/Wasm observations,
including ordinary graph functions and the pinned empty-input exception.
Unknown mappings and invalid signatures block reload before that module's globals execute.
Retained native functions and source wrappers keep their defining scopes after replacement.
Native Rust and Wasm also pass interruption and reset checks.

The runtime passes 515 native tests in 63 suites, including doc-tests.
Both original and reduced JVM entries still pass seven initialization steps with equal boot HTML and initial JSON.
Native and Wasm now stop at `@memo=maximumSize(16)` in Layout, offset 7337.
The recorded-reply browser probe still rejects `data-st-toggle`.
This is not a running SpaceTime application.

Runtime additions: `src/standard_native.rs` and `src/session/native_functions.rs`.
The command reader, ordinary function builder, and RuntimeException schema supply the integration.
Failed source-function dispatch now throws the structured `CallFailed` value required by the reference cases.
Tests and fixtures are in `tests/source_native.rs` and `experiments/source-native/`.
A separate JVM function-type inspection timed out; it is recorded as unresolved in that experiment.
No general FFI, resource backend, browser permission, or public transport change is added.

## D21 file-read integration

The pinned JVM study passes 28 resource cases. Native and Wasm match 25 and explicitly reject three unsupported cases.
Five native resource tests and 23 actual Chromium checks pass. The complete native suite passes 524 tests.
The browser checks verify no preload, relative roots, fresh reads, Unicode/BOM handling, chunked transfer,
HTTP errors, limits, cancellation, retained session state, Content callback reads, worker failure, and disposal.
The SpaceTime factory now succeeds with the original tax.myql project URI.
The next integration requirement is the frame interface for layout controls, the graph widget, and assets.

The earlier initialization counts and D20 checkpoint below are historical results for those increments.
See [the current resource report](../../docs/PROJECT_RESOURCES.md) for the ABI and limits.

The combined HTTP test fetches 25 external source modules and the single tax.myql resource.
Batched missing-source discovery reduces its observed cold test from exceeding 180 seconds to about 68 seconds.
This is not a controlled benchmark. Startup performance remains future work.
