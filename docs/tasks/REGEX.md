# App regex implementation task

Status: complete for the selected regex target.

## Changed files

Runtime and grammar:

- `Cargo.toml` and `Cargo.lock`: `regex-automata` and `regex-syntax` dependencies.
- `src/command.rs`: regex literal grammar, raw pattern nodes, expression restriction, and parser checks.
- `src/session/regex.rs`: expansion, compatibility checks, NFA compilation, ordered state execution, captures, and limits.
- `src/session/patterns.rs`: lazy regex alternatives and capture bindings.
- `src/session/matching.rs`: pattern resolution, type checks, and reference diagnostic spans.
- `src/session/functions.rs`: string types for regex formals.
- `src/session.rs`: private regex module registration.

Checks and fixtures:

- `tests/regex.rs`: pinned outcomes, ten exact error spans, module patterns, closure retention, compilation limits, search limits, and interruption.
- `experiments/regex/`: 114 reference cases, outcomes, diagnostics, environment record, runner, module fixture, workspace fixture, and App probe.
- `betterrascal/tests/regex.cjs`: shared production Wasm checks.
- `betterrascal/tests/wasm.cjs` and `scripts/repl-wasm-smoke.cjs`: test registration.
- `betterrascal/tests/browser.cjs`: five production worker checks.
- LanguageExercise expected statuses, generated results, and coverage report.

Documentation:

- `docs/REGEX.md`: supported behavior, limits, reference evidence, and reproduction commands.
- `docs/DECISIONS.md`: recorded user confirmation and D17 implementation.
- `docs/PLAN.md`: completed regex target and next string-pattern target.
- `docs/REPL.md`: selected regex support.
- `docs/EXCEPTIONS.md`: link to the later regex result.
- `docs/tasks/REGEX_PARSER.md`: bounded parser contribution and coordinator integration.
- This task report.

## Executed checks

- JVM: all 114 recorded observations and 11 diagnostic records match.
- Native reference scope: 87 matching implementation observations and 27 explicit unsupported cases.
- Native tests compare all ten available JVM diagnostic spans.
- All 430 native tests pass with all targets and features.
- After the interpolation-size guard, all three targeted native regex tests pass again.
- IDE Wasm: 1,371 checks pass. Terminal Wasm: 2,090 checks pass.
- Chromium: 166 checks pass with no page errors.
- Clippy passes with warnings denied. Rust format passes.
- Both default Wasm artifacts are identical and contain 3,122,369 bytes.
- Native limits cover raw source, expanded interpolation, compiled NFA size, and search resources.
- Interruption occurs inside search and preserves completed writes.
- Catch and finally returns cannot replace host diagnostics.
- The module fixture checks both App route forms inside Request constructors.
- Captured strings remain available through closures after collection between commands.
- LanguageExercise passes 63 cases. The remaining 19 cases are unsupported.
- Native and Wasm exercise values, diagnostics, positions, and stopping phases agree.

## Interface changes

The parser adds `PatternKind::Regex(String)` with the raw literal and no trailing layout.
Resolved patterns retain a private compiled program through `Arc`.
Matcher choices retain a lazy search cursor and previous capture values.
The state interpreter uses the public Thompson NFA state interface.
It restores capture slots while it executes ordered alternatives.
`regex-syntax` supplies HIR properties for nullable-repetition compatibility checks.

No public request, response, module-source, or browser host interface changes.
No new Rascal runtime value, memory owner, scope store, or cache is introduced.
The existing collector retains closures over captured strings.

## Parallel contribution review

The parser contributor could write only `src/command.rs` and `docs/tasks/REGEX_PARSER.md`.
The coordinator specified the raw-pattern interface before the contribution.
The contributor reported changed files, checks, limits, and interface changes.
The coordinator reviewed the changes and integrated the runtime.
The coordinator corrected empty raw regex handling from the pinned command observation.
The complete native and production checks include the parser contribution.

## Unresolved issues

The report lists unsupported Java features and compatibility combinations explicitly.
Nullable repetition, anonymous capture name collisions, and leading literal class brackets require later work.
Regex string rewriting through visit remains unsupported.
App now stops at string interpolation in a pattern on line 159.
Remaining imports, the original Counter cycle, and the browser event/DOM interface are later work.
OPFS remains on the approved backlog.
