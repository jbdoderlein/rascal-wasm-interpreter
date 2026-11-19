# JSON and Core form-event task

Date: 2026-11-10.
Status: implemented and reviewed by the coordinating contributor.

## Scope and interfaces

Extend the D5 native library bindings with selected string JSON operations.
Use the existing typed values, module environments, scopes, and collector.
Add parenthesized type syntax required by the extracted Core decoder.
The public Rust API and Wasm protocol do not change.
No file host, DOM host, parser replacement, or source resolver is selected.

## Changed files

- `Cargo.toml`: enable the existing serde_json raw-value feature. No package is added.
- `src/session/json_library.rs`: read typed JSON values and serialize current values.
- `src/session/functions.rs`: pass JSON keyword arguments to the selected binding.
- `src/session/library.rs`: export the selected JSON names.
- `src/session/modules.rs`: recognize the selected native module.
- `src/session.rs`: register the binding and handle supported JSON runtime errors in fallback and definedness.
- `src/command.rs`: accept parenthesized types and add them to the existing reification parser check.
- `tests/json_library.rs`: compare cases, check reloads and retained functions, interrupt conversion and serialization, check depth limits, and bound original Core/HTML loading.
- `experiments/json-library/`: reference cases, observations, exact diagnostics, environment, runner, extracted decoder module, and Salix license.
- `betterrascal/tests/json-library.cjs`, its case fixture, and `fixtures/LICENSE.salix`: shared Wasm checks and license.
- `betterrascal/tests/wasm.cjs` and `scripts/repl-wasm-smoke.cjs`: execute the shared checks.
- `betterrascal/tests/browser.cjs`: test JSON and parenthesized types through the browser REPL.
- `docs/JSON_LIBRARY.md`, `docs/STANDARD_LIBRARY.md`, `docs/PLAN.md`, and `docs/REPL.md`: support record and next action.
- Both generated default Wasm artifacts are rebuilt. They remain ignored by Git.

## Executed checks

The reference runner matches all 99 command observations and 17 exact diagnostic observations.
The selected runtime suite supports 88 commands, marks nine unsupported cases, and separates two reference failures.
Map and set cases compare Rascal values. They do not compare unordered display order.
The extracted Core form decoder passes in the reference, native runtime, and both Wasm interfaces.
Native diagnostics use the call site. Their wrapper, message, and JSON input location differ from JVM exceptions.

The complete native suite passes 399 tests.
Clippy with warnings denied and the format check pass.
The IDE Wasm suite passes 819 checks.
The terminal Wasm suite passes 1,538 checks.
Chromium passes 136 checks with no page errors.
LanguageExercise remains at 55 passes and 27 unsupported cases.
Its native and Wasm results match.
Both default Wasm files are identical and contain 2,181,200 bytes.

## Integration review and unresolved work

The decoder fixture keeps the selected Core function bodies unchanged.
Its surrounding message constructors and registry are test scaffolding.
The module source and the embedded fixture source agree.
The module follows the existing import, reification, callback, and tracing interfaces.
The reference submodules remain unchanged.

The complete Core/HTML source group did not finish its unrestricted debug probe.
A process snapshot showed about 4 GiB of resident memory before termination.
The bounded regression cancels during Core parsing after 50,000 checks and retains an earlier REPL binding.
This test checks interruption. It does not establish complete source support or parser performance.
Real-type declarations in the original source also remain unsupported.

Profile large-module parsing through the current engine next.
Use those observations before proposing a different parser or module-loading architecture.
The remaining JSON options, ADT reading, numeric types, file operations, and exception objects are explicit limits.
See [the implementation report](../JSON_LIBRARY.md) for signatures, semantics, commands, and evidence.
