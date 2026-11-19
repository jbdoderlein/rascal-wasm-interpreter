# Traversal and accumulation increment

The user approved implementation of map generators, accumulating statements, and visit.
Use the existing parser, matcher, AST evaluator, immutable values, scope store, and tracing collector.
Pinned Rascal behavior determines language semantics.
No browser event host or separate memory owner is part of this increment.

## Write scopes

- Parser contributor: `src/command.rs` and `docs/tasks/TRAVERSAL_PARSER.md`.
- Reference contributor: `experiments/reference/traversal-accumulation-*`, new `experiments/reference/modules/traversal/` files, and `docs/tasks/TRAVERSAL_REFERENCE.md`.
- Traversal contributor: `src/session/traversal.rs`, `tests/traversal.rs`, and `docs/tasks/TRAVERSAL_RUNTIME.md`.
- Coordinator: integration, map enumeration, accumulation, scope tracing, shared transports, checks, and reports.

## Shared interfaces

`VisitStrategy` contains Default, BottomUp, TopDown, BottomUpBreak, TopDownBreak, Innermost, and Outermost.
`VisitCase` contains an optional pattern, guard clauses, body, and span.
`VisitCaseBody` is Rewrite(Expr) or Action(Vec<Stmt>).
`ExprKind::Visit` contains an optional label, strategy, boxed subject, and cases.

Statements add Labeled(String, Box<Stmt>), Append(Option<String>, Box<Stmt>), and Insert(Option<String>, Box<Stmt>).
Break and Continue carry optional target names.
Flow adds Insert(TypedValue). Break and Continue carry the same optional names.

The traversal entry point is `visit_expression(label, strategy, subject, cases, span)`.
The evaluator retains `visits: Vec<Option<String>>` for active visit contexts.
Each visit restores its entry context and temporary scopes on every result.

An accumulation frame stores a scope ID and an optional label.
A private binding in that scope stores the collected values.
Closures retain their defining accumulation frames, as the pinned Rascal function captures its accumulator stack.
The existing collector traces these frame scopes through retained functions.
The evaluator restores the caller's accumulation frames after a function call.

## Integrated result

All three approved feature groups are implemented.
The parser, matcher, typed values, scope store, and collector remain in use.
An evaluator depth counter bounds active traversal node frames across nested visits.
The collector follows captured accumulator scopes and removes unreachable cycles.
The shared 161-case fixture includes 147 language observations and 14 separate checks for upstream failures.
Seventeen selected upstream test bodies run unchanged in native Rust and production Wasm.
The complete exercise has 54 passes and 28 explicit unsupported cases.
See [the implementation report](../TRAVERSAL.md) for checks and limits.

Changed runtime files include `src/command.rs`, `src/session.rs`, `src/session/matching.rs`, `src/session/functions.rs`, `src/session/modules.rs`, `src/scopes.rs`, and `src/value.rs`.
New runtime files are `src/session/accumulation.rs` and `src/session/traversal.rs`.
Native tests, shared Wasm checks, Chromium checks, reference fixtures, upstream adapters, and exercise expectations record the behavior.
The browser interface and request protocol do not change.
No unresolved interface change remains. Broader pattern, library, numeric, source-loading, and browser-host requirements remain separate.
