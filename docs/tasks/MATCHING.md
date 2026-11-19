# Core matching increment

The user requested implementation after the core matching recommendation.
Use the confirmed AST evaluator, typed results, session scope store, collector, and shared parser.
Matching extends these interfaces. It does not add a VM or another memory owner.
Reference behavior decides binding, scope, negative matching, and Boolean search semantics.

## Write scopes

- Parser contributor: `src/command.rs`.
- Structural matcher contributor: `src/session/patterns.rs`.
- Reference contributor: `experiments/reference/matching-cases.json`, `matching-results.json`, and `docs/MATCHING_REFERENCE.md`.
- Coordinator: evaluator integration, browser/Wasm checks, coverage, and other project documents.

## Interfaces

The parser adds `Pattern { kind, span }` and `ExprKind::Match(pattern, subject, negated)`.
Patterns include bindings, literals, tuples, lists, sets, splices, and positional constructors.
Generator clauses contain a pattern and iterable expression.
`if` contains condition clauses.
Remove the obsolete typed-wildcard-only expression path.

The structural matcher accepts a resolved pattern and typed subject.
It returns one binding map at a time. It retains its last partial binding map separately.
Resolved pins and constructor fields retain values and types.
The matcher receives a live variable lookup callback. It does not change evaluator scopes or execute expressions.
It retains a step counter to identify a failed continuation.
Each branch and input scan checks interruption.
Do not collect every partition or subset before the caller requests a result.

The coordinator controls Boolean alternatives, binding installation, and scope restoration.
Completed ordinary assignments do not receive transaction rollback.
Do not assume that failed matches discard every binding. Check the pinned reference.

## Acceptance targets

Run the seven independent pattern cases from LanguageExercise without changing their source.
Check matching in conditions and comprehensions, repeated variables, list splits, and set selection.
Check existing initialized variables, uninitialized variables, typed shadowing, and closure capture.
Compare errors and locations. Keep unsupported regex, concrete, generic, and keyword patterns explicit.
Run native, production Wasm, browser, and the complete 82-case coverage checks.
Each contributor reports changed files, executed checks, remaining issues, and interface changes.

## Completion

All acceptance targets pass. See [the implementation report](../MATCHING.md) for files, interfaces, executed checks, and explicit limits.
The coordinating contributor reviewed the parser, structural matcher, reference fixtures, and evaluator integration.
