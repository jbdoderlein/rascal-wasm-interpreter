# Enumerator runtime task

Date: 2026-11-09.
Status: implemented. The coordinating contributor must review integration.

## Changed files

- `src/session/matching.rs`: share generator execution between clauses and Boolean expressions.
- `tests/enumeration.rs`: add seven direct integration tests.
- `docs/tasks/ENUMERATION_RUNTIME.md`: record the implementation, evidence, and limits.

Additional JVM probe files use the permitted `experiments/enumeration-runtime/` directory:

- `cases.json`: 29 commands with explicit expected values or errors.
- `results.json`: 29 matching observations from the pinned interpreter.
- `run.py`: execute the commands with the existing reference build.
- `environment.json`: record the exact Java argument list, working directory, reference revision, and evaluator class origin.

This task did not change parser files, `src/session.rs`, or either reference submodule.

## Interface and implementation

The shared AST interface is `ExprKind::Enumerate(Box<Pattern>, Box<Expr>)`.
The main contributor supplies that variant, its parser production, and expression evaluation through `boolean_value`.
The main parser normalizes direct clause enumerators into the existing `Clause::Bind` form.
The `Clause` API remains unchanged.

`walk_enumerator` contains the collection and matcher loop previously used by `Clause::Bind`.
Both clause execution and `walk_boolean` call this helper.
The helper uses the existing typed values, matcher, scope store, and interruption checks.
It does not add an iterator architecture or memory owner.

Standalone enumerator values discard their local bindings.
Boolean search retains bindings for dependent expressions in the same search.
Existing shared and fresh scope modes remain available to clauses, reducers, and quantifiers.
The helper restores clause scopes after success, failure, errors, and interruption.

The existing Boolean operators handle enumerator alternatives through `walk_boolean`.
Tests cover conjunction, disjunction, negation, implication, function guards, and labeled failure.
Tests also cover return, continue, break, closure retention, errors, and interruption during pattern search.
Boolean equivalence with a match or enumerator remains explicitly unsupported.

## Reference evidence

Pinned Rascal revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.

Source references:

- `rascal/src/org/rascalmpl/interpreter/matching/EnumeratorResult.java`: skip failed matches, resume pattern alternatives, and preserve the final failed continuation.
- `rascal/src/org/rascalmpl/semantics/dynamic/Expression.java`: `Enumerator.interpret` isolates bindings. `All` and `Any` consume Boolean search results.
- `rascal/src/org/rascalmpl/interpreter/matching/AndResult.java`: conjunction searches dependent alternatives.
- `rascal/src/org/rascalmpl/values/iterators/IteratorFactory.java`: collection element types, map keys, and enumeration errors.
- `rascal/src/org/rascalmpl/library/lang/rascal/tests/functionality/Backtracking.rsc`: `testSimple1`, `testSimple2`, `and1`, and `and2`.
- `salix-core/src/main/rascal/salix/Node.rsc`: `attrsOf` uses an enumerator as a conditional expression.

The JVM probes confirm these results:

| Expression | Result |
| --- | --- |
| `all((_ <- []))` | `false` |
| `all((int x <- [1,2]))` | `true` |
| `all(([int x] <- [[1],[2]]))` | `false` |
| `all((1 <- [2,1]))` | `true` |
| `all((1 <- [1,2]))` | `false` |
| `all((int x <- [1,2]) && x == 2)` | `true` |
| `all((int x <- [1,2]) && x == 1)` | `false` |

The conjunction results follow the pinned interpreter's continuation behavior.
Do not replace them with conventional universal quantification.
Tests also compare exact source offsets and lengths for four reference errors.

## Executed checks

```sh
python3 experiments/enumeration-runtime/run.py
cargo test --test enumeration --test matching --test accumulation --test collection_expressions --test string_generators
rustfmt --edition 2021 src/session/matching.rs tests/enumeration.rs
```

Results: 29 of 29 JVM observations match. All 22 targeted Rust tests pass.
The seven new Rust tests pass with the main contributor's live AST and parser changes.

`run.py` records the complete Java command in `environment.json`.
The command uses the existing `ReferenceProbe` class from `experiments/reference/build`.
The required evaluator class origin is `/home/jbdod/CWI/rascal-wasm-interpreter/rascal/target/classes`.
`ReferenceProbe.main` compares the actual `Evaluator` code-source location with that path before it executes cases.
The successful probe run therefore checks the class origin as well as the results.
This task does not rebuild or modify the pinned reference.

## Unsupported cases and unresolved issues

Tuple and node-child enumeration remain unsupported and report `UnsupportedOperation`.
The reference supports those inputs. The current collection generator scope covers lists, sets, and map keys.
Concrete-list and optional parse-tree enumeration remain outside this increment.
Boolean equivalence with matching or enumeration reports `UnsupportedOperation` under the existing project policy.
These cases are unsupported features, not passing reference comparisons.

No unresolved failure remains in the executed checks.
This task did not execute a Wasm or browser check.
The main contributor owns the complete native suite and final integration review.
