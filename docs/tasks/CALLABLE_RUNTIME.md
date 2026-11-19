# Callable runtime task

Date: 2026-11-09.
Scope: support single Rascal functions and constructor functions as collection keys.
Use the approved parser, evaluator, scope owner, and collector.

Changed runtime files:

- `src/command.rs`: retain callable syntax without layout or positions. Normalize identifier escapes. Preserve literal spellings and brackets.
- `src/session.rs` and `src/session/functions.rs`: retain syntax on callable creation. Apply pinned direct comparison and membership dispatch.
- `src/value.rs`: compare single-function keys by syntax and defining scope. Compare constructor functions by constructor type. Keep direct function object comparison separate.
- `src/scopes.rs`: update internal test function construction. Collector ownership is unchanged.

Changed checks and documentation:

- `tests/callable_equality.rs`, `tests/callable_lifetime.rs`, and `tests/callable_reference.rs`.
- `experiments/salix-encoding/`: reproducible extraction of unchanged Salix encoding declarations and function bodies.
- `experiments/callable-equality/`: selected JVM observations and explicit excluded cases.
- `betterrascal/tests/callable.cjs` and its fixture, both Wasm smoke entry points, and the Chromium REPL checks.
- `docs/CALLABLE_EQUALITY.md`, `docs/REPL.md`, `docs/PLAN.md`, and `README.md`.

The coordinating contributor reviewed the delegated JVM report and its saved results.
The common fixture contains 69 checks and includes exact error positions for the three selected expected language errors.
The Salix adapter checks reuse, capture values, separate application caches, and cache restoration.
The module reload test checks retained callable keys and constructor type equality.

Internal interface change: function AST variants and retained functions carry a syntax string for collection equality.
Public Rust, Wasm request, response, and browser interfaces are unchanged.
No new memory owner, source-loading mechanism, or browser callback host is added.

Remaining limits: native library callable equality, overloaded callable collection equality, function composition, and conflicting constructor imports.
Counter still needs additional source compatibility and library work.
See the public callable report for executed checks and the remaining scope.

Final checks: 369 native tests with all features; 69 common callable checks; 486 BetterRascal Wasm checks; 1,205 terminal Wasm checks; 107 Chromium checks; formatting; and Clippy with all features. All passed. LanguageExercise remains 54 passed and 28 unsupported, with all 82 native and Wasm outcomes matching. The final default Wasm artifacts are identical and have 2,008,020 bytes. The pinned JVM runner matched 131 checks.
