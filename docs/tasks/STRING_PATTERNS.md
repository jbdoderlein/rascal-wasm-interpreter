# App interpolated string-pattern task

Status: complete for App interpolated route patterns.

## Changed files

Runtime and grammar:

- `src/command.rs`: common string decoding for expressions, patterns, and node names. Text chunks retain source spans. Former rejection checks now test accepted patterns.
- `src/session/matching.rs`: interpolated literal evaluation, source-span selection, and nested interpolation detection.
- `src/session/functions.rs`: string formal types and explicit switch limit.
- `src/session/traversal.rs`: explicit visit limit for interpolated patterns.
- `src/session.rs`: retain the existing renderer behavior with the new private text metadata.

Checks and fixtures:

- `tests/string_patterns.rs`: 51 reference cases, six exact diagnostic spans, source fixture, closure retention, and interruption.
- `experiments/string-patterns/`: reference inputs, outcomes, diagnostics, environment record, runner, source fixture, and App dependency probes.
- `betterrascal/tests/string-patterns.cjs`: shared production Wasm checks.
- `betterrascal/tests/wasm.cjs` and `scripts/repl-wasm-smoke.cjs`: registration.
- `betterrascal/tests/browser.cjs`: four production worker checks.
- Generated LanguageExercise results and coverage report.

Documentation:

- `docs/STRING_PATTERNS.md`: semantics, limits, checks, and reproduction commands.
- `docs/PLAN.md`: completed App parser target, Webserver/Content target, and deferred case state.
- `docs/REPL.md`: selected string-pattern support and cached-context limits.
- `docs/REGEX.md`: link to the later App parser result.
- This task report.

## Executed checks

- JVM: all 51 observations and six diagnostic records match.
- Native reference scope: 46 matching observations and five explicit switch or visit limits.
- Native tests compare all six available exact error spans.
- All 432 native tests pass with all targets and features.
- Sticky and one-shot interruption preserve writes and allow a subsequent command.
- The module fixture checks App-style routes for two IDs and retains a captured path across commands.
- IDE Wasm: 1,432 checks pass. Terminal Wasm: 2,151 checks pass.
- Chromium: 170 checks pass with no page errors.
- LanguageExercise: 63 passing cases and 19 unsupported cases.
- Native and Wasm exercise values, diagnostics, source positions, and stopping phases agree.
- Both default Wasm artifacts are identical and contain 3,124,177 bytes.
- Clippy passes with warnings denied. Rust format passes.

## Interface changes

No public request, response, module-source, or browser host interface changes.
The existing literal AST can now contain `ExprKind::Interpolated` in a pattern.
String text chunks gain private source-span metadata for diagnostics.
The parser uses one string-decoding helper for expressions and literal patterns.
The existing evaluator renders the string once during matcher construction.
The existing literal matcher compares the resulting immutable string.
Function formal typing recognizes interpolated string literals as `str`.
No new runtime value, memory owner, dependency, or matcher cache is introduced.

## Reference findings and limits

The reference evaluates the subject before it constructs a literal matcher.
Backtracking and collection enumeration retain the constructed literal value.
A later function call prepares its formal patterns again.
Switch and visit instead retain case matchers across calls in `Cases.DefaultBlock`.
Interpolated patterns in those contexts remain explicitly unsupported.
This applies to nested patterns as well as direct literals.
Persistent matcher identity, ownership, collection, and reload behavior remain separate design work.

## Remaining Salix work

The unchanged App source now parses completely.
Supplying its known source dependencies stops loading at missing `util::Webserver`.
Adding the unchanged Webserver source stops at `extend Content` on line 4.
That source also declares Java-backed `serve` and `shutdown` functions.
The next bounded target is the Webserver/Content declarations and pure operations required by App.
No server or interactive browser host design is selected by this task.
The original Counter cycle remains a later target through its separate `counterApp()` entry point.
OPFS remains on the approved backlog.
