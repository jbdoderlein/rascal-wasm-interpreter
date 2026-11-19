# Selected Salix library bindings

Date: 2026-11-09.
Status: implemented and reviewed by the coordinating contributor.
Scope: selected portable operations required by Salix.
This task extends the existing D5 native library bindings. It selects no new architecture.

## Changed files

- `src/session/salix_libraries.rs`: native schemas, imports, numeric bounds, runtime type symbols, and casts.
- `src/session.rs`: register the new bindings and reject positional void arguments.
- `src/session/modules.rs`: keep native schemas and qualified aliases in workspace module environments.
- `src/session/library.rs`: dispatch selected Type and nested Math module names.
- `src/session/declarations.rs`: import the cast exception schema with Type.
- `src/reification.rs`: encode a type symbol without collecting definitions.
- `src/value.rs`: retain the count of common constructor keyword parameters.
- `src/session/functions.rs`, `src/fields.rs`, and `src/scopes.rs`: initialize that metadata for native constructors and test values.
- `tests/salix_libraries.rs`: native comparisons, module imports, retained callbacks, and diagnostics.
- `experiments/salix-libraries/`: pinned reference cases, results, diagnostics, environment, and runner.
- `betterrascal/tests/salix-libraries.cjs` and its fixture: shared Wasm checks.
- `betterrascal/tests/wasm.cjs` and `scripts/repl-wasm-smoke.cjs`: execute the shared checks.
- `betterrascal/tests/browser.cjs`: exercise imports and values through Chromium.
- `docs/SALIX_LIBRARIES.md`, `docs/STANDARD_LIBRARY.md`, `docs/PLAN.md`, and `docs/REPL.md`: support record and next work.
- Both generated Wasm artifacts are rebuilt with default features. They remain ignored by Git.

## Checks

The reference run matches all 75 commands and six exact diagnostic observations.
The reference runner checks the evaluator origin.
The selected runtime comparison supports 72 commands and records three unsupported commands separately.
Both Wasm suites execute these cases and three workspace checks.
The Chromium suite includes six new checks.

The complete native suite passes 395 tests.
Clippy with warnings denied and the format check pass.
LanguageExercise remains at 55 passed and 27 unsupported out of 82.
Its native and Wasm results match.

See [the implementation report](../SALIX_LIBRARIES.md) for commands, detailed results, semantic evidence, and diagnostic differences.

## Interfaces and limits

The native and Wasm request and response formats do not change.
The public Rust session API does not change.
The existing scope store retains constructor declarations and callbacks.
No reference submodule source or revision changes.

This task does not implement all of util::Math or Type.
It does not implement exception handlers or an interactive Salix host.
Nested callable types that need missing metadata produce explicit unsupported diagnostics.
The existing REPL signature display omits keyword parameters.
Native cast errors report the call site rather than the Type.rsc throw location.
The next source milestone remains Counter execution without a DOM.
