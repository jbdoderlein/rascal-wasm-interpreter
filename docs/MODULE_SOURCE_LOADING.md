# Project files and module loading on demand

Status: confirmed on 2026-11-17.
Date: 2026-11-17.

## Current execution

The standalone pages load project and external library files on demand.
They do not fetch modules.json.
Rust reports missing module names during a preparation operation that has no initialization effects.
The worker fetches those names from configured source roots, then prepares the group again.
Only a complete source group can initialize and execute the command.

The runtime bundles all 479 pinned Rascal standard-library source files.
Supported native library bindings remain Rust code inside Wasm.
Bundled source availability does not establish support for every language form or Java declaration.
Salix and the QL project remain external source files.

## Project layout

```text
index.html
src/
  plainql/App.rsc
  plainql/Base.rsc
  plainql/QL.rsc
lib/
  salix/Core.rsc
  salix/HTML.rsc
runtime/
rascal_wasm_interpreter.wasm
```

Configure an entry module, an entry expression, and explicit source roots in the launcher.
For example: entry plainql::App, expression main(), roots ./src/ and ./lib/.
Resolve plainql::App to plainql/App.rsc under those roots, in their configured order.
Resolve the roots against the hosting page before passing them to the worker.
Do not search external registries or unconfigured origins.

## Loading boundary

1. Fetch the entry source in the JavaScript worker.
2. Ask the Rust loader to prepare its source graph.
3. If sources are missing, return structured module names before any module initialization or command execution.
4. Fetch those modules from the configured roots. Keep fetched source in the worker for the session.
5. Repeat preparation until the dependency graph is complete.
6. Initialize the group and execute the command once.

The interpreter remains synchronous. Wasm does not perform HTTP requests.
Use the same Rust import and extension parser for dependency discovery and execution.
Do not add a JavaScript import scanner.
Never retry an evaluation after it has produced effects.
Only the explicit missing-source preparation result permits another preparation attempt.

Later REPL imports use the same path and can fetch previously unused modules.
Native modules use their existing Rust bindings and need no source request.
Bundle the pinned Rascal standard-library source with the runtime.
Resolve these bundled modules internally. Packaging their source does not establish support for Java declarations or all language features.
External libraries, including Salix, and project modules use the configured source roots.
Preserve the existing atomic module-group publication and retained closure behavior.
Keep module names, source URIs, and error locations available in diagnostics.
Native facades keep their existing precedence. Explicit editor source overrides bundled source for non-native names.
Bundled standard modules resolve before an external source request.

Support interruption during preparation and source requests without discarding the session.
Report missing files and fetch failures clearly.
Do not interleave another interpreter operation while a load is pending.

## Packaging

Replace modules.json as the standalone distribution format with module files in their directory structure.
Keep the existing explicit source interface for editor buffers and native callers.
That interface supplies live source and has a separate purpose from HTTP project loading.
No migration reader for an obsolete standalone bundle is required.
No package registry, version solver, compilation cache, or service worker is part of this increment.

## Acceptance checks

- Run the existing QL calculation and input checks through file-based loading.
- Confirm that an unused module is never requested.
- Import a new grammar module later and parse text without another Wasm instance or build.
- Fetch each required source once per session, including a diamond dependency.
- Preserve initialization order and execute initializers and the command once.
- Check missing files, duplicate or mismatched module names, HTTP failures, and interruption.
- Preserve the previous valid group and REPL bindings after a failed load.
- Confirm that both the standalone page and editor source interface still work.

## Implemented interface

The launcher accepts entryModule, moduleRoots, and expression.
For QL, use entryModule plainql::App, roots ./src/ and ./lib/, and expression main().
The worker retains successfully validated sources for the session.
A fresh runtime fetches files again. Server file watching is outside this increment.
Editor workspace sources remain explicit and can replace cached source at the same URI.

The module_prepare Wasm export and Session.prepare_workspace_with_interrupt expose pure preparation.
They return missingModules or a diagnostic. Rust validates expected module names against file headers.
The evaluation and Content operations retain their existing formats.
The worker aborts pending source fetches on interruption.
A failed preparation pauses Content requests until the source load succeeds.
A failed preparation does not replace scopes or execute initializers.

## Executed checks

Native preparation checks cover missing sources, no initializer effects, bundled grammar imports,
name mismatches, interruption, and preserved REPL bindings.
The browser test in experiments/module-loading/browser.cjs runs the real Wasm worker.
It checks a diamond dependency, unused source, initialization output, later grammar imports,
404 and 500 responses, corrected module names, fetch cancellation, and retained context.
Plain QL and Counter still pass their standalone browser checks with file-based loading.

## Missing-source batches

Preparation collects all missing dependencies discoverable through the currently available modules.
It returns each missing name once and retains the first reference location.
The worker fetches that batch before the next pure preparation pass.
Unavailable modules are not parsed or replaced with empty modules.
No initialization or command executes before the graph is complete.
This corrects the earlier behavior that stopped at the first missing source and repeated preparation for each file.
The complete SpaceTime HTTP startup is verified through application construction; its boot callback remains blocked by language dispatch.
