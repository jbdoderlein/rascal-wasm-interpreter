# Visit runtime task report

## Scope and interface

Changed files:

- `src/session/traversal.rs`
- `tests/traversal.rs`
- `docs/tasks/TRAVERSAL_RUNTIME.md`

No other file belongs to this task.
The coordinator owns evaluator dispatch, control transfers, accumulation, and map generators.

The entry point is `Evaluator::visit_expression(label, strategy, subject, cases, span)`.
It returns `Result<TypedValue, ExecutionError>`.
It uses the agreed `VisitStrategy`, `VisitCase`, and `VisitCaseBody` AST types.
It uses `Evaluator.visits` and `Flow::Insert(TypedValue)`.
No additional evaluator field or shared interface is required.

The subject executes before the new visit context becomes active.
After subject evaluation, every exit removes that context and restores the entry scope.
Assignments and output remain visible after failure, interruption, and control transfer.

## Implemented behavior

All seven strategies use the existing matcher and condition search.
Pattern mismatches skip heterogeneous values without an `UnexpectedType` error.
Guard search and pattern search continue after a failed action.
The visit catches all `Fail` transfers, including transfers with unknown target labels.
Other control transfers propagate.

Top-down fixed-point traversal repeats rules at the current node before child traversal.
Innermost traversal visits children, then repeats rules at the current node.
Neither strategy restarts traversal across newly inserted children after a bottom-up replacement.
An insert counts as a change even when the replacement equals the subject.
Every repeat checks the interrupt predicate.
Action matches stop break strategies even when no insert occurs.
Bottom-up-break skips an ancestor when a descendant matches.

Traversal visits list elements, set elements, map keys and values, tuple fields, constructor positional fields, and explicit keyword fields.
Set reconstruction removes equal elements.
Map reconstruction replaces an existing entry when rewritten keys become equal.
Unchanged sets and maps do not require an extra equality comparison.

Constructor reconstruction retains its declaration, source, environment, and parameter declarations.
Changed ordinary constructors infer type arguments from positional children through the existing `construct` method.
Explicit keyword replacements do not change these type arguments.
This method does not evaluate absent keyword defaults.
Reified `type` reconstruction validates changed fields through `reification::from_parts`.
It then restores the original type arguments and declaration metadata.
The changed symbol and the retained type arguments follow the pinned interpreter observation.

Default visit retains the subject's static type and checks the result against that type.
An explicit strategy returns the result's dynamic type.

String traversal tests successive suffixes.
A literal matches the complete current suffix.
A typed string pattern also consumes the current suffix for replacement.
An action without insertion advances one UTF-16 position.
The empty string executes one rule search.
String traversal does not repeat for fixed-point strategies.

## Explicit limits

- Recursive child traversal has a depth limit of 32.
  The coordinating integration uses one shared traversal-depth counter across nested visits and their child frames.
  Deeper traversal returns `ResourceLimit` and retains the session.
  This limit does not extend the parser or the general expression evaluator's recursion guarantees.
- Supplementary Unicode text returns unchanged when every pattern is provably unable to match a string.
  Constructor, collection, tuple, numeric, and boolean patterns can establish this condition.
  A becomes pattern uses its inner pattern for this check.
  Names, wildcards, defaults, string types, unknown aliases, and unknown types do not establish this condition.
  Pattern resolution still checks declarations and types before this early return.
- String-relevant visits of supplementary Unicode text return `UnsupportedOperation`.
  Rust strings cannot represent the isolated UTF-16 surrogates in the pinned suffix algorithm.
- String replacement supports literal and typed patterns.
  An insert from another string pattern returns `UnsupportedOperation`.
  Regular-expression patterns remain outside the parser and matcher subset.
- Insert from a default case returns `UnsupportedOperation`.
  The corresponding pinned case raises `NullPointerException`.
- Top-down replacement that changes a compound traversal kind returns `UnsupportedOperation`.
  The corresponding pinned cases raise `ClassCastException`.
  Top-down-break permits this replacement when it exits before child traversal.
  A primitive original subject does not cause traversal of newly inserted children.
- Existing value, equality, parser, and library limits still apply.
  This task does not implement dynamic string-named nodes or `typeOf`.
- The final default static-type check reports `UnexpectedType` for an incompatible result.
  The pinned interpreter can raise a fatal `ImplementationError` at this check.
  No process termination is reproduced.

## Reference evidence

The pinned revision is `92135ec11c531a9d92697ba4ea158f16a496d119`.
The reference contributor executed JVM fixtures independently.
This task does not add a second combined fixture runner.

Sources:

- `rascal/src/org/rascalmpl/semantics/dynamic/Visit.java`: subject timing, strategy selection, and result types.
- `rascal/src/org/rascalmpl/interpreter/TraversalEvaluator.java`: traversal order, fixed points, child reconstruction, and string suffixes.
- `rascal/src/org/rascalmpl/interpreter/utils/Cases.java`: match alternatives, fail handling, and replacement type checks.
- `rascal/src/org/rascalmpl/semantics/dynamic/Statement.java`: insert ignores its data target.

Fixture evidence:

- `experiments/reference/traversal-accumulation-results.json`: insert targets, default insert, string behavior, reified reconstruction, and action search.
- `experiments/reference/traversal-accumulation-edge-results.json`: named fail, compound kind changes, and generic constructor reconstruction.
- `docs/tasks/TRAVERSAL_REFERENCE.md`: combined reference findings and limits.

## Verification

The native tests cover strategy order, action matches, heterogeneous values, guard search, fail retries, retained closures, insert targets, and source locations.
They also cover interruption, recovery, the depth limit, constructor defaults, generic inference, reified values, subject timing, and Unicode limits.

Executed checks on the final runtime changes:

- `cargo test --test traversal`: 27 passed, 0 failed.
- `cargo check --target wasm32-unknown-unknown`: passed.
- `rustfmt --edition 2021 --check src/session/traversal.rs tests/traversal.rs`: passed.

The Wasm check verifies compilation. It does not verify browser execution.
The coordinator must review the changes before integration.
Browser execution and browser interruption remain coordinator checks.

## Coordinating integration

The coordinator reviewed and integrated this runtime with map generators and accumulation.
A shared evaluator counter now bounds active node frames across nested visit calls.
A further native test checks this bound and session recovery.
The original 27 task tests and the new nested-depth test pass in the integrated native check.
The [public report](../TRAVERSAL.md) records complete native, production Wasm, browser, and exercise checks.
