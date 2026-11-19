# Salix module parsing task

Date: 2026-11-10.
Status: implemented and reviewed by the coordinating contributor.

## Changed files

- `docs/JSON_LIBRARY.md`: record the user's possible direct-Rust JSON handler and keep the current path.
- `src/command.rs`: use left recursion for the ignored module body, string contents, tag contents, and line comments. Add three bounded work-growth tests.
- `tests/module_sequences.rs`: execute a long valid module and bound original Core/HTML syntax checks.
- `tests/json_library.rs`: check interruption against the supplied source identified by the diagnostic. The check no longer assumes which file consumes the budget.
- `examples/module_parse_probe.rs`: provide a bounded native measurement command through the public session API.
- `experiments/module-sequences/`: retain profile snapshots, native and Wasm measurements, environment, source hashes, valid-module reference cases, and the runner.
- `betterrascal/tests/module-sequences.cjs` and its fixture: share bounded checks between both Wasm interfaces.
- `betterrascal/tests/wasm.cjs` and `scripts/repl-wasm-smoke.cjs`: execute and record those checks.
- `betterrascal/tests/browser.cjs`: load original Core and check recovery of the prior workspace.
- `docs/MODULE_SEQUENCE_PARSING.md`, `docs/PLAN.md`, and `docs/PARSER_CORE.md`: record evidence and next work.
- Both ignored default Wasm artifacts are rebuilt.

## Interfaces and review

The shared generalized parser remains in use.
Its code, grammar API, forest API, and ambiguity behavior do not change.
Temporary parser instrumentation was removed after diagnosis.
No module splitter, prefix parser, grammar cache, host transport, or source resolver was added.
The request and response interfaces do not change.

The sequence rules accept the same text and preserve terminal order.
The source-span readers do not depend on the internal content-tree association.
Existing semantic tests cover strings, interpolation, nested and escaped tag braces, names, callable equality, and errors.
The reference submodules remain unchanged.

## Executed checks

All 403 native tests pass with all targets and features.
The valid-module reference has two matching JVM observations.
Both original Salix sources reach their real-type syntax stop inside the five-million-check budget.
Native release runs use approximately 320 MiB of resident memory.
The IDE Wasm source probes retain 174 MiB of linear memory capacity.
These memory measurements use different definitions.

The IDE Wasm suite passes 822 checks.
The terminal Wasm suite passes 1,541 checks.
Chromium passes 138 checks without page errors.
Clippy with warnings denied and the format check pass.
LanguageExercise remains at 55 passes and 27 unsupported cases. Native and Wasm results agree.

## Unresolved work

Core and HTML remain unsupported as complete source modules.
Their next observed blocker is real-type syntax and behavior.
The new measurements stop at that language limit. They do not measure complete application execution.
The JSON handler suggestion remains deferred.
See [the implementation report](../MODULE_SEQUENCE_PARSING.md) for commands, measurements, and scope.
