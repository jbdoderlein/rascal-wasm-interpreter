# Imported and inherited function dispatch

Updated 2026-11-28.

## Behavior

A module's local and inherited function clauses precede its imported clauses.
An inherited function uses the extending module's scope. An imported function keeps its defining scope.
Keep both candidates when they share a declaration and formal types.
A local clause can execute `fail` and then try the imported clause.
Retained function values keep their candidate scopes across a successful module reload.
A failed reload preserves the last valid group.

The pinned loader processes extensions before direct imports. It collects the
declarations in a vallang set and visits the OpenJDK HashMap buckets when it
looks up imported functions. The runtime follows the bucket order where it
can establish the capacity. A call can succeed before it reaches a bucket
whose internal order is unknown. When more than one module supplies the
name in that bucket, the runtime reports `UnsupportedOperation` if the call
reaches a candidate that can match. The dispatcher first excludes incompatible
types. It also matches concrete patterns and typed formals that have no side
effects before it checks the order. The relative order inside a bucket still
needs the reference set order.
Imported constructors from different data types also remain outside this increment.

Evidence: `ModuleEnvironment.lookupFunctionsNoCache` collects local functions before imported functions.
`Import.parseModuleAndFragments` visits the sets from `Modules.getExtends` and `Modules.getImports`.
`Environment.extendFunctionEnv` clones inherited functions into the extending environment.
`OverloadedFunction.addAll` separates primary and default clauses and groups constructor-indexed clauses.
See [the JVM study](tasks/IMPORTED_DISPATCH_REFERENCE.md) for exact source fixtures and results.

## Type.subtype

The `Type` facade now supplies `subtype(Symbol, Symbol)` and `subtype(type, type)`.
The second form compares the two `.symbol` fields, as the reference library does.
Both forms use the existing Symbol decoder and type lattice.
Supported checks include primitive types, containers, labelled tuples, generic data types,
bounded parameters, and the existing function-type overlap rule.
Mixed Symbol/type calls and invalid argument types produce `CallFailed` with the call location.
Catching this native `CallFailed` remains unsupported by the existing exception conversion.
Datetime types, constructor Symbols, and unsupported decoder forms remain explicit errors.

Evidence: `Type.rsc`, lines 214–218, and `Type.java`, lines 110–114.
See [the subtype JVM study](tasks/TYPE_SUBTYPE_REFERENCE.md).

## Verification

- The imported-dispatch JVM fixture records 30 cases in three independent processes.
- Native Rust and production Wasm match the values or error kinds in 27 cases. Three cases report an unsupported operation.
  The JVM wraps the wrong-argument diagnostic in `Throw`. The runtime reports
  it as `CallFailed` at the same source range.
  For the narrow overloaded value, the JVM highlights the declaration.
  The runtime highlights the function name in the initializer.
- Native regression tests check inherited state, imported fallback, retained values, successful reload, and failed reload.
- The subtype JVM fixture records 18 commands. Native Rust and Wasm match 13 values, including setup commands.
  Three invalid calls produce `CallFailed` with checked source regions. Two reference-only forms remain unsupported.
- The coordinator reviewed both reference reports and used their unchanged fixtures for runtime comparisons.

Run the focused runtime checks from the repository root:

```sh
cargo test --release --locked --all-features --test imported_dispatch --test type_subtype
cargo build --release --locked --lib --target wasm32-unknown-unknown
node experiments/imported-dispatch/wasm.cjs
node experiments/type-subtype/wasm.cjs
```

## SpaceTime result

The actual boot callback now passes `newHole(vbool())` and its `checked` subtype test.
The earlier `newHole(vint())` label in status reports was inaccurate; the recorded call uses `vbool()`.
At the end of this dispatch increment, the next diagnostic was `ResourceLimit` in `spacetime/demo/ql/App.rsc`, offset 2099, length 118,
lines 87–92. View construction reaches the evaluator's limit of 32 nested function calls.
The later [stack increment](EVALUATOR_STACK.md) resolves this selected path.
Boot and initialization now match the selected JVM replies.
The graph widget, trusted assets, and full application frame are separate remaining work.

## Integration checks

All 529 native tests pass in 67 suites, including doc-tests, with all features enabled.
The production Wasm terminal suite passes 2323 checks. BetterRascal passes 1603 Wasm checks.
Formatting passes. Clippy passes with the three existing lint categories allowed:
`nonminimal_bool`, `needless_borrows_for_generic_args`, and `items_after_test_module`.
No source lint allowances were added.

The complete `experiments/spacetime-ql/run.py` check passes.
Both JVM entries complete seven initialization steps. Native and Wasm factory values and boot diagnostics match.
The selected private-type, Layout, composition, value-input, relation, and native-binding checks also pass.
The frame check at this increment rejected `data-st-toggle`. [D22](SPACETIME_FRAME.md) now runs the original application scripts and graph widget.

The actual HTTP browser check fetches the module group and only the required `tax.myql` input.
It creates Content and reaches the same call-limit diagnostic. It reports no page errors.
No SpaceTime application frame is mounted. This cold run took about 73 seconds;
it is an observation, not a controlled performance comparison.

The web, BetterRascal, Counter, and plain QL copies contain the same `browser-salix` Wasm build.
The default-off `browser-content` feature remains off in these copies.
The artifact has 6,308,082 bytes and SHA-256
`6bb1052b510eb1c7c2a12bc5c8258f3262b8a5f6cb7120132b83549ced02a8d1`.
Module-source, resource-host, Content, and Wasm ABI interfaces are unchanged.
Reference and sibling source worktrees remain unchanged.

The next investigation must account for the existing stack-exhaustion protection.
The 32-call limit replaced a 64-call limit after debug recursion tests exhausted the native stack.
See [the earlier scope checks](SALIX_PREREQUISITES.md).
Do not raise the limit without checking native and Wasm stack use, recursion failure, interruption, and recovery.
