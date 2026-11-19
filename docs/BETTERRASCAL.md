# BetterRascal interface and module loading

Implemented: 2026-11-08. Updated: 2026-11-09.
[Decision D11](DECISIONS.md#d11-betterrascal-editor-and-module-reload) and [decision D13](DECISIONS.md#d13-workspace-module-dependencies) are confirmed.
The user requested the BetterOCaml interface with a module editor and a Rascal REPL.

## Interface

The application is in the separate `../BetterRascal` repository under D28.
Its static files use the BetterOCaml editor, styles, themes, icon font, and divider.
The runtime is the existing Rust interpreter in a local Wasm worker.
See [packaging](PACKAGING.md) for the current build and start commands.
Earlier paths and check commands below describe the original in-tree prototype.

The toolbar supplies tabs, complete module loading, file download, file open, and configuration.
Ctrl/Cmd+S saves the active editor file in local browser storage. Saved snapshots return after a page reload.
Tab names follow the module header. An asterisk marks edits since opening a file or saving its browser snapshot.
Downloads do not change that snapshot. Welcome text, reload notices, and visible REPL action buttons are removed.
Enter submits commands. The toolbar Play icon becomes Stop during execution.
CodeMirror supplies Rascal highlighting and search. Autocomplete supplies language keywords.
Configuration retains themes, panel orientation, and separate editor and console text sizes.
The REPL supplies multiline input, command history, clear, reset, and cooperative interruption.
Editor selection does not change the code sent for module loading.
The optional Content display uses the existing sandbox policy.

## Module behavior

Each request contains all open editor module sources, the active source URI, and a REPL command.
The interpreter loads the active module and its source dependencies.
The Rust parser reads the full module. The browser does not split declarations or remove headers.
Module diagnostics retain the source URI and absolute Unicode positions.

An unchanged successful source keeps its initialized scope.
An explicit REPL import of the active module succeeds and does not repeat initialization. Qualified module imports use the shared parser grammar.
A changed reachable source loads its group into separate candidate scopes.
Successful initialization replaces the active group. Unrelated REPL bindings remain available.
A failed load keeps the previous scope, returns a diagnostic, and blocks the pending command.
Code edited during execution applies to the next request.

Initialization declares types before functions and initializes global variables last.
Module globals are private by default. Functions are public by default.
Public globals and functions support unqualified and active-module-qualified lookup.
Unqualified private names remain available inside their module.
The pinned JVM also permits qualified private access through a directly imported module.
Library imports belong to their module. They are not re-exported into the REPL.
Reference evidence: [Module.java](../rascal/src/org/rascalmpl/semantics/dynamic/Module.java), the declaration evaluators, and the recorded module fixture.

Module functions capture the module scope. The collector retains old scopes when REPL closures still refer to them.
Those closures keep their original globals, imports, aliases, and type environment.
Reset discards all runtime scopes and preserves editor files.
Interruption uses the existing shared flag and retains completed ordinary REPL writes.
A failed module candidate cannot change REPL bindings. Output produced during initialization remains in the response.

## Interfaces and files

`Session::evaluate_workspace_with_interrupt` accepts command source/code, an active source URI, and `ModuleSource` records.
`WorkspaceEvaluation` retains the evaluation fields and adds an optional `module: {name, reloaded}` report.
A successful module load returns that report, even if the subsequent command fails.
A failed load returns no module report. This distinguishes load errors from errors inside a valid module function.
An empty command loads the module without evaluating a REPL body.

The Wasm request uses optional `workspace: {active, modules}` input.
Each module record has `source` and `code`. The old single-module input field is removed.
The standalone command API remains available to native callers and the terminal test interface.
The worker, host interrupt import, memory owner, and collector remain in use.

The implementation changes `src/command.rs`, `src/session.rs`, `src/session/modules.rs`, `src/scopes.rs`, `src/lib.rs`, and `src/wasm.rs`.
The application, local assets, build script, development server, and browser checks are in `betterrascal/`.
`tests/modules.rs` and `tests/ide_module_reference.rs` check native module behavior.
The coordinating contributor reviewed the parser, scope ownership, environment switching, frontend, and test results.

## Limits

Local source dependency graphs, cycles, shared ADT extension, and qualified type references are implemented.
See [module dependencies and reification](MODULES_REIFICATION.md) for examples, reference behavior, and current limits.
Selected native library imports are supported. This is not a complete Rascal module system.
Private type declarations, module parameters, `extend` semantics, grammar imports, and source search paths remain unsupported.
The folder is not yet an independent Git repository. A build script can use a separately located interpreter checkout.

## Executed checks

The [module and reification report](MODULES_REIFICATION.md#checks-and-remaining-work) records the current increment.
The browser checks cover dependency edits, failed rebuilds, retained callbacks, REPL bindings, reification, and interruption.
They also cover file saves, keyboard input, themes, text size, panel layout, isolation headers, and optional Content rendering.
Desktop and mobile screenshots are generated under `betterrascal/tests/artifacts/`.
The reference checkouts remain unchanged.
