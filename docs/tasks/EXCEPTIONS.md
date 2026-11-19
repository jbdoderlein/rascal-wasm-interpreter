# App exception implementation task

Status: complete for the selected exception target.

## Changed files

Runtime and grammar:

- `src/command.rs`: try, catch, finally, and function throws syntax.
- `src/session/exceptions.rs`: value-carrying throws, catch matching, cleanup, and selected runtime declarations.
- `src/session.rs`: structured error packets, terminal diagnostics, runtime payloads, and assertion handling.
- `src/session/modules.rs`: Exception registration, evaluator initialization, schema metadata, and module-init diagnostics.
- `src/session/salix_libraries.rs`: native Exception schema, cast failures, and schema metadata propagation.
- `src/fields.rs`: incomplete reification metadata.
- `src/reification.rs`: explicit rejection of incomplete native definitions.
- `src/session/declarations.rs`, `content.rs`, and `parse_tree.rs`: ordinary schema metadata initialization.

Checks and fixtures:

- `tests/exceptions.rs`: reference outcomes, exact source spans, scope retention, host limits, and incomplete schema checks.
- `tests/string_generators.rs`: promoted quantifier cleanup case.
- `experiments/exceptions/`: source fixture, outcomes, diagnostics, environment record, runner, and App probe.
- `experiments/reference/matching-cases.json`: promoted throwing guard case.
- `experiments/reference/string-generator-cases.json` and `string-generator-results.json`: removed obsolete unsupported scope note.
- `experiments/salix-libraries/cases.json` and its IDE fixture copy: promoted caught cast failure.
- `betterrascal/tests/exceptions.cjs`: shared production Wasm checks.
- `betterrascal/tests/wasm.cjs`, `browser.cjs`, and `scripts/repl-wasm-smoke.cjs`: test registration and browser checks.
- LanguageExercise expected statuses, generated native/Wasm results, and coverage report.

Documentation:

- `docs/EXCEPTIONS.md`: scope, reference evidence, limits, and reproduction commands.
- `docs/PLAN.md`: completed exception target and next regex target.
- `docs/REPL.md` and `STRING_GENERATORS_REFERENCE.md`: current exception support and promoted case status.
- `docs/STANDARD_LIBRARY.md`: partial Exception module.
- `docs/SALIX_DIFF.md`: link to the later exception result.
- This task report.

## Executed checks

All 423 native tests pass with all targets and features.

- JVM: 58 observations and nine diagnostic records match the stored reference.
- Native exception scope: 57 matching observations and one explicit unsupported native library failure.
- Native tests compare all seven available JVM diagnostic spans.
- Native stress checks cover sticky and one-shot interruption, recursive try limits, and retained session writes.
- IDE Wasm: 1,247 checks pass.
- Terminal Wasm: 1,966 checks pass.
- Chromium: 161 checks pass with no page errors.
- LanguageExercise: 61 passing cases and 21 unsupported cases.
- Native and Wasm exercise values, diagnostics, source locations, and stopping phases agree.
- Clippy passes with warnings denied. Rust format passes.
- Both default Wasm artifacts are identical and contain 2,375,516 bytes.

## Interface changes

No public request, response, module-source, or browser host interface changes.
Thrown errors retain an owned Rascal value in a boxed private packet.
The evaluator uses the existing matcher, scope store, and collector.
Datatype metadata records whether native constructor definitions are incomplete.
The reifier rejects incomplete definitions instead of returning a partial definition map.
The evaluator permits eight active try statements. The function recursion bound stays unchanged.
No Cargo dependency or new memory owner is introduced.

## Unresolved issues

The Exception module exposes selected unambiguous constructors.
Overloaded constructor construction and full RuntimeException reification remain unsupported.
Some native library failures still have no structured payload. Catch attempts fail explicitly.
App now stops at its regex pattern on line 147.
Remaining imports, the original Counter cycle, and the browser event/DOM interface are later work.
OPFS remains on the approved backlog.
