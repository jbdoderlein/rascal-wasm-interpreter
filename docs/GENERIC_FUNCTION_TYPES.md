# Generic function types

Updated: 2026-11-18.
Status: implemented for the selected reference cases and SpaceTime event sequence.

## Observed problem

The first SpaceTime answer lost concrete type arguments in a returned trace.
The constructor field required `Trace[Model,Msg,start[Form]]`.
The interpreter supplied `Trace[value,Msg,value]` and rejected the field update.
The pinned JVM accepted the same request.

## Correction

Preserve declared type parameters when resolving types in function bodies and patterns.
Before a call, rename open caller parameters to prevent capture by callee parameters with the same names.
Match the actual static argument types against the formal types.
After a call, restore the caller parameter names in the result type.

Check a returned static type against the declared result type before substituting call bindings.
Use declared bounds for result parameters without bindings.
Closures retain their declaration-time type bindings and resolved formal types.
Use those resolved types directly when binding typed arguments. Do not apply a module visibility check to a type supplied by another module.
Keep the constructor field type check.

Reference sources:

- `Type.Variable.typeOf` preserves a declared parameter in `rascal/src/org/rascalmpl/semantics/dynamic/Type.java`.
- `AbstractFunction.bindTypeParameters` renames open actual argument parameters before matching.
- `RascalFunction.computeReturn` checks the declared return type before instantiation and restores caller parameter names.
- `TypedVariablePattern.next` stores a binding with its declared type.
- `ConstructorResult.fieldUpdate` checks the replacement type against the constructor field type.

The implementation uses separate helper frames for argument preparation and result restoration.
The 64-call guard remains unchanged. The selected stack checks pass on 2 MiB native threads and in Wasm.

## Checks

[Six reduced cases](../experiments/open-function-results/cases.json) compare higher-order results and self-application with the JVM.
Two reduced higher-order calls fail in the JVM with `UnexpectedType`. The runtime must preserve these errors.
Existing callable checks cover the concrete type and retained captures of Salix `partial` closures.
The [SpaceTime event comparison](../experiments/spacetime-ql/events/comparison.json) checks the actual application path.

Map subset comparison was the next missing operation.
It now implements `<`, `<=`, `>`, and `>=` through key-and-value inclusion.
Strict comparison also requires different map sizes.
Reference: `MapResult.lessThanMap` and `MapResult.lessThanOrEqualMap`.
[Sixteen map cases](../experiments/map-ordering/cases.json) cover empty, equal, reordered, included, and incomparable maps.

Run the selected JVM checks with `python3 experiments/map-ordering/run.py`.
Run the native checks with `cargo test --locked --all-features --test open_function_results --test map_ordering --test callable_equality --test evaluator_stack`.
Both Wasm smoke suites include the 22 reduced cases.
