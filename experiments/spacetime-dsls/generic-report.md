# SSLogo constructor keyword types

Date: 2026-11-20.

## Result

The actual prepared SSLogo application now constructs Content.
Its `/` boot request and `/SSLogo/init` request complete without diagnostics.
The previous load failed in `spacetime::demo::logo::SSEnv`, lines 87–99,
with `The initializer must have type DSLContract[Model,start[Logo]].`

## Cause and correction

The constructor matched keyword value types into its positional type bindings.
The `align` closure has open type parameters. Matching that keyword could change
the concrete bindings already inferred for `DSLContract`.

The pinned JVM has two separate operations:

- `references/rascal/src/org/rascalmpl/semantics/dynamic/Expression.java:527`
  checks the static keyword type with `isSubtypeOf`.
- `references/rascal/src/org/rascalmpl/interpreter/result/ConstructorFunction.java:244`
  infers constructor type parameters from the positional argument types.
  Keyword values do not enter these bindings.

The correction uses the static keyword type for the subtype check.
It does not match keywords into the constructor bindings.
It also reports the checked static type in a keyword error.
The constructor origin metadata remains in place.
No architecture or interface changes are required.

## Changed files

- `src/session/declarations.rs`: correct the constructor keyword check.
- `tests/dsl_generics.rs`: compare the reduced cases with JVM results.
  Check error kinds, source identity, offsets, and lengths.
- `experiments/spacetime-dsls/generic-modules/GenericContract.rsc`:
  reduce the SSLogo closure and constructor case.
- `experiments/spacetime-dsls/generic-cases.json`: eight reference cases.
- `experiments/spacetime-dsls/generic-reference.py`: run the pinned evaluator.
  Build the Java probe in a temporary directory.
- `experiments/spacetime-dsls/generic-reference-results.json`: JVM observations.
- `experiments/spacetime-dsls/generic-sslogo-results.json`: actual native
  factory, boot, and initialization results.
- `experiments/spacetime-dsls/generic-report.md`: this report.

Other existing worktree changes were retained.

## Executed checks

`python3 experiments/spacetime-dsls/generic-reference.py`
passes all eight JVM cases. The probe checks the evaluator class origin.
Cases cover the generic alignment closure, exclusion of keyword types from
inference, static keyword errors, and function subtyping that succeeds where
function matching fails.

`cargo test --locked --all-features --test dsl_generics --test open_function_results --test callable_equality --test salix_prerequisites --test callable_reference`
passes all 11 Rust tests. After adding the eighth JVM case,
`cargo test --locked --all-features --test dsl_generics` also passes.

`cargo build --locked --release --all-features --example workspace_probe`
passes.

`target/release/examples/workspace_probe examples/spacetime-dsls/generated/SSLogo.json 'main();' --content`
passes application construction, boot, and initialization. The generated
workspace supplied for this task was used without regeneration.

`git diff --check -- src/session/declarations.rs` passes.

## Limits and interfaces

No unresolved failure remains in the selected native SSLogo requests.
Wasm execution, browser execution, and later SSLogo events were not checked.
No public or internal interface changed. No commit was made.
