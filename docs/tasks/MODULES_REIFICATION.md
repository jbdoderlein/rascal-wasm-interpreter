# Module dependency and reification integration

Date: 2026-11-09.
The user requested module dependencies and reification.
The user confirmed the source-list and atomic group reload design under D13.
The coordinating contributor reviewed the parser, value, reference, and frontend contributions.

## Changed files and interfaces

- `src/command.rs`: module header parsing, qualified type names, reification expressions, and type patterns.
- `src/session/modules.rs`: source discovery, dependency order, module-local definition stores, import scopes, reloads, and retained environments.
- `src/scopes.rs`: direct import lookup and collector links.
- `src/session.rs`, `src/session/declarations.rs`, `src/session/functions.rs`, `src/session/matching.rs`, and `src/session/patterns.rs`: imports, type visibility, native type constructors, reconstruction, and matching.
- `src/reification.rs`: pure symbol and definition values, reconstruction, schemas, and helper tests.
- `src/fields.rs`: explicit rejection of unsupported type-value updates.
- `src/lib.rs` and `src/wasm.rs`: exported `ModuleSource` and the workspace request.
- `betterrascal/src/js/app.js` and `betterrascal/src/worker.js`: all open source records in each workspace request.
- Native tests, Wasm tests, browser tests, reference fixtures, exercise expectations, and project guides record the new behavior.

The source API is `evaluate_workspace_with_interrupt(source, code, active_source, modules, interrupt)`.
Each `ModuleSource` owns `source` and `code` strings.
The transport accepts `workspace: {active, modules}`. It rejects the obsolete single-module field.
The response retains the existing optional module status.
Type values use the existing constructor representation and type environment.
The scope store and collector remain the only scope owner.

## Checks

See [the public report](../MODULES_REIFICATION.md) for current execution counts and limits.
The reference report records 124 observations and two printed load diagnostics.
Native integration compares 46 selected module observations and 39 type-value commands.
The seven module acceptance tests include atomic failure, closure retention, explicit imports, interruption, missing sources, duplicates, and unsupported order ties.
The complete exercise has 43 passes and 39 explicit unsupported cases. Its original source is unchanged.
Reference submodules remain unchanged.

## Remaining issues

This increment does not supply traversal, a browser event host, general module extension, source search paths, or user grammar execution.
Imported same-signature order ties, conflicting imported bindings, general constructor overloading, and qualified Type-library calls remain explicitly unsupported.
Reification retains the supported-type and keyword-order limits in the public report.
The original Salix application is not yet executable in Wasm.
