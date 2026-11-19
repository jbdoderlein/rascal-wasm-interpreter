# SpaceTime QL dependencies

Updated: 2026-11-18.
Target: `spacetime::demo::ql::Env::QLSpaceTimeApp()`.
The user selected this target after the plain QL checks passed.
General FFI remains future work.

## Current result

The generated entry retains the first-level SpaceTime contract, VM, trace, replay,
holes, grammar, and view. It removes the separate nested application.
The user also removed saved-image persistence from the prepared browser copy.
Controls, message handlers, model fields, the Image datatype, image-directory arguments,
and directory helpers are removed. The sibling source remains unchanged.
The source group has 33 modules. Selected `ValueIO` and `Relation` operations use native facades. The sibling project is unchanged.
See [the example](../examples/spacetime-ql/README.md) for preparation and source identity.

The pinned JVM executes the original and reduced entries through boot and initialization.
The adapted boot HTML and initial JSON differ because the saved-image controls are removed.
The adapted project supplies only `tax.myql`. Both entries complete seven initialization steps.
This comparison does not establish later event or editing behavior.

The Rust runtime now accepts SpaceTime's `@description` documentation tags.
It implements the `o` operator for maps, binary set relations, and binary list relations.
The operator has Rascal precedence and left associativity.
Map composition keeps a left key when its value is a key in the right map.
Relation composition joins the middle fields. Set results remove duplicates.
List results preserve iteration order and duplicates.
Function composition remains unsupported.

Reference evidence: `Rascal.rsc`'s `Expression.composition`,
`MapResult.composeMap`, `RelationResult.composeRelation`, and
`ListRelationResult.composeListRelation` in the pinned Rascal source.
The [19 comparison cases](../experiments/spacetime-ql/composition/cases.json)
pass in the JVM, native Rust, and production Wasm.

[Text value input](VALUE_IO.md) now supports the typed data reading needed by holes and state edits.
The [Relation subset](RELATION_LIBRARY.md) supplies `index`, carrier filters, and graph projections.
[D21](PROJECT_RESOURCES.md) now supplies on-demand project file reads in native Rust and the browser.

Before the approved memo annotation removal, native and Wasm workspace execution stopped at `example:///spacetime/view/Layout.rsc`,
offset 7337, line 172: `@memo=maximumSize(16)`.
Private alias and data declarations are now accepted with the reference type-store rules.
The 33-module group loads and parses `tax.myql` through its original project location.
Application construction succeeds in native Rust, Wasm, and Chromium.
[Inherited/imported dispatch and Type.subtype](IMPORTED_DISPATCH.md) now pass the selected reference cases.
The [stack increment](EVALUATOR_STACK.md) reduces active Rust frames and permits 64 call/default levels.
SpaceTime requires 48 levels for the selected boot and initialization requests.
Both requests now succeed and match the pinned JVM through comparisons that account for maps and sets.
The earlier `newHole(vint())` label was inaccurate.
[D21](PROJECT_RESOURCES.md) is implemented. The real browser fetches only the required input file.
[The confirmed D20 binding path](SOURCE_NATIVE_BINDINGS.md) now loads the original Graph module
and maps its native path operation to Rust. Relation closure passes the earlier graph expressions.
Earlier failures at module extension, documentation tags, map composition,
`ValueIO`, the `Relation.index` declaration, relation closure, and `Graph.shortestPathPair` are resolved.
Import, application construction, boot, and initialization now pass the selected native and Wasm checks.
The [D22 document host](SPACETIME_FRAME.md) now runs the original Salix client, SpaceTime layout, CSS, and Cytoscape.
The sibling source is unchanged. No fixed-widget markers are required.
The actual Wasm page passes seven selected checks:
initial rendering, local panel toggle, answer update, trace selection, Go live, Pause/Run, and close.
Seven native replies and five actual browser event replies match the pinned JVM.
The [event comparison](../experiments/spacetime-ql/events/comparison.json) accounts for map and set ordering.

The first answer exposed lost generic function type arguments.
[The correction](GENERIC_FUNCTION_TYPES.md) preserves parameters, renames open caller types, and checks returns before instantiation.
It also preserves concrete closure types and module-independent formal binding.
The next blocker was map subset comparison in `TraceCache.grewAtEnd`.
Map ordering now checks keys and values, as the pinned JVM does.

## Next implementation sequence

1. Check QL source edits and the draft workflow against the JVM.
   Cover valid and invalid source, draft commit, and draft discard.
2. Check text state editing, replay, and additional graph operations.
   The selected answer, trace selection, Go live, and Pause/Run path now passes.
3. Keep the on-demand D21 project resource interface.
   Directory operations and binary persistence remain deferred.
4. Continue from executed errors. Source audit findings alone do not establish a runtime blocker.

Saved-image persistence will use a new Wasm design later.
Directory metadata and binary image IO are not prerequisites for the adapted browser example.
The removed reference implementation is recorded in the preparation report.

## Architecture boundary

The language and native library work above uses existing interpreter interfaces.
It does not require a general plugin ABI.

D16 confirms OPFS as a future browser filesystem backend.
It does not select the synchronous interpreter's resource bridge.
D21 now confirms the read-only project resource interface. Implement file reads first.
Do not restart an effectful evaluation to fetch a missing file.

D18 confirms the isolated Content host. Application script execution and trusted widgets
need a separate confirmed design. Preserve the shared host for BetterRascal and standalone pages.
No new resource or widget architecture is approved by this report.
