# Traversal parser task

Date: 2026-11-09.
Status: parser implementation and checks complete. Runtime behavior requires the coordinator's checks.

## Changed files

- `src/command.rs`: AST types, shared grammar productions, AST conversion, and parser tests.
- `docs/tasks/TRAVERSAL_PARSER.md`: interfaces, reference evidence, checks, and limits.

This contributor changed no runtime files or reference submodules.
Only `src/command.rs` received Rust formatting.
The existing generalized parser remains in use.

## Interfaces

The implementation uses the agreed interfaces without additional changes:

- `VisitStrategy`: Default, BottomUp, TopDown, BottomUpBreak, TopDownBreak, Innermost, and Outermost. Derives: Clone, Debug, Copy, PartialEq.
- `VisitCase`: optional pattern, guard clauses, body, and source span.
- `VisitCaseBody`: `Rewrite(Expr)` or `Action(Vec<Stmt>)`.
- `ExprKind::Visit`: optional label, strategy, boxed subject, and cases.
- `StmtKind::Labeled(String, Box<Stmt>)`.
- `StmtKind::Append(Option<String>, Box<Stmt>)` and `Insert(Option<String>, Box<Stmt>)`.
- `StmtKind::Break(Option<String>)` and `Continue(Option<String>)`.

A visit statement contains `StmtKind::Expr` with `ExprKind::Visit`.
The visit label remains in that expression.
Loop, if, switch, and nonempty block labels use `StmtKind::Labeled`.
The wrapper span includes the label. The enclosed statement span starts after the label.

An action case contains one statement in its action vector.
A block action retains its `StmtKind::Block` node.
Ordinary blocks keep the existing AST and semantics.
Map generators keep `Clause::Bind` with an ordinary iterable expression.
No map-specific grammar or AST type is necessary.

## Grammar behavior

The pinned source is `rascal` revision `92135ec11c531a9d92697ba4ea158f16a496d119`.
The reference is [Rascal.rsc](../../rascal/src/org/rascalmpl/library/lang/rascal/syntax/Rascal.rsc).
Relevant definitions are `Strategy`, `Target`, `Expression`, `Label`, `Replacement`, `DataTarget`, `PatternWithAction`, `Visit`, `Statement`, and `Case`.

Rewrite cases accept `case Pattern => Expr` with optional `when` clauses after the replacement expression.
They do not require a final semicolon. A semicolon at the end of a rewrite case is invalid.
Action cases accept `case Pattern: Stmt`. Default cases accept `default: Stmt`.
Each visit requires at least one case.
A `when` clause before an action colon or rewrite arrow remains invalid.
A switch case with `when` remains invalid.

Append and insert consume one statement. Their optional data target has a colon.
Break and continue accept an optional name without a colon.
Direct append and insert operands cannot be variable or function declarations.
Bare append and insert parse without a surrounding loop or visit. The runtime checks their context.

Assignment and return operands accept for, while, and do statements through `ExprKind::Statement`.
An assignment to a labeled loop uses the same path.
Each statement operand contains its own terminator. No additional assignment semicolon is required.
A separate final semicolon remains an empty statement.
Declaration initializers retain their existing expression and semicolon rules.
Loops do not become general expressions in function arguments or declaration initializers.
A visit remains an expression in these positions.

If statements, switch statements, and nonempty block statements accept labels, as the pinned grammar permits.
Labels do not attach to arbitrary expression statements or return statements.
An empty labeled block remains invalid.
The nearest-if rule still determines which if receives an else branch.

## Executed checks

`rustfmt --edition 2021 --check src/command.rs` passed.

`cargo test --lib command::tests --no-default-features` passed: 68 tests, zero failures.
The first Cargo build stopped at the expected evaluator errors for the new AST variants.
After coordinator integration, the final Cargo build and all parser tests passed.
An isolated parser test binary also passed all 67 tests before the later label extension.

The parser tests cover all strategies, rewrite guards, actions, defaults, labels, statement operands, terminators, and map generators.
They also check source spans, Unicode error offsets, incomplete input, invalid syntax, and interruption during AST conversion.

The unchanged exercise bodies parse after removal of only the `test` modifier:

- `accumulatingStatements`.
- All eight visit functions, from `visitDefault` through `visitActions`.
- `loopsAndLabels` and `failAndBacktracking`.

The exact labeled-if command supplied during integration also parses.
All twelve functions from upstream [Accumulating.rsc](../../rascal/src/org/rascalmpl/library/lang/rascal/tests/functionality/Accumulating.rsc) parse.
Eight selected functions from upstream [Visit1.rsc](../../rascal/src/org/rascalmpl/library/lang/rascal/tests/functionality/Visit1.rsc) parse.
These are `visit1a`, `visit1b`, `visit2a`, `visit2b`, `visit3a`, `visit3b`, `visit4a`, and `visit4b`.
These checks establish parser acceptance, not runtime results.

Six bounded JVM observations ran through the existing `ReferenceProbe` and pinned compiled classes.
Temporary input and result files remained outside the repository.
The final run matched all six expected observations:

| Source | Pinned JVM observation |
| --- | --- |
| `append target: for(x <- [1]) append x;` | `Ambiguous` |
| `insert target: visit(1){case 1 => 2}` | `Ambiguous` |
| `append int x;` | `ParseError` |
| `insert int f() = 1;` | `ParseError` |
| `append append 1;` | Parses, then reports `UnguardedAppend` |
| `insert return 1;` | Parses, then reports `UnguardedReturn` |

## Limits and integration

A data target and an operand label can accept the same name and colon.
The parser reports `Ambiguity` for the two examples above, as the pinned JVM does.
It does not select an arbitrary target interpretation.

Pattern coverage remains the existing supported subset.
This task does not add map patterns, descendant patterns, regular-expression patterns, or concrete syntax patterns.
The checks do not establish complete upstream visit support.
No native runtime, Wasm, or browser behavior is claimed by this parser report.
The coordinator owns runtime guard behavior and final integration checks.
No additional interface or architecture decision remains open for this parser task.
